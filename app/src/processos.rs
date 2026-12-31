//! Os processos deste PC, juntados por programa. Só contas: quem fala com o Windows é leitura.rs.
use gpui_kit::RenderImage;
use lince_central::regras::Nomes;
use std::{collections::HashMap, sync::Arc};

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Hash)]
pub enum Grupo { Aplicativos, SegundoPlano, Windows }

/// `cpu` e `gpu` em porcentagem do PC, `leitura` e `gravacao` em MB por segundo. `gpu` vazia é "não medida".
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Consumo { pub cpu: f64, pub mem_mb: f64, pub leitura: f64, pub gravacao: f64, pub gpu: Option<f64>, pub threads: u32, pub identificadores: u32 }

impl Consumo {
    pub fn somar(&mut self, o: &Consumo) {
        self.cpu += o.cpu;
        self.mem_mb += o.mem_mb;
        self.leitura += o.leitura;
        self.gravacao += o.gravacao;
        self.gpu = match (self.gpu, o.gpu) { (None, None) => None, (a, b) => Some((a.unwrap_or(0.) + b.unwrap_or(0.)).min(100.)) };
        self.threads += o.threads;
        self.identificadores += o.identificadores;
    }
}

pub fn total<'a>(l: impl IntoIterator<Item = &'a Consumo>) -> Consumo {
    l.into_iter().fold(Consumo::default(), |mut a, x| { a.somar(x); a })
}

/// O que o arquivo do programa diz dele mesmo.
#[derive(Default)]
pub struct Ficha { pub descricao: Option<String>, pub editora: Option<String>, pub icone: Option<Arc<RenderImage>> }

/// Um processo é o par (pid, nascimento): o Windows reaproveita pids.
pub type Id = (u32, u64);

pub struct Processo {
    pub id: Id,
    pub exe: String,
    /// Está na pasta do Windows ou é o próprio sistema.
    pub do_windows: bool,
    /// Tem uma janela que a pessoa vê.
    pub janela: bool,
    /// A função dele num programa feito de vários processos.
    pub papel: Option<&'static str>,
    pub ficha: Arc<Ficha>,
    pub uso: Consumo,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Parte { pub nome: &'static str, pub quantos: usize, pub uso: Consumo }

#[derive(Clone)]
pub struct Item {
    /// Não muda enquanto o programa está aberto: serve para a escolha sobreviver a cada leitura.
    pub chave: String,
    pub nome: String,
    /// Como as falhas chamam este programa.
    pub nome_nas_falhas: String,
    pub exe: String,
    pub editora: Option<String>,
    pub icone: Option<Arc<RenderImage>>,
    pub grupo: Grupo,
    pub ids: Vec<Id>,
    pub partes: Vec<Parte>,
    pub uso: Consumo,
}

/// Fechar estes deixaria o PC sem proteção ou o próprio Lince sem medir.
const PROTEGEM: [&str; 5] = ["msmpeng.exe", "nissrv.exe", "mpdefendercoreservice.exe", "securityhealthservice.exe", "securityhealthsystray.exe"];
const LINCE: [&str; 2] = ["lince.exe", "lince-agente.exe"];

impl Item {
    /// Por que este programa não tem o botão Fechar.
    pub fn deixe_aberto(&self) -> Option<&'static str> {
        let exe = self.exe.to_lowercase();
        if LINCE.contains(&exe.as_str()) { Some("É o próprio Lince.") }
        else if PROTEGEM.contains(&exe.as_str()) { Some("Protege o seu PC. Deixe aberto.") }
        else if self.grupo == Grupo::Windows { Some("Faz parte do Windows. Deixe aberto.") }
        else { None }
    }
    /// Quando abriu, em segundos desde 1970.
    pub fn aberto(&self) -> Option<i64> {
        self.ids.iter().map(|x| x.1).filter(|t| *t > 0).min().map(segundos)
    }
}

/// O relógio do Windows conta de 100 em 100 ns desde 1601.
pub fn segundos(t: u64) -> i64 {
    (t / 10_000_000) as i64 - 11_644_473_600
}

/// Navegadores e programas feitos com a mesma base dizem na linha de comando o que cada processo faz.
/// Só isto é lido dela: endereços, arquivos e o resto são descartados aqui.
pub fn papel(comando: &str, exe: &str) -> Option<&'static str> {
    let valor = |nome: &str| comando.split_whitespace().find_map(|p| p.strip_prefix(nome));
    let navegador = ["chrome.exe", "msedge.exe", "brave.exe", "opera.exe", "vivaldi.exe"].contains(&exe.to_lowercase().as_str());
    Some(match valor("--type=")? {
        "renderer" if comando.contains("--extension-process") => "Extensões",
        "renderer" if navegador => "Abas abertas",
        "renderer" => "Telas",
        "gpu-process" => "Vídeo",
        "utility" => match valor("--utility-sub-type=") {
            Some(t) if t.starts_with("network") => "Rede",
            Some(t) if t.starts_with("audio") => "Som",
            _ => "Outros",
        },
        _ => "Outros",
    })
}

/// O motor de vídeo mais ocupado de cada processo. Os nomes vêm assim: `pid_1234_luid_0x0_0x1_phys_0_eng_0_engtype_3D`.
pub fn gpu_por_processo<'a>(medidas: impl IntoIterator<Item = (&'a str, f64)>) -> (f64, HashMap<u32, f64>) {
    let (mut motores, mut pids) = (HashMap::<&str, f64>::new(), HashMap::<u32, f64>::new());
    for (nome, v) in medidas {
        let Some((pid, motor)) = nome.strip_prefix("pid_").and_then(|r| r.split_once('_')) else { continue };
        let Ok(pid) = pid.parse() else { continue };
        *motores.entry(motor).or_default() += v;
        let p = pids.entry(pid).or_default();
        *p = p.max(v);
    }
    (motores.into_values().fold(0., f64::max).min(100.), pids)
}

pub fn juntar(processos: Vec<Processo>, nomes: &Nomes) -> Vec<Item> {
    let mut mapa: HashMap<(String, bool), Vec<Processo>> = HashMap::new();
    for p in processos {
        // Um programa com nome de peça do Windows, mas fora da pasta dele, fica separado.
        mapa.entry((p.exe.to_lowercase(), p.do_windows)).or_default().push(p);
    }
    let mut lista: Vec<Item> = mapa.into_iter().map(|((minusculo, do_windows), ps)| {
        let exe = ps[0].exe.clone();
        let ficha = ps.iter().map(|p| &p.ficha).find(|f| f.icone.is_some() || f.descricao.is_some()).unwrap_or(&ps[0].ficha).clone();
        let sem_exe = minusculo.strip_suffix(".exe").unwrap_or(&minusculo);
        let nome_nas_falhas = nomes.programa(&exe);
        // Sem apelido nas regras, vale o nome que o programa dá a si mesmo.
        let nome = if nome_nas_falhas.to_lowercase() == sem_exe { ficha.descricao.clone().unwrap_or_else(|| nome_nas_falhas.clone()) } else { nome_nas_falhas.clone() };
        // O Explorador cuida da barra de tarefas: fechá-lo sumiria com ela.
        let janela = ps.iter().any(|p| p.janela) && minusculo != "explorer.exe";
        let mut partes: Vec<Parte> = vec![];
        if ps.iter().any(|p| p.papel.is_some()) {
            for p in &ps {
                let nome = p.papel.unwrap_or("Janela principal");
                let i = partes.iter().position(|x| x.nome == nome).unwrap_or_else(|| { partes.push(Parte { nome, quantos: 0, uso: Consumo::default() }); partes.len() - 1 });
                partes[i].quantos += 1;
                partes[i].uso.somar(&p.uso);
            }
            partes.sort_by(|a, b| b.uso.mem_mb.total_cmp(&a.uso.mem_mb));
        }
        Item {
            chave: format!("{minusculo}{}", if do_windows { "*" } else { "" }), nome, nome_nas_falhas, exe, editora: ficha.editora.clone(), icone: ficha.icone.clone(),
            grupo: if janela { Grupo::Aplicativos } else if do_windows { Grupo::Windows } else { Grupo::SegundoPlano },
            ids: ps.iter().map(|p| p.id).collect(), uso: total(ps.iter().map(|p| &p.uso)), partes,
        }
    }).collect();
    lista.sort_by(|a, b| a.chave.cmp(&b.chave));
    lista
}

#[cfg(test)]
mod testes {
    use super::*;
    use lince_central::regras::Regras;

    fn p(pid: u32, exe: &str, do_windows: bool, janela: bool, comando: &str) -> Processo {
        Processo { id: (pid, 1), exe: exe.into(), do_windows, janela, papel: papel(comando, exe), ficha: Default::default(), uso: Consumo { cpu: 1., mem_mb: pid as f64, ..Default::default() } }
    }

    #[test]
    fn junta_por_programa_e_separa_em_grupos() {
        let r = Regras::embutidas().unwrap();
        let l = juntar(vec![
            p(10, "chrome.exe", false, true, "chrome.exe https://site"), p(20, "chrome.exe", false, false, "x --type=renderer"), p(30, "CHROME.EXE", false, false, "x --type=renderer"),
            p(40, "chrome.exe", false, false, "x --type=gpu-process"), p(50, "svchost.exe", true, false, ""), p(60, "svchost.exe", false, false, ""), p(70, "explorer.exe", true, true, ""),
            p(80, "MsMpEng.exe", false, false, ""), p(90, "lince.exe", false, true, ""),
        ], &r.nomes);
        let acha = |c: &str| l.iter().find(|x| x.chave == c).unwrap();
        let c = acha("chrome.exe");
        assert_eq!((c.nome.as_str(), c.grupo, c.ids.len(), c.uso.mem_mb, c.uso.cpu), ("Chrome", Grupo::Aplicativos, 4, 100., 4.));
        assert_eq!(c.partes.iter().map(|x| (x.nome, x.quantos)).collect::<Vec<_>>(), [("Abas abertas", 2), ("Vídeo", 1), ("Janela principal", 1)]);
        assert!(c.deixe_aberto().is_none());
        // Nome de peça do Windows fora da pasta dele não ganha a proteção da verdadeira.
        assert_eq!((acha("svchost.exe*").grupo, acha("svchost.exe").grupo), (Grupo::Windows, Grupo::SegundoPlano));
        assert!(acha("svchost.exe").deixe_aberto().is_none() && acha("svchost.exe").partes.is_empty());
        for x in ["svchost.exe*", "explorer.exe*", "msmpeng.exe", "lince.exe"] { assert!(acha(x).deixe_aberto().is_some(), "{x}"); }
    }

    #[test]
    fn papel_so_diz_a_funcao() {
        assert_eq!(papel("chrome.exe --type=renderer --extension-process", "chrome.exe"), Some("Extensões"));
        assert_eq!(papel("t --type=renderer", "Spotify.exe"), Some("Telas"));
        assert_eq!(papel("t --type=utility --utility-sub-type=network.mojom.NetworkService", "chrome.exe"), Some("Rede"));
        assert_eq!(papel("winword.exe C:\\segredo.docx", "WINWORD.EXE"), None);
    }

    #[test]
    fn gpu_usa_o_motor_mais_ocupado() {
        let (tudo, pids) = gpu_por_processo([("pid_7_luid_0x0_eng_0_engtype_3D", 10.), ("pid_8_luid_0x0_eng_0_engtype_3D", 15.), ("pid_7_luid_0x0_eng_1_engtype_Copy", 12.), ("lixo", 99.)]);
        assert_eq!((tudo, pids[&7], pids[&8]), (25., 12., 15.));
        assert_eq!(gpu_por_processo([]).0, 0.);
        assert_eq!(total([&Consumo::default()]).gpu, None);
    }

    #[test]
    fn relogio_do_windows() {
        assert_eq!(segundos(116_444_736_000_000_000), 0);
    }
}
