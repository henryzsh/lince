//! O que as telas mostram: a leitura dos PCs da rede e a deste PC.
use crate::{historico::{self, Ponto}, inicio, leitura::{self, Contadores, Extras, Leitor}, processos::{juntar, Consumo, Grupo, Item, Parte}, windows_api::{ajuste, rede, Rota}};
use lince_agente::{eventos, saude, sistema::{self, agora}};
use lince_central::{diagnosticar_historico, exemplo, regras::{Nivel, Problema, Regras}, sinais::{Historico, Ocorrencia}, Central, Diagnostico, Evento, Pc, Programa, Saude, Uso};
use futures::channel::mpsc::UnboundedSender;
use std::{io, path::Path, sync::{mpsc, Arc, Mutex}, thread, time::{Duration, Instant}};

/// Minutos medidos para falar em "% do tempo", igual a sinais.rs.
pub const MINIMO: usize = 60;
/// O agente envia a cada minuto e, depois de uma falha, a cada 5.
const SEM_ENVIAR: i64 = 30 * 60;

pub fn fuso() -> i64 {
    time::UtcOffset::current_local_offset().map_or(0, |f| f.whole_seconds().into())
}

/// O que as telas pedem ao app inteiro.
pub enum Pedido {
    Mostrar(Rota),
    /// Mudou o que vale com a janela fechada: continuar, o ícone ou os monitores.
    Ajustar,
    /// Há medidas novas para o ícone e os monitores.
    Medido,
    Sair,
}

pub struct Nucleo {
    /// O uso deste PC por minuto.
    pub historico: Arc<historico::Historico>,
    /// As medidas para o que aparece com a janela fechada.
    pub vivo: Arc<Vivo>,
    /// Vazio quando não há app em volta, como nas fotos das telas.
    pub pede: Option<UnboundedSender<Pedido>>,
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
        let rh = c.pcs().ok().and_then(|l| l.into_iter().find(|p| p.nome == "RH")).and_then(|p| c.diagnosticar(p.id, agora(), fuso()).ok());
        // A rede e a GPU o agente não envia: aqui são inventadas a partir da CPU.
        let pontos = rh.map_or(vec![], |d| d.usos.iter().map(|u| Ponto::de(u, u.cpu.map(|c| c as f32 / 12.), u.cpu.map(|c| c as f32 * 0.6))).collect());
        Ok(Self { central: Some(Arc::new(c)), exemplo: true, sem_porta: None, historico: Arc::new(historico::Historico::com(pontos)), vivo: Default::default(), pede: None })
    }
}

/// Os ajustes desta conta que não são limites, e se já vêm ligados.
pub const CONTINUAR: (&str, bool) = ("Continuar", true);
pub const ICONE: (&str, bool) = ("Icone", true);
pub const CARTAO: (&str, bool) = ("Cartao", true);
pub const MESA: (&str, bool) = ("MonitorMesa", false);
pub const BARRA: (&str, bool) = ("MonitorBarra", false);
/// Procurar versão nova uma vez por dia.
pub const ATUALIZACAO: (&str, bool) = ("ProcurarVersao", true);
pub fn vale(x: (&str, bool)) -> bool {
    ajuste(x.0, x.1 as u32) == 1
}

/// Como o PC está neste instante. `None` é o que não foi medido.
#[derive(Clone, Copy, Default)]
pub struct Agora { pub cpu: Option<f64>, pub mem: Option<f64>, pub rede: Option<f64>, pub gpu: Option<f64> }
impl Agora {
    /// O cartão que aparece ao passar o cursor no ícone.
    pub fn frase(&self) -> String {
        let p = |v: Option<f64>, u: &str, casas: usize| v.map_or("não medido".into(), |v| format!("{v:.casas$}{u}").replace('.', ","));
        format!("Lince\nCPU: {}\nMemória: {}\nRede: {}", p(self.cpu, "%", 0), p(self.mem, "%", 0), p(self.rede, " MB/s", 1))
    }
}

#[derive(Default)]
pub struct Vivo(Mutex<Agora>);
impl Vivo {
    pub fn ler(&self) -> Agora {
        *self.0.lock().unwrap_or_else(|e| e.into_inner())
    }
    /// Mede a cada 2 segundos, e só enquanto algum deles estiver ligado.
    pub fn medir(self: Arc<Self>, pede: UnboundedSender<Pedido>) {
        thread::spawn(move || {
            let (mut m, mut gpu, mut antes, mut quando) = (sistema::Medidor::novo(), None, rede().0, Instant::now());
            loop {
                thread::sleep(Duration::from_secs(2));
                let mesa = vale(MESA);
                if !(mesa || vale(BARRA) || vale(ICONE) && vale(CARTAO)) { continue; }
                // A GPU é a medida mais pesada, e só a janelinha da área de trabalho mostra.
                if !mesa { gpu = None } else if gpu.is_none() { gpu = leitura::Gpu::nova() }
                let (u, bytes, s) = (m.uso(), rede().0, quando.elapsed().as_secs_f64());
                let por_s = bytes.saturating_sub(antes) as f64 / s / 1048576.;
                (antes, quando) = (bytes, Instant::now());
                *self.0.lock().unwrap_or_else(|e| e.into_inner()) = Agora { cpu: u.cpu.map(f64::from), mem: u.mem.map(f64::from), rede: Some(por_s), gpu: gpu.as_ref().and_then(leitura::Gpu::total) };
                if pede.unbounded_send(Pedido::Medido).is_err() { return; }
            }
        });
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

pub type Campo = fn(&Uso) -> Option<u8>;
/// O que o agente mede, na ordem em que as telas do técnico mostram.
pub const CAMPOS: [Campo; 3] = [|u| u.mem, |u| u.disco, |u| u.cpu];

/// Média e quanto do tempo passou de 90%.
pub fn contas(v: impl Iterator<Item = u8>) -> Option<(u8, u8)> {
    let (mut soma, mut cheios, mut n) = (0usize, 0usize, 0usize);
    for x in v { (soma, cheios, n) = (soma + x as usize, cheios + (x > 90) as usize, n + 1); }
    (n >= MINIMO).then(|| (((soma + n / 2) / n) as u8, (100 * cheios / n) as u8))
}

pub struct Linha {
    pub pc: Pc,
    pub situacao: Situacao,
    pub problemas: Vec<Problema>,
    pub minutos: usize,
    /// `None` se o PC parou de enviar: medida velha não é medida de agora.
    pub ultimo: Option<Uso>,
    pub faixa: Vec<[Option<u8>; 3]>,
    /// As falhas de 7 dias, da mais recente à mais antiga.
    pub falhas: Vec<Ocorrencia>,
    /// Média e parte do tempo acima de 90%, de memória, disco e CPU. `None` sem 1 hora medida.
    pub contas: [Option<(u8, u8)>; 3],
    pub programas: Vec<Programa>,
    /// O disco do Windows: se é SSD, e o espaço livre e total de C:.
    pub ssd: Option<bool>,
    pub espaco: Option<(u32, u32)>,
}

pub struct Estado {
    pub agora: i64,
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
            contas: CAMPOS.map(|campo| contas(d.usos.iter().filter_map(campo))),
            ssd: d.saude.as_ref().and_then(|s| s.discos.iter().find(|x| x.windows == Some(true)).or(s.discos.first())?.ssd),
            espaco: d.saude.as_ref().and_then(|s| s.volumes.iter().find(|v| v.letra == 'C').map(|v| (v.livre_gb, v.total_gb))),
            programas: d.programas,
            falhas: d.linha_do_tempo.into_iter().filter(|f| f.t >= t - 7 * 86400).collect(),
            ultimo: d.ultimo.filter(|_| !parado),
            pc, problemas: d.problemas, minutos: d.minutos_medidos, faixa: d.faixa,
        });
    }
    // Piores primeiro: o problema mais grave, depois o mais urgente, depois a quantidade.
    pcs.sort_by_key(|l| (l.situacao, l.problemas.first().map(|p| p.quando), std::cmp::Reverse(l.problemas.len())));
    Ok(Estado { agora: t, pcs, aguardando })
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
    /// Núcleos de verdade e soquetes.
    pub fisicos: Option<(usize, usize)>,
    pub virtualizacao: Option<bool>,
    pub endereco: Option<String>,
    pub mem_mb: u32,
    /// Quando ligou, em segundos desde 1970.
    pub desde: i64,
}

pub enum Local {
    Maquina(Maquina),
    Medida { uso: Uso, rede: f64, gpu: Option<f64>, itens: Option<Vec<Item>>, extras: Extras },
    Diagnostico(Box<Diagnostico>),
}

/// O diagnóstico é refeito com a janela aberta: o que a pessoa conserta some, e o que aparece entra.
const REFAZER: Duration = Duration::from_secs(10 * 60);

fn deste_pc(h: &historico::Historico, eventos: Vec<Evento>, saude: Saude) -> Historico {
    Historico { usos: h.ver(|l| l.iter().map(Ponto::uso).collect()), eventos, saude: Some(saude), ..Default::default() }
}

/// Mede este PC a cada segundo, até a janela fechar (quem recebe some e o envio falha).
pub fn medir_este_pc(n: &Nucleo) -> mpsc::Receiver<Local> {
    let (envia, recebe) = mpsc::channel();
    if n.exemplo {
        let c = n.central.clone();
        thread::spawn(move || inventar(envia, c));
        return recebe;
    }
    let (e, historico) = (envia.clone(), n.historico.clone());
    thread::spawn(move || {
        let regras = match Regras::embutidas() { Ok(r) => r, Err(m) => return eprintln!("regras: {m}") };
        loop {
            // Registros do Windows e WMI: demoram segundos, por isso poucas vezes e fora da medição.
            let h = deste_pc(&historico, eventos::ler_novos(&mut Default::default()), saude::ler());
            if e.send(Local::Diagnostico(Box::new(diagnosticar_historico(&regras, h, agora(), fuso())))).is_err() { return; }
            thread::sleep(REFAZER);
        }
    });
    thread::spawn(move || {
        let (mut antes, placa) = rede();
        let _ = envia.send(Local::Maquina(Maquina {
            nome: std::env::var("COMPUTERNAME").unwrap_or_else(|_| "Este PC".into()), processador: leitura::processador(), video: leitura::video(), rede: placa,
            nucleos: thread::available_parallelism().map_or(0, |n| n.get()), fisicos: leitura::nucleos(), virtualizacao: Some(leitura::virtualizacao()), endereco: leitura::endereco(), mem_mb: sistema::memoria().map_or(0, |m| m.1), desde: agora() - leitura::ligado_ha_s(),
        }));
        let (mut m, mut leitor, contadores, regras) = (sistema::Medidor::novo(), Leitor::novo(), Contadores::novos(), Regras::embutidas().ok());
        let mut quando = Instant::now();
        loop {
            thread::sleep(Duration::from_secs(1));
            let bytes = rede().0;
            let por_s = bytes.saturating_sub(antes) as f64 / quando.elapsed().as_secs_f64() / 1048576.;
            (antes, quando) = (bytes, Instant::now());
            let (processos, gpu) = leitor.ler();
            let itens = regras.as_ref().map(|r| juntar(processos, &r.nomes));
            if envia.send(Local::Medida { uso: m.uso(), rede: por_s, gpu, itens, extras: contadores.ler() }).is_err() {
                return;
            }
        }
    });
    recebe
}

/// Este PC no modo de exemplo: nada da máquina de quem tira a foto aparece.
fn inventar(envia: mpsc::Sender<Local>, c: Option<Arc<Central>>) {
    let _ = envia.send(Local::Maquina(Maquina { nome: "RH".into(), processador: Some("Intel Core i5-1235U".into()), video: Some("Intel Iris Xe".into()), rede: Some("Wi-Fi Intel AX201".into()), nucleos: 12, fisicos: Some((10, 1)), virtualizacao: Some(true), endereco: Some("192.168.0.14".into()), mem_mb: 7987, desde: agora() - 5 * 3600 }));
    if let Some(d) = c.and_then(|c| { let id = c.pcs().ok()?.into_iter().find(|p| p.nome == "RH")?.id; c.diagnosticar(id, agora(), fuso()).ok() }) {
        let _ = envia.send(Local::Diagnostico(Box::new(d)));
    }
    for i in 0u32.. {
        let onda = |centro: f64, altura: f64, passo: f64| centro + altura * (i as f64 * passo).sin() + altura * 0.5 * (i as f64 * passo * 2.7).cos();
        let p = |v: f64| Some(v as u8);
        let uso = Uso { t: agora(), mem: p(onda(62., 1., 0.1)), cpu: p(onda(22., 6., 0.4)), disco: p(onda(14., 4., 0.55)) };
        let extras = Extras { kernel: Some(onda(6., 2., 0.4)), ghz: Some(onda(2.6, 0.4, 0.3)), leitura: Some(onda(1.6, 0.5, 0.5)), gravacao: Some(onda(1.5, 0.4, 0.6)), video_mb: Some(410.) };
        if envia.send(Local::Medida { extras, uso, rede: onda(1.5, 0.7, 0.35).max(0.), gpu: Some(onda(12., 4., 0.47)), itens: (i < 60).then(|| itens_de_exemplo(1. + 0.12 * ((59. - i as f64) * 0.5).sin())) }).is_err() {
            return;
        }
        // Enche a curva de uma vez: a foto não espera um minuto.
        thread::sleep(if i < 60 { Duration::ZERO } else { Duration::from_secs(1) });
    }
}

/// Todos os programas deste PC e quais abrem com ele. Demora: chame fora da linha da janela.
pub fn programas_do_inicio(exemplo: bool) -> Vec<inicio::Programa> {
    if !exemplo { return inicio::listar(); }
    let ms = "Microsoft Corporation";
    [
        ("Chrome", "Google LLC", false, r"C:\Program Files\Google\Chrome\Application\chrome.exe"), ("Lince", "Lince", true, r#""C:\Program Files\Lince\lince.exe" --escondido"#),
        ("OneDrive", ms, true, r#""C:\Program Files\Microsoft OneDrive\OneDrive.exe" /background"#), ("Segurança do Windows", ms, true, r"C:\Windows\system32\SecurityHealthSystray.exe"),
        ("Sistema do RH", "", true, r"C:\SistemaRH\sistema-rh.exe"), ("Teams", ms, true, "App da Loja: MSTeams"), ("Outlook", ms, false, r"C:\Program Files\Microsoft Office\OUTLOOK.EXE"),
        ("Word", ms, false, r"C:\Program Files\Microsoft Office\WINWORD.EXE"), ("Excel", ms, false, r"C:\Program Files\Microsoft Office\EXCEL.EXE"), ("Bloco de Notas", ms, false, "App da Loja: Notepad"),
        ("Calculadora", ms, false, "App da Loja: WindowsCalculator"), ("Paint", ms, false, "App da Loja: Paint"), ("Fotos", ms, false, "App da Loja: Photos"), ("Programa da impressora", "", true, r"C:\Impressora\impressora.exe"),
    ].map(|(nome, editora, ligado, comando)| inicio::Programa { nome: nome.into(), editora: (!editora.is_empty()).then(|| editora.into()), icone: None, comando: comando.into(), ligado, app: None,
        cadastros: vec![(if nome == "Lince" { inicio::Cadastro::Lince } else { inicio::Cadastro::Loja(String::new()) }, ligado)] }).into()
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
    fn cartao_do_icone_cabe_e_nao_inventa() {
        let a = Agora { cpu: Some(18.4), mem: None, rede: Some(1.55), gpu: None };
        assert_eq!(a.frase(), "Lince\nCPU: 18%\nMemória: não medido\nRede: 1,6 MB/s");
        // O Windows corta em 127 letras.
        assert!(Agora::default().frase().chars().count() < 128);
    }

    #[test]
    fn este_pc_ve_a_memoria_cheia_ha_dias() {
        let ponto = |i: i64, mem| Ponto { t: agora() - i * 60, v: [Some(20.), Some(mem), Some(10.), None, None] };
        let regras = |mem| {
            let h = historico::Historico::com((0..600).rev().map(|i| ponto(i, mem)));
            let d = diagnosticar_historico(&Regras::embutidas().unwrap(), deste_pc(&h, vec![], Saude { t: agora(), mem_mb: Some(8000), ..Default::default() }), agora(), 0);
            (d.minutos_medidos, d.problemas.into_iter().map(|p| p.regra).collect::<Vec<_>>())
        };
        assert_eq!(regras(97.), (600, vec!["falta-memoria".to_string()]));
        assert_eq!(regras(40.), (600, vec![]));
    }

    #[test]
    fn exemplo_vem_do_pior_para_o_melhor() {
        let n = Nucleo::exemplo().unwrap();
        let c = n.central.as_deref().unwrap();
        let e = estado(c).unwrap();
        assert!(e.pcs.len() > 5 && !e.aguardando.is_empty());
        assert_eq!(e.pcs[0].situacao, Situacao::Problema);
        assert!(e.pcs.windows(2).all(|p| p[0].situacao <= p[1].situacao));
        assert!(e.pcs.iter().filter(|p| parado(e.agora, &p.pc)).all(|p| p.ultimo.is_none()));
        assert_eq!(detalhe(c, e.pcs[0].pc.id).unwrap().unwrap().pc.nome, e.pcs[0].pc.nome);
        assert!(detalhe(c, 9999).unwrap().is_none());
        // Quem ainda não foi aprovado não abre.
        assert!(detalhe(c, e.aguardando[0].id).unwrap().is_none());
    }
}
