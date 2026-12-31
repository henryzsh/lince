//! O que as telas mostram: a leitura dos PCs da rede e a deste PC.
use crate::windows_api::bytes_rede;
use lince_agente::{eventos, saude, sistema::{self, agora}};
use lince_central::{diagnosticar_historico, exemplo, regras::{Nivel, Problema, Regras}, sinais::Historico, Central, Diagnostico, Pc, Programa, Uso};
use std::{io, path::Path, sync::{mpsc, Arc}, thread, time::{Duration, Instant}};

/// Minutos medidos para falar em "% do tempo", igual a sinais.rs.
pub const MINIMO: usize = 60;
/// O agente envia a cada minuto e, depois de uma falha, a cada 5.
const SEM_ENVIAR: i64 = 30 * 60;

pub fn fuso() -> i64 {
    time::UtcOffset::current_local_offset().map_or(0, |f| f.whole_seconds().into())
}

/// Meia-noite, no fuso do técnico, do primeiro dos 7 dias.
pub fn comeco(t: i64, fuso: i64) -> i64 {
    ((t + fuso).div_euclid(86400) - 6) * 86400 - fuso
}

pub struct Nucleo {
    /// Só no PC do técnico.
    pub central: Option<Arc<Central>>,
    pub exemplo: bool,
    /// Por que o app não está recebendo dados, se for o caso.
    pub sem_porta: Option<String>,
}

impl Nucleo {
    pub fn exemplo() -> io::Result<Self> {
        let c = Central::abrir(Path::new(":memory:"))?;
        exemplo::encher(&c, fuso()).map_err(io::Error::other)?;
        Ok(Self { central: Some(Arc::new(c)), exemplo: true, sem_porta: None })
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Situacao { Problema, Atencao, Juntando, Bom }

pub fn situacao(problemas: &[Problema], minutos: usize) -> Situacao {
    match problemas.first().map(|p| p.nivel) {
        Some(Nivel::Problema) => Situacao::Problema,
        Some(Nivel::Atencao) => Situacao::Atencao,
        None if minutos < MINIMO => Situacao::Juntando,
        None => Situacao::Bom,
    }
}

pub struct Linha {
    pub pc: Pc,
    pub situacao: Situacao,
    pub problemas: Vec<Problema>,
    pub minutos: usize,
    /// `None` se o PC parou de enviar: medida velha não é medida de agora.
    pub ultimo: Option<Uso>,
    pub parado: bool,
    pub faixa: Vec<[Option<u8>; 3]>,
    /// Quando foi cada falha dos 7 dias da faixa.
    pub falhas: Vec<i64>,
}

pub struct Estado {
    pub agora: i64,
    pub comeco: i64,
    pub pcs: Vec<Linha>,
    pub aguardando: Vec<Pc>,
}

pub struct Detalhe {
    pub pc: Pc,
    pub parado: bool,
    pub d: Diagnostico,
}

pub fn parado(agora: i64, pc: &Pc) -> bool {
    agora - pc.visto > SEM_ENVIAR
}

type Res<T> = Result<T, String>;

pub fn estado(c: &Central) -> Res<Estado> {
    let (t, fuso) = (agora(), fuso());
    let comeco = comeco(t, fuso);
    let (mut pcs, mut aguardando) = (vec![], vec![]);
    for pc in c.pcs().map_err(|e| e.to_string())? {
        if !pc.aprovado {
            aguardando.push(pc);
            continue;
        }
        let d = c.diagnosticar(pc.id, t, fuso).map_err(|e| e.to_string())?;
        let parado = parado(t, &pc);
        pcs.push(Linha {
            situacao: situacao(&d.problemas, d.minutos_medidos),
            falhas: d.linha_do_tempo.iter().map(|f| f.t).filter(|f| *f >= comeco).collect(),
            ultimo: d.ultimo.filter(|_| !parado),
            pc, parado, problemas: d.problemas, minutos: d.minutos_medidos, faixa: d.faixa,
        });
    }
    // Piores primeiro: o problema mais grave, depois o mais urgente, depois a quantidade.
    pcs.sort_by_key(|l| (l.situacao, l.problemas.first().map(|p| p.quando), std::cmp::Reverse(l.problemas.len())));
    Ok(Estado { agora: t, comeco, pcs, aguardando })
}

/// `None` se o PC foi removido.
pub fn detalhe(c: &Central, id: i64) -> Res<Option<Detalhe>> {
    let t = agora();
    let Some(pc) = c.pcs().map_err(|e| e.to_string())?.into_iter().find(|p| p.id == id && p.aprovado) else { return Ok(None) };
    let d = c.diagnosticar(id, t, fuso()).map_err(|e| e.to_string())?;
    Ok(Some(Detalhe { parado: parado(t, &pc), pc, d }))
}

pub enum Local {
    Medida { uso: Uso, rede: f64, programas: Option<Vec<Programa>> },
    Diagnostico(Box<Diagnostico>),
}

/// Word, não WINWORD.EXE.
fn com_nome(regras: Option<&Regras>, mut lista: Vec<Programa>) -> Vec<Programa> {
    if let Some(r) = regras {
        for p in &mut lista { p.nome = r.nomes.programa(&p.nome).to_string(); }
    }
    lista
}

/// Mede este PC a cada segundo, até a janela fechar (quem recebe some e o envio falha).
pub fn medir_este_pc(n: &Nucleo) -> mpsc::Receiver<Local> {
    let (envia, recebe) = mpsc::channel();
    if n.exemplo {
        let c = n.central.clone();
        thread::spawn(move || inventar(envia, c));
        return recebe;
    }
    let e = envia.clone();
    thread::spawn(move || {
        // Registros do Windows e WMI: demoram segundos, por isso uma vez só e fora da medição.
        let h = Historico { eventos: eventos::ler_novos(&mut Default::default()), saude: Some(saude::ler()), ..Default::default() };
        match Regras::embutidas() {
            Ok(r) => { let _ = e.send(Local::Diagnostico(Box::new(diagnosticar_historico(&r, h, agora(), fuso())))); }
            Err(m) => eprintln!("regras: {m}"),
        }
    });
    thread::spawn(move || {
        let mut m = sistema::Medidor::novo();
        let regras = Regras::embutidas().ok();
        let (mut antes, mut quando) = (bytes_rede(), Instant::now());
        for volta in 0u32.. {
            thread::sleep(Duration::from_secs(1));
            let bytes = bytes_rede();
            let rede = bytes.saturating_sub(antes) as f64 / quando.elapsed().as_secs_f64() / 1e6;
            (antes, quando) = (bytes, Instant::now());
            let programas = (volta % 2 == 0).then(|| com_nome(regras.as_ref(), m.programas()));
            if envia.send(Local::Medida { uso: m.uso(), rede, programas }).is_err() {
                return;
            }
        }
    });
    recebe
}

/// Este PC no modo de exemplo: nada da máquina de quem tira a foto aparece.
fn inventar(envia: mpsc::Sender<Local>, c: Option<Arc<Central>>) {
    if let Some(d) = c.and_then(|c| { let id = c.pcs().ok()?.into_iter().find(|p| p.nome == "RH")?.id; c.diagnosticar(id, agora(), fuso()).ok() }) {
        let _ = envia.send(Local::Diagnostico(Box::new(d)));
    }
    let programas = [("chrome.exe", 1900, 6), ("WINWORD.EXE", 780, 3), ("OUTLOOK.EXE", 610, 1), ("ms-teams.exe", 540, 2), ("explorer.exe", 210, 0), ("sistema-rh.exe", 180, 4)]
        .map(|(n, mem_mb, cpu)| Programa { nome: n.into(), mem_mb, cpu: Some(cpu) }).to_vec();
    let programas = com_nome(Regras::embutidas().ok().as_ref(), programas);
    for i in 0u32.. {
        let onda = |centro: f64, altura: f64, passo: f64| (centro + altura * (i as f64 * passo).sin() + altura * 0.5 * (i as f64 * passo * 2.7).cos()) as u8;
        let uso = Uso { t: agora(), mem: Some(onda(71., 2., 0.1)), cpu: Some(onda(24., 11., 0.4)), disco: Some(onda(14., 9., 0.55)) };
        if envia.send(Local::Medida { uso, rede: onda(6., 4., 0.35) as f64 / 4., programas: (i == 0).then(|| programas.clone()) }).is_err() {
            return;
        }
        // Enche a curva de uma vez: a foto não espera um minuto.
        thread::sleep(if i < 60 { Duration::ZERO } else { Duration::from_secs(1) });
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn programa_aparece_com_nome_conhecido() {
        let r = Regras::embutidas().unwrap();
        let p = |n: &str| Programa { nome: n.into(), mem_mb: 1, cpu: None };
        let l = com_nome(Some(&r), vec![p("WINWORD.EXE"), p("coisa-interna.exe")]);
        assert_eq!((l[0].nome.as_str(), l[1].nome.as_str()), ("Word", "coisa-interna"));
    }

    #[test]
    fn exemplo_vem_do_pior_para_o_melhor() {
        let n = Nucleo::exemplo().unwrap();
        let c = n.central.as_deref().unwrap();
        let e = estado(c).unwrap();
        assert!(e.pcs.len() > 5 && !e.aguardando.is_empty());
        assert_eq!(e.pcs[0].situacao, Situacao::Problema);
        assert!(e.pcs.windows(2).all(|p| p[0].situacao <= p[1].situacao));
        assert!(e.pcs.iter().filter(|p| p.parado).all(|p| p.ultimo.is_none()));
        assert_eq!(detalhe(c, e.pcs[0].pc.id).unwrap().unwrap().pc.nome, e.pcs[0].pc.nome);
        assert!(detalhe(c, 9999).unwrap().is_none());
        // Quem ainda não foi aprovado não abre.
        assert!(detalhe(c, e.aguardando[0].id).unwrap().is_none());
    }
}
