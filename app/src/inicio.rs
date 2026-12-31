//! Todos os programas deste PC e quais abrem junto com o Windows. Ativar e desativar é o que o Gerenciador de Tarefas faz: nada é apagado.
use crate::{leitura::{figura_pronta, icone, versao}, windows_api::{abre_com_windows, comando_de_abertura, liberado, mudar_abertura, LIBERADOS}};
use gpui_kit::RenderImage;
use std::{collections::HashMap, path::{Path, PathBuf}, sync::Arc};
use windows::{core::{Interface, HSTRING, PCWSTR, PWSTR}, Win32::{
    Foundation::{PROPERTYKEY, SIZE}, Graphics::Gdi::DeleteObject,
    System::Com::{CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, IPersistFile, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, STGM_READ},
    UI::Shell::{SHCreateItemFromParsingName, SHGetIDListFromObject, SHGetKnownFolderItem, SHGetKnownFolderPath, BHID_EnumItems, FOLDERID_AppsFolder, FOLDERID_CommonStartup, FOLDERID_Startup, IEnumShellItems, IShellItem, IShellItem2, IShellItemImageFactory, IShellLinkW, ShellLink, KF_FLAG_DEFAULT, SIGDN_NORMALDISPLAY, SIGDN_PARENTRELATIVEPARSING, SIIGBF_ICONONLY},
}};
use windows_registry::{Key, Type, CURRENT_USER, LOCAL_MACHINE};

const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const RUN32: &str = r"Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Run";
const LOJA: &str = r"Software\Classes\Local Settings\Software\Microsoft\Windows\CurrentVersion\AppModel\SystemAppData";

/// Onde um programa está cadastrado para abrir com o Windows.
#[derive(Clone, Debug, PartialEq)]
pub enum Cadastro {
    /// O próprio Lince: o cadastro dele é apagado e refeito.
    Lince,
    /// `chave` é a de StartupApproved. `todos`: vale para todas as contas, e só administrador muda.
    Windows { chave: &'static str, nome: String, todos: bool },
    /// Um app da Loja: pacote e tarefa.
    Loja(String),
}

#[derive(Clone)]
pub struct Programa {
    pub nome: String,
    pub editora: Option<String>,
    pub icone: Option<Arc<RenderImage>>,
    pub comando: String,
    pub ligado: bool,
    pub cadastros: Vec<(Cadastro, bool)>,
    /// O endereço no menu Iniciar, para cadastrar quem ainda não está.
    pub app: Option<String>,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Cuidado { Lince, Seguranca }

impl Programa {
    /// Quem protege ou avisa: desativar pergunta antes.
    pub fn cuidado(&self) -> Option<Cuidado> {
        if self.cadastros.iter().any(|c| c.0 == Cadastro::Lince) { Some(Cuidado::Lince) } else if self.comando.to_lowercase().contains("securityhealthsystray") { Some(Cuidado::Seguranca) } else { None }
    }
}

#[derive(Debug, PartialEq)]
pub enum Erro {
    /// Vale para todas as contas do PC.
    Administrador,
    /// O Windows só deixa mudar nas Configurações dele.
    SoNoWindows,
    Outro(String),
}

/// Um item do menu Iniciar.
struct App { nome: String, id: String, alvo: Option<String>, pacote: Option<String>, icone: Option<Arc<RenderImage>> }
/// Um cadastro encontrado, com o programa que ele abre.
struct Achado { cadastro: Cadastro, ligado: bool, nome: String, comando: String, alvo: Option<String>, pacote: Option<String> }

// ---------- Textos ----------
/// O programa dentro de um comando: `"C:\x\a.exe" --b` ou `C:\x y\a.exe --b`.
fn alvo_do_comando(c: &str) -> Option<String> {
    let c = c.trim();
    let alvo = match c.strip_prefix('"') {
        Some(r) => r.split('"').next()?.to_string(),
        None => match c.to_ascii_lowercase().find(".exe") { Some(i) => c[..i + 4].to_string(), None => c.split(' ').next()?.to_string() },
    };
    (!alvo.is_empty()).then_some(alvo)
}

/// Discord e outros abrem por um Update.exe vizinho, que recebe o nome do programa: `Update.exe --processStart Discord.exe`.
fn aberto_pelo_update(c: &str) -> Option<String> {
    let update = alvo_do_comando(c)?;
    let (pasta, arquivo) = update.rsplit_once('\\')?;
    if !arquivo.eq_ignore_ascii_case("update.exe") { return None; }
    Some(format!("{pasta}\\{}", alvo_do_comando(c.split_once("--processStart ")?.1)?))
}

/// Troca %ProgramFiles% pelo valor. O que não existe fica como está.
fn expandir(t: &str) -> String {
    let mut partes = t.split('%');
    let mut s = partes.next().unwrap_or_default().to_string();
    let mut dentro = true;
    for p in partes {
        match std::env::var(p) {
            Ok(v) if dentro && !p.is_empty() => { s += &v; dentro = false; }
            _ => { if dentro { s.push('%'); } s += p; dentro = true; }
        }
    }
    s
}

/// O que está no menu Iniciar mas não é programa: ajuda, sites e desinstaladores.
fn nao_e_programa(nome: &str, alvo: Option<&str>, da_loja: bool, windows: &str) -> bool {
    let n = nome.to_lowercase();
    if ["uninstall", "desinstal", "leia-me", "readme", "read me", "release notes", "documenta", "website"].iter().any(|x| n.contains(x)) || n.starts_with("manual") || n.starts_with("ajuda") || n.ends_with(" help") { return true; }
    if da_loja { return false; }
    let Some(a) = alvo.map(str::to_lowercase) else { return true };
    let arquivo = a.rsplit('\\').next().unwrap_or_default();
    // Ferramentas do próprio Windows, como o Editor do Registro, não têm por que abrir sozinhas.
    !a.ends_with(".exe") || a.starts_with(windows) || arquivo.starts_with("unins")
}

/// O nome do programa sem o que o Windows não aceita em arquivo.
fn nome_de_arquivo(nome: &str) -> String {
    let limpo: String = nome.chars().map(|c| if c.is_control() || r#"\/:*?"<>|"#.contains(c) { ' ' } else { c }).take(80).collect();
    limpo.trim().to_string()
}

/// Uma linha por programa, sem repetir quem está no menu Iniciar e também cadastrado.
fn juntar(apps: Vec<App>, achados: Vec<Achado>, windows: &str) -> Vec<Programa> {
    let minusculo = |a: &Option<String>| a.as_ref().map(|a| a.to_lowercase());
    let mut quantos: HashMap<String, usize> = HashMap::new();
    for a in &apps { if let Some(x) = minusculo(&a.alvo) { *quantos.entry(x).or_default() += 1; } }
    let mut v: Vec<(Programa, Option<String>, Option<String>)> = vec![];
    for a in apps {
        if v.iter().any(|(p, ..)| p.nome.eq_ignore_ascii_case(&a.nome)) { continue; }
        let alvo = minusculo(&a.alvo);
        v.push((Programa { nome: a.nome, editora: None, icone: a.icone, comando: a.alvo.unwrap_or_default(), ligado: false, cadastros: vec![], app: Some(a.id) }, alvo, a.pacote.map(|p| p.to_lowercase())));
    }
    for x in achados {
        let (alvo, pacote) = (minusculo(&x.alvo), x.pacote.as_ref().map(|p| p.to_lowercase()));
        // Dois itens do menu com o mesmo .exe, ou um .exe do Windows que abre outros, não dizem qual programa é.
        let certo = alvo.as_ref().filter(|a| !a.starts_with(windows) && quantos.get(*a).copied().unwrap_or(1) == 1);
        // O atalho que o próprio Lince cria leva ao menu Iniciar, sem dizer o .exe: aí vale o nome.
        let atalho = certo.is_none() && matches!(x.cadastro, Cadastro::Windows { chave: LIBERADOS_PASTA, .. });
        let onde = v.iter().position(|(p, a, pac)| pacote.is_some() && *pac == pacote || certo.is_some() && a.as_ref() == certo || atalho && p.app.is_some() && nome_de_arquivo(&p.nome).eq_ignore_ascii_case(&x.nome))
            .or_else(|| { let a = minusculo(&aberto_pelo_update(&x.comando)).filter(|a| quantos.get(a) == Some(&1))?; v.iter().position(|(_, b, _)| b.as_ref() == Some(&a)) });
        match onde {
            Some(i) => {
                let p = &mut v[i].0;
                if (x.alvo.is_some() || x.pacote.is_some()) && (p.cadastros.is_empty() || x.ligado && !p.ligado) { p.comando = x.comando; }
                p.ligado |= x.ligado;
                p.cadastros.push((x.cadastro, x.ligado));
            }
            None => v.push((Programa { nome: x.nome, editora: None, icone: None, comando: x.comando, ligado: x.ligado, cadastros: vec![(x.cadastro, x.ligado)], app: None }, alvo, pacote)),
        }
    }
    v.into_iter().map(|x| x.0).filter(|p| !p.cadastros.is_empty() || !p.nome.is_empty()).collect()
}

// ---------- Registro ----------
/// O nome da subchave de StartupApproved em que está cada origem.
fn liberados(chave: &str, todos: bool, escrever: bool) -> windows_registry::Result<Key> {
    let raiz = if todos { LOCAL_MACHINE } else { CURRENT_USER };
    if escrever { raiz.create(chave) } else { raiz.open(chave) }
}
const LIBERADOS32: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run32";
const LIBERADOS_PASTA: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\StartupFolder";

/// O mesmo valor de 12 bytes que o Gerenciador de Tarefas grava. O resto é a hora em que foi desativado.
fn marca(ligar: bool) -> [u8; 12] {
    let mut m = [0u8; 12];
    m[0] = if ligar { 2 } else { 3 };
    if !ligar { m[4..].copy_from_slice(&(((lince_agente::sistema::agora() + 11_644_473_600) as u64) * 10_000_000).to_le_bytes()); }
    m
}

fn do_registro(caminho: &str, chave: &'static str, todos: bool) -> Vec<Achado> {
    let raiz = if todos { LOCAL_MACHINE } else { CURRENT_USER };
    let Ok(k) = raiz.open(caminho) else { return vec![] };
    let aprova = liberados(chave, todos, false).ok();
    let Ok(valores) = k.values() else { return vec![] };
    valores.filter(|(n, v)| !n.is_empty() && matches!(v.ty(), Type::String | Type::ExpandString)).filter_map(|(nome, _)| {
        let comando = expandir(&k.get_string(&nome).ok()?);
        // O Lince cuida do próprio cadastro.
        if comando.is_empty() || !todos && nome == "Lince" { return None; }
        let ligado = aprova.as_ref().is_none_or(|a| liberado(a, &nome));
        Some(Achado { ligado, alvo: alvo_do_comando(&comando), nome: nome.clone(), comando, pacote: None, cadastro: Cadastro::Windows { chave, nome, todos } })
    }).collect()
}

/// As tarefas de início dos apps da Loja. 2 e 4 são ligado; 3 e 4, decididos pela empresa.
fn da_loja() -> Vec<Achado> {
    let Ok(raiz) = CURRENT_USER.open(LOJA) else { return vec![] };
    let Ok(pacotes) = raiz.keys() else { return vec![] };
    pacotes.flat_map(|p| {
        let tarefas: Vec<Achado> = raiz.open(&p).ok().and_then(|k| Some((k.keys().ok()?.collect::<Vec<_>>(), k))).map_or(vec![], |(t, k)| t.into_iter().filter_map(|t| {
            let estado = k.open(&t).ok()?.get_u32("State").ok()?;
            // "Microsoft.YourPhone_8wekyb3d8bbwe": o nome do meio serve se o app não estiver no menu Iniciar.
            let nome = p.split('_').next()?.rsplit('.').next()?.to_string();
            Some(Achado { cadastro: Cadastro::Loja(format!("{p}\\{t}")), ligado: matches!(estado, 2 | 4), nome, comando: format!("App da Loja: {p}"), alvo: None, pacote: Some(p.clone()) })
        }).collect());
        tarefas
    }).collect()
}

fn mudar_um(c: &Cadastro, ligar: bool) -> Result<(), Erro> {
    match c {
        Cadastro::Lince => mudar_abertura(ligar).map_err(Erro::Outro),
        Cadastro::Windows { chave, nome, todos } => liberados(chave, *todos, true).and_then(|k| k.set_bytes(nome, Type::Bytes, &marca(ligar))).map_err(|e| if *todos { Erro::Administrador } else { Erro::Outro(e.to_string()) }),
        Cadastro::Loja(onde) => {
            let k = CURRENT_USER.options().read().write().open(format!("{LOJA}\\{onde}")).map_err(|_| Erro::SoNoWindows)?;
            if matches!(k.get_u32("State"), Ok(3 | 4)) { return Err(Erro::SoNoWindows); }
            let novo = if ligar { 2 } else { 1 };
            let _ = k.set_u32("State", novo);
            if k.get_u32("State") == Ok(novo) { Ok(()) } else { Err(Erro::SoNoWindows) }
        }
    }
}

/// Vale na próxima vez que a pessoa entrar no Windows. Devolve os cadastros como ficaram.
pub fn mudar(p: &Programa, ligar: bool) -> Result<Vec<(Cadastro, bool)>, Erro> {
    let mut cadastros = p.cadastros.clone();
    if ligar {
        // Um basta: dois cadastros abririam o programa duas vezes. Primeiro os desta conta.
        cadastros.sort_by_key(|c| matches!(c.0, Cadastro::Windows { todos: true, .. }));
        match cadastros.first_mut() {
            Some(c) => { mudar_um(&c.0, true)?; c.1 = true; }
            None => {
                let nome = criar_atalho(p.app.as_deref().ok_or_else(|| Erro::Outro("o programa não está no menu Iniciar".into()))?, &p.nome).map_err(|e| Erro::Outro(e.to_string()))?;
                let c = Cadastro::Windows { chave: LIBERADOS_PASTA, nome, todos: false };
                mudar_um(&c, true)?;
                cadastros.push((c, true));
            }
        }
    } else {
        for c in cadastros.iter_mut().filter(|c| c.1) { mudar_um(&c.0, false)?; c.1 = false; }
    }
    Ok(cadastros)
}

// ---------- Menu Iniciar e atalhos ----------
/// O Windows exige avisar que esta linha de execução vai usar o menu Iniciar.
struct Com(bool);
impl Com {
    fn novo() -> Self { Self(unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.is_ok()) }
}
impl Drop for Com {
    fn drop(&mut self) { if self.0 { unsafe { CoUninitialize() } } }
}

fn solta(p: PWSTR) -> Option<String> {
    unsafe {
        let t = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as _));
        t.filter(|t| !t.is_empty())
    }
}

/// O .exe por trás de um item (System.Link.TargetParsingPath).
const ALVO: PROPERTYKEY = PROPERTYKEY { fmtid: windows::core::GUID::from_u128(0xb9b4b3fc_2b51_4a42_b5d8_324146afcf25), pid: 2 };

fn do_menu(windows: &str) -> windows::core::Result<Vec<App>> {
    const LADO: i32 = 32;
    let mut v = vec![];
    unsafe {
        let pasta: IShellItem = SHGetKnownFolderItem(&FOLDERID_AppsFolder, KF_FLAG_DEFAULT, None)?;
        let todos: IEnumShellItems = pasta.BindToHandler(None, &BHID_EnumItems)?;
        loop {
            let mut um = [None];
            if todos.Next(&mut um, None).is_err() { break; }
            let [Some(item)] = um else { break };
            let (Some(nome), Some(id)) = (item.GetDisplayName(SIGDN_NORMALDISPLAY).ok().and_then(solta), item.GetDisplayName(SIGDN_PARENTRELATIVEPARSING).ok().and_then(solta)) else { continue };
            let alvo = item.cast::<IShellItem2>().and_then(|i| i.GetString(&ALVO)).ok().and_then(solta);
            let pacote = if alvo.is_none() { id.split_once('!').map(|x| x.0.to_string()) } else { None };
            if nao_e_programa(&nome, alvo.as_deref(), pacote.is_some(), windows) { continue; }
            let desenho = item.cast::<IShellItemImageFactory>().and_then(|f| f.GetImage(SIZE { cx: LADO, cy: LADO }, SIIGBF_ICONONLY)).ok().and_then(|b| {
                let i = figura_pronta(b.0, LADO as usize);
                let _ = DeleteObject(b.into());
                i
            });
            v.push(App { nome, id, alvo, pacote, icone: desenho });
        }
    }
    Ok(v)
}

fn pasta_de_inicio(todos: bool) -> Option<PathBuf> {
    unsafe { SHGetKnownFolderPath(if todos { &FOLDERID_CommonStartup } else { &FOLDERID_Startup }, KF_FLAG_DEFAULT, None) }.ok().and_then(solta).map(Into::into)
}

/// Aonde um atalho leva.
fn alvo_do_atalho(arquivo: &Path) -> windows::core::Result<String> {
    unsafe {
        let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        l.cast::<IPersistFile>()?.Load(&HSTRING::from(arquivo.as_os_str()), STGM_READ)?;
        let mut b = [0u16; 1024];
        l.GetPath(&mut b, std::ptr::null_mut(), 0)?;
        Ok(String::from_utf16_lossy(&b[..b.iter().position(|x| *x == 0).unwrap_or(0)]))
    }
}

fn da_pasta(todos: bool) -> Vec<Achado> {
    let Some(arquivos) = pasta_de_inicio(todos).and_then(|p| std::fs::read_dir(p).ok()) else { return vec![] };
    let aprova = liberados(LIBERADOS_PASTA, todos, false).ok();
    arquivos.filter_map(|a| {
        let a = a.ok()?.path();
        let arquivo = a.file_name()?.to_string_lossy().into_owned();
        if arquivo.eq_ignore_ascii_case("desktop.ini") { return None; }
        let alvo = if a.extension().is_some_and(|e| e.eq_ignore_ascii_case("lnk")) { alvo_do_atalho(&a).ok().filter(|t| !t.is_empty()) } else { Some(a.to_string_lossy().into_owned()) };
        Some(Achado { ligado: aprova.as_ref().is_none_or(|k| liberado(k, &arquivo)), nome: a.file_stem()?.to_string_lossy().into_owned(), comando: alvo.clone().unwrap_or_else(|| a.to_string_lossy().into_owned()), alvo, pacote: None,
            cadastro: Cadastro::Windows { chave: LIBERADOS_PASTA, nome: arquivo, todos } })
    }).collect()
}

/// Um atalho na pasta de início desta conta, que serve também para apps da Loja. Devolve o nome do arquivo.
fn criar_atalho(app: &str, nome: &str) -> windows::core::Result<String> {
    let _com = Com::novo();
    let arquivo = format!("{}.lnk", nome_de_arquivo(nome));
    unsafe {
        let item: IShellItem = SHCreateItemFromParsingName(&HSTRING::from(format!("shell:AppsFolder\\{app}")), None)?;
        let ids = SHGetIDListFromObject(&item)?;
        let r = (|| {
            let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
            l.SetIDList(ids)?;
            let pasta = pasta_de_inicio(false).ok_or_else(windows::core::Error::from_thread)?;
            let _ = std::fs::create_dir_all(&pasta);
            l.cast::<IPersistFile>()?.Save(PCWSTR(HSTRING::from(pasta.join(&arquivo).as_os_str()).as_ptr()), true)
        })();
        CoTaskMemFree(Some(ids as _));
        r.map(|_| arquivo)
    }
}

/// Demora alguns segundos: chame fora da linha da janela.
pub fn listar() -> Vec<Programa> {
    let _com = Com::novo();
    let windows = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into()).to_lowercase() + "\\";
    let apps = do_menu(&windows).unwrap_or_else(|e| { eprintln!("não li o menu Iniciar: {e}"); vec![] });
    let eu = std::env::current_exe().map_or(String::new(), |e| e.to_string_lossy().into_owned());
    let mut achados = vec![Achado { cadastro: Cadastro::Lince, ligado: abre_com_windows(), nome: "Lince".into(), comando: comando_de_abertura(), alvo: Some(eu), pacote: None }];
    achados.extend(do_registro(RUN, LIBERADOS, false));
    achados.extend(do_registro(RUN, LIBERADOS, true));
    achados.extend(do_registro(RUN32, LIBERADOS32, true));
    achados.extend(da_pasta(false).into_iter().chain(da_pasta(true)).chain(da_loja()));
    let mut v = juntar(apps, achados, &windows);
    for p in &mut v {
        let alvo = alvo_do_comando(&p.comando).filter(|_| !p.comando.starts_with("App da Loja"));
        let (descricao, editora) = alvo.as_deref().map_or((None, None), versao);
        p.editora = editora;
        // Quem só existe no cadastro costuma ter um nome de programador: vale o que o próprio programa diz.
        if p.app.is_none() {
            match p.cuidado() {
                Some(Cuidado::Seguranca) => p.nome = "Segurança do Windows".into(),
                Some(Cuidado::Lince) => p.nome = "Lince".into(),
                None => if let Some(d) = descricao { p.nome = d; },
            }
        }
        if p.icone.is_none() { p.icone = alvo.as_deref().and_then(icone); }
    }
    v
}

#[cfg(test)]
mod testes {
    use super::*;

    fn app(nome: &str, alvo: &str) -> App { App { nome: nome.into(), id: nome.into(), alvo: Some(alvo.into()), pacote: None, icone: None } }
    fn achado(nome: &str, comando: &str, ligado: bool, todos: bool) -> Achado {
        Achado { cadastro: Cadastro::Windows { chave: LIBERADOS, nome: nome.into(), todos }, ligado, nome: nome.into(), comando: comando.into(), alvo: alvo_do_comando(comando), pacote: None }
    }

    #[test]
    fn acha_o_programa_no_comando() {
        for (c, a) in [(r#""C:\Arquivos X\a.exe" --b "c""#, r"C:\Arquivos X\a.exe"), (r"C:\Arquivos X\a.EXE /b", r"C:\Arquivos X\a.EXE"), ("rundll32 x.dll,Y", "rundll32")] {
            assert_eq!(alvo_do_comando(c).as_deref(), Some(a));
        }
        assert_eq!(alvo_do_comando("  "), None);
        std::env::set_var("LINCE_T", r"C:\t");
        assert_eq!(expandir(r"%LINCE_T%\a.exe 100% %NAO_HA% %LINCE_T%"), r"C:\t\a.exe 100% %NAO_HA% C:\t");
    }

    #[test]
    fn so_entra_o_que_e_programa() {
        let w = r"c:\windows\";
        for (nome, alvo) in [("Desinstalar X", r"C:\x\a.exe"), ("X", r"C:\x\unins000.exe"), ("Site", "https://x.y"), ("Editor do Registro", r"C:\Windows\regedit.exe"), ("Leia-me", r"C:\x\a.exe")] {
            assert!(nao_e_programa(nome, Some(alvo), false, w), "{nome}");
        }
        assert!(!nao_e_programa("Chrome", Some(r"C:\x\chrome.exe"), false, w) && !nao_e_programa("Calculadora", None, true, w) && nao_e_programa("Pasta", None, false, w));
    }

    #[test]
    fn junta_sem_repetir() {
        let w = r"c:\windows\";
        let apps = vec![app("Chrome", r"C:\x\chrome.exe"), app("Word", r"C:\o\word.exe"), app("Um", r"C:\z\mesmo.exe"), app("Dois", r"C:\z\mesmo.exe"), App { alvo: None, pacote: Some("Teams_1".into()), ..app("Teams", "") }];
        let achados = vec![
            achado("GoogleChromeAutoLaunch", r#""c:\X\Chrome.exe" --sem-janela"#, true, false), achado("Chrome2", r"C:\x\chrome.exe", false, true),
            achado("Mesmo", r"C:\z\mesmo.exe", true, false), achado("Vigia", r"C:\v\vigia.exe", false, false), achado("Vigia", r"C:\v\vigia.exe", true, true),
            Achado { cadastro: Cadastro::Loja("teams_1\\t".into()), ligado: true, nome: "x".into(), comando: "App da Loja".into(), alvo: None, pacote: Some("teams_1".into()) },
        ];
        let v = juntar(apps, achados, w);
        let r: Vec<_> = v.iter().map(|p| (p.nome.as_str(), p.ligado, p.cadastros.len())).collect();
        assert_eq!(r, [("Chrome", true, 2), ("Word", false, 0), ("Um", false, 0), ("Dois", false, 0), ("Teams", true, 1), ("Mesmo", true, 1), ("Vigia", true, 2)]);
        assert!(v[0].comando.ends_with("--sem-janela"));
    }

    #[test]
    fn junta_quem_abre_pelo_update() {
        let comando = r#""C:\d\Update.exe" --processStart Discord.exe --process-start-args "--start-inactive""#;
        for alvo in [r"C:\d\Discord.exe", r"C:\d\Update.exe"] {
            let v = juntar(vec![app("Discord", alvo)], vec![achado("Discord", comando, true, false)], r"c:\windows\");
            assert_eq!(v.iter().map(|p| (p.nome.as_str(), p.ligado, p.cadastros.len())).collect::<Vec<_>>(), [("Discord", true, 1)], "{alvo}");
        }
        assert_eq!(aberto_pelo_update(r#""C:\d\Update.exe" --processStart "Meu App.exe""#).as_deref(), Some(r"C:\d\Meu App.exe"));
        assert_eq!([r"C:\d\Update.exe", r"C:\d\Update.exe --processStart", r"C:\d\a.exe --processStart b.exe"].map(aberto_pelo_update), [None, None, None]);
    }

    #[test]
    fn reconhece_o_atalho_que_o_lince_criou() {
        let da_loja = |nome: &str| App { alvo: None, pacote: Some(format!("{nome}_1")), ..app(nome, "") };
        let atalho = |nome: &str| Achado { cadastro: Cadastro::Windows { chave: LIBERADOS_PASTA, nome: format!("{nome}.lnk"), todos: false }, alvo: None, ..achado(nome, r"C:\inicio\x.lnk", true, false) };
        let v = juntar(vec![da_loja("Calculadora"), app("Um: teste", r"C:\z\um.exe")], vec![atalho("Calculadora"), atalho("Um  teste")], r"c:\windows\");
        assert_eq!(v.iter().map(|p| (p.nome.as_str(), p.ligado, p.cadastros.len())).collect::<Vec<_>>(), [("Calculadora", true, 1), ("Um: teste", true, 1)]);
        assert_eq!(v[1].comando, r"C:\z\um.exe");
    }

    #[test]
    fn desativa_como_o_gerenciador_de_tarefas_e_nao_apaga() {
        let onde = format!(r"Software\LinceTeste{}", std::process::id());
        let k = CURRENT_USER.create(&onde).unwrap();
        assert!(liberado(&k, "a"));
        k.set_bytes("a", Type::Bytes, &marca(false)).unwrap();
        assert!(!liberado(&k, "a"));
        k.set_bytes("a", Type::Bytes, &marca(true)).unwrap();
        assert!(liberado(&k, "a"));
        CURRENT_USER.remove_tree(&onde).unwrap();
    }

    #[test]
    fn le_o_que_ha_neste_pc() {
        let v = listar();
        assert_eq!(v.iter().filter(|p| p.cuidado() == Some(Cuidado::Lince)).count(), 1);
    }
}
