//! O que as telas mostram: a leitura dos PCs da rede e a deste PC.
use crate::{leitura::{self, Leitor}, processos::{juntar, Consumo, Grupo, Item, Parte}, windows_api::rede};
use lince_agente::{eventos, saude, sistema::{self, agora}};
use lince_central::{diagnosticar_historico, exemplo, regras::{Nivel, Problema, Regras}, sinais::Historico, Central, Diagnostico, Pc, Uso};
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

/// O que a tela diz desta máquina além do diagnóstico. Vazio é "não informado".
#[derive(Default)]
pub struct Maquina {
    pub nome: String,
    pub processador: Option<String>,
    pub video: Option<String>,
    pub rede: Option<String>,
    pub nucleos: usize,
    pub mem_mb: u32,
    /// Quando ligou, em segundos desde 1970.
    pub desde: i64,
}

pub enum Local {
    Maquina(Maquina),
    Medida { uso: Uso, rede: f64, gpu: Option<f64>, itens: Option<Vec<Item>> },
    Diagnostico(Box<Diagnostico>),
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
        let (mut antes, placa) = rede();
        let _ = envia.send(Local::Maquina(Maquina {
            nome: std::env::var("COMPUTERNAME").unwrap_or_else(|_| "Este PC".into()), processador: leitura::processador(), video: leitura::video(), rede: placa,
            nucleos: thread::available_parallelism().map_or(0, |n| n.get()), mem_mb: sistema::memoria().map_or(0, |m| m.1), desde: agora() - leitura::ligado_ha_s(),
        }));
        let (mut m, mut leitor, regras) = (sistema::Medidor::novo(), Leitor::novo(), Regras::embutidas().ok());
        let mut quando = Instant::now();
        loop {
            thread::sleep(Duration::from_secs(1));
            let bytes = rede().0;
            let por_s = bytes.saturating_sub(antes) as f64 / quando.elapsed().as_secs_f64() / 1048576.;
            (antes, quando) = (bytes, Instant::now());
            let (processos, gpu) = leitor.ler();
            let itens = regras.as_ref().map(|r| juntar(processos, &r.nomes));
            if envia.send(Local::Medida { uso: m.uso(), rede: por_s, gpu, itens }).is_err() {
                return;
            }
        }
    });
    recebe
}

/// Este PC no modo de exemplo: nada da máquina de quem tira a foto aparece.
fn inventar(envia: mpsc::Sender<Local>, c: Option<Arc<Central>>) {
    let _ = envia.send(Local::Maquina(Maquina { nome: "RH".into(), processador: Some("Intel Core i5-1235U".into()), video: Some("Intel Iris Xe".into()), rede: Some("Wi-Fi Intel AX201".into()), nucleos: 8, mem_mb: 7987, desde: agora() - 5 * 3600 }));
    if let Some(d) = c.and_then(|c| { let id = c.pcs().ok()?.into_iter().find(|p| p.nome == "RH")?.id; c.diagnosticar(id, agora(), fuso()).ok() }) {
        let _ = envia.send(Local::Diagnostico(Box::new(d)));
    }
    for i in 0u32.. {
        let onda = |centro: f64, altura: f64, passo: f64| centro + altura * (i as f64 * passo).sin() + altura * 0.5 * (i as f64 * passo * 2.7).cos();
        let p = |v: f64| Some(v as u8);
        let uso = Uso { t: agora(), mem: p(onda(62., 1., 0.1)), cpu: p(onda(22., 6., 0.4)), disco: p(onda(14., 4., 0.55)) };
        if envia.send(Local::Medida { uso, rede: onda(1.5, 0.7, 0.35).max(0.), gpu: Some(onda(12., 4., 0.47)), itens: (i < 60).then(|| itens_de_exemplo(1. + 0.12 * ((59. - i as f64) * 0.5).sin())) }).is_err() {
            return;
        }
        // Enche a curva de uma vez: a foto não espera um minuto.
        thread::sleep(if i < 60 { Duration::ZERO } else { Duration::from_secs(1) });
    }
}

/// `onda` faz o uso variar um pouco, para as curvas de cada programa. Em 1, são os números da lista.
fn itens_de_exemplo(onda: f64) -> Vec<Item> {
    use Grupo::*;
    // Nome, arquivo, editora, grupo, processos, memória, CPU, leitura, gravação e GPU.
    [
        ("Chrome", "chrome.exe", "Google LLC", Aplicativos, 14, 1240., 6., 0.3, 0.1, 5.), ("Word", "WINWORD.EXE", "Microsoft Corporation", Aplicativos, 1, 780., 3., 0., 0.1, 1.),
        ("Outlook", "OUTLOOK.EXE", "Microsoft Corporation", Aplicativos, 1, 610., 1., 0., 0., 0.), ("Teams", "ms-teams.exe", "Microsoft Corporation", Aplicativos, 5, 540., 2., 0., 0., 2.),
        ("Sistema do RH", "sistema-rh.exe", "", Aplicativos, 1, 180., 2., 0.2, 0.1, 0.), ("OneDrive", "OneDrive.exe", "Microsoft Corporation", SegundoPlano, 1, 160., 0., 0.1, 1.1, 0.),
        ("Antivírus do Windows", "MsMpEng.exe", "Microsoft Corporation", SegundoPlano, 1, 230., 1., 0.7, 0.1, 0.), ("Lince", "lince.exe", "Lince", SegundoPlano, 2, 48., 0., 0., 0., 0.),
        ("Programa da impressora", "impressora.exe", "", SegundoPlano, 1, 22., 0., 0., 0., 0.), ("Explorador de Arquivos", "explorer.exe", "Microsoft Corporation", Windows, 1, 210., 0., 0., 0., 0.),
        ("Serviços do Windows", "svchost.exe", "Microsoft Corporation", Windows, 62, 420., 1., 0.1, 0., 0.), ("Janelas do Windows", "dwm.exe", "Microsoft Corporation", Windows, 1, 74., 1., 0., 0., 4.),
        ("Fila de impressão", "spoolsv.exe", "Microsoft Corporation", Windows, 1, 9., 0., 0., 0., 0.), ("System", "System", "", Windows, 1, 1., 1., 0., 0.1, 0.),
    ].into_iter().enumerate().map(|(i, (nome, exe, editora, grupo, quantos, mem_mb, cpu, leitura, gravacao, gpu))| {
        let (cpu, mem_mb) = (cpu * onda, mem_mb * (0.9 + 0.1 * onda));
        let uso = Consumo { cpu, mem_mb, leitura, gravacao, gpu: Some(gpu), threads: quantos * 8 + (mem_mb / 12.) as u32 + 3, identificadores: quantos * 190 + (mem_mb * 2.3) as u32 + 90 };
        let fatia = |nome, quantos, f: f64| Parte { nome, quantos, uso: Consumo { cpu: cpu * f, mem_mb: mem_mb * f, leitura: leitura * f, gravacao: gravacao * f, gpu: Some(gpu * f), ..uso } };
        let partes = match nome {
            "Chrome" => vec![fatia("Abas abertas", 9, 0.58), fatia("Janela principal", 1, 0.18), fatia("Vídeo", 1, 0.14), fatia("Extensões", 2, 0.07), fatia("Rede", 1, 0.03)],
            "Teams" => vec![fatia("Janela principal", 1, 0.5), fatia("Telas", 2, 0.3), fatia("Vídeo", 1, 0.15), fatia("Outros", 1, 0.05)],
            _ => vec![],
        };
        // Pids altos e nascimento de poucas horas: nenhum é um processo de verdade.
        let nasceu = ((agora() - 4 * 3600 - 60 * i as i64 + 11_644_473_600) as u64) * 10_000_000;
        Item {
            chave: exe.to_lowercase(), nome: nome.into(), nome_nas_falhas: nome.into(), exe: exe.into(), editora: (!editora.is_empty()).then(|| editora.into()), icone: None, grupo,
            ids: (0..quantos).map(|k| (1200 + 1000 * i as u32 + 4 * k, nasceu)).collect(), partes, uso,
        }
    }).collect()
}

#[cfg(test)]
mod testes {
    use super::*;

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
