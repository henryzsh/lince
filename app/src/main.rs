//! O app do técnico: recebe os agentes, fica perto do relógio e mostra as telas de `telas/`.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use destoa_central::{agora, exemplo, regras::Problema, Uso, Aviso, Central, Diagnostico, Pc, TipoDeAviso};
use serde::Serialize;
use std::{error::Error, net::TcpListener, os::windows::process::CommandExt, path::Path, sync::Arc, thread, time::Duration};
use tauri::{
    image::Image,
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Manager, State, WebviewUrl, WebviewWindowBuilder, WindowEvent,
};
use tauri_plugin_autostart::ManagerExt;
use windows::{core::h, UI::Notifications::{ToastNotification, ToastNotificationManager, ToastTemplateType}};

const PORTA: &str = "0.0.0.0:4780";
/// O mesmo do tauri.conf.json: é o nome pelo qual o Windows conhece as notificações do app.
const IDENTIDADE: &str = "io.github.destoa";
const ENDERECO: &str = "destoa:";
const ESCONDIDO: &str = "--escondido";

struct App {
    central: Arc<Central>,
    exemplo: bool,
    /// Por que o app não está recebendo dados, se for o caso.
    sem_porta: Option<String>,
}

type Res<T> = Result<T, String>;
fn texto(e: impl ToString) -> String {
    e.to_string()
}

fn fuso() -> i64 {
    time::UtcOffset::current_local_offset().map_or(0, |f| f.whole_seconds().into())
}

fn comeco(t: i64, fuso: i64) -> i64 {
    ((t + fuso).div_euclid(86400) - 6) * 86400 - fuso
}

#[derive(Serialize)]
struct Linha {
    #[serde(flatten)]
    pc: Pc,
    problemas: Vec<Problema>,
    minutos_medidos: usize,
    ultimo: Option<Uso>,
    faixa: Vec<[Option<u8>; 3]>,
    /// Quando foi cada falha dos 7 dias da faixa.
    falhas: Vec<i64>,
}

#[derive(Serialize)]
struct Estado {
    agora: i64,
    /// Meia-noite, no fuso do técnico, do primeiro dia da faixa.
    comeco: i64,
    versao: &'static str,
    exemplo: bool,
    sem_porta: Option<String>,
    pcs: Vec<Linha>,
    aguardando: Vec<Pc>,
}

// `async` tira os comandos da linha de execução da janela: ela não congela enquanto o banco responde.
#[tauri::command(async)]
fn estado(app: State<App>) -> Res<Estado> {
    let t = agora();
    let comeco = comeco(t, fuso());
    let (mut pcs, mut aguardando) = (vec![], vec![]);
    for pc in app.central.pcs().map_err(texto)? {
        if !pc.aprovado {
            aguardando.push(pc);
            continue;
        }
        let d = app.central.diagnosticar(pc.id, t, fuso()).map_err(texto)?;
        let falhas = d.linha_do_tempo.iter().map(|f| f.t).filter(|f| *f >= comeco).collect();
        pcs.push(Linha { pc, problemas: d.problemas, minutos_medidos: d.minutos_medidos, ultimo: d.ultimo, faixa: d.faixa, falhas });
    }
    // Piores primeiro: o problema mais grave, depois o mais urgente, depois a quantidade.
    pcs.sort_by_key(|l| (l.problemas.first().map_or((3, 0), |p| (2 - p.nivel as u8, p.quando as u8)), std::cmp::Reverse(l.problemas.len())));
    Ok(Estado { agora: t, comeco, versao: env!("CARGO_PKG_VERSION"), exemplo: app.exemplo, sem_porta: app.sem_porta.clone(), pcs, aguardando })
}

#[derive(Serialize)]
struct Detalhe {
    agora: i64,
    comeco: i64,
    pc: Pc,
    diagnostico: Diagnostico,
}

/// `None` se o PC foi removido.
#[tauri::command(async)]
fn pc(app: State<App>, id: i64) -> Res<Option<Detalhe>> {
    let (t, fuso) = (agora(), fuso());
    let Some(pc) = app.central.pcs().map_err(texto)?.into_iter().find(|p| p.id == id && p.aprovado) else { return Ok(None) };
    let diagnostico = app.central.diagnosticar(id, t, fuso).map_err(texto)?;
    Ok(Some(Detalhe { agora: t, comeco: comeco(t, fuso), pc, diagnostico }))
}

#[tauri::command(async)]
fn aprovar(app: State<App>, id: i64) -> Res<bool> {
    app.central.aprovar(id).map_err(texto)
}

#[tauri::command(async)]
fn remover(app: State<App>, id: i64) -> Res<bool> {
    app.central.remover(id).map_err(texto)
}

/// O comando que instala o agente apontando para este app.
#[tauri::command(async)]
fn convite(app: State<App>) -> Res<String> {
    let nome = if app.exemplo { "PC-DO-TECNICO".into() } else { std::env::var("COMPUTERNAME").map_err(texto)? };
    Ok(format!(".\\destoa-agente.exe instalar {nome} {}", app.central.chave_publica()))
}

/// Abre a pasta com o agente selecionado, para o técnico copiar.
#[tauri::command(async)]
fn mostrar_agente() -> Res<()> {
    let arquivo = std::env::current_exe().map_err(texto)?.with_file_name("destoa-agente.exe");
    if !arquivo.exists() {
        return Err("O arquivo do agente não está junto do Destoa. Instale o Destoa de novo.".into());
    }
    // O Explorador só entende as aspas em volta do caminho, não do argumento inteiro.
    std::process::Command::new("explorer.exe").raw_arg(format!("/select,\"{}\"", arquivo.display())).spawn().map(|_| ()).map_err(texto)
}

#[tauri::command(async)]
fn abre_com_windows(app: AppHandle) -> Res<bool> {
    app.autolaunch().is_enabled().map_err(texto)
}

#[tauri::command(async)]
fn mudar_abertura(app: AppHandle, ligar: bool) -> Res<()> {
    let a = app.autolaunch();
    if ligar { a.enable() } else { a.disable() }.map_err(texto)
}

/// Os botões da barra de título, que é desenhada pelas telas.
#[tauri::command]
fn janela(janela: tauri::Window, acao: &str) -> Res<()> {
    match acao {
        "minimizar" => janela.minimize(),
        "maximizar" if janela.is_maximized().map_err(texto)? => janela.unmaximize(),
        "maximizar" => janela.maximize(),
        _ => janela.close(),
    }
    .map_err(texto)
}

#[tauri::command(async)]
fn avisos(app: State<App>) -> Res<Vec<TipoDeAviso>> {
    app.central.tipos_de_aviso().map_err(texto)
}

#[tauri::command(async)]
fn ligar_aviso(app: State<App>, tipo: String, ligar: bool) -> Res<()> {
    app.central.ligar_aviso(&tipo, ligar).map_err(texto)
}

#[tauri::command(async)]
fn testar_aviso() -> Res<()> {
    notificar("Teste do Destoa", "Os avisos vão chegar assim. Clique para abrir o app.", "ajustes").map_err(texto)
}

/// O Windows só mostra notificação de quem está registrado, e só entrega o clique a quem é dono do endereço.
fn registrar(pasta: &Path) -> Result<(), Box<dyn Error>> {
    let icone = pasta.join("icone.png");
    std::fs::write(&icone, include_bytes!("../icons/icon.png"))?;
    let k = windows_registry::CURRENT_USER.create(format!("Software\\Classes\\AppUserModelId\\{IDENTIDADE}"))?;
    k.set_string("DisplayName", "Destoa")?;
    k.set_string("IconUri", icone.to_string_lossy())?;
    let k = windows_registry::CURRENT_USER.create("Software\\Classes\\destoa")?;
    k.set_string("", "URL:Destoa")?;
    k.set_string("URL Protocol", "")?;
    k.create("shell\\open\\command")?.set_string("", format!("\"{}\" \"%1\"", std::env::current_exe()?.display()))?;
    Ok(())
}

/// O clique abre um endereço `destoa:`: funciona com o app aberto, escondido ou fechado.
fn notificar(titulo: &str, corpo: &str, destino: &str) -> windows::core::Result<()> {
    let xml = ToastNotificationManager::GetTemplateContent(ToastTemplateType::ToastText02)?;
    let raiz = xml.DocumentElement()?;
    raiz.SetAttribute(h!("activationType"), h!("protocol"))?;
    raiz.SetAttribute(h!("launch"), &format!("{ENDERECO}{destino}").into())?;
    let linhas = xml.GetElementsByTagName(h!("text"))?;
    for (i, t) in [titulo, corpo].into_iter().enumerate() {
        // Nó de texto: nada do que vem de um PC é lido como marcação.
        linhas.Item(i as u32)?.AppendChild(&xml.CreateTextNode(&t.into())?)?;
    }
    ToastNotificationManager::CreateToastNotifierWithId(&IDENTIDADE.into())?.Show(&ToastNotification::CreateToastNotification(&xml)?)
}

/// A tela pedida em `destoa:pc/3`. Qualquer programa pode chamar esse endereço: só passa o que está aqui.
fn rota(args: &[String]) -> String {
    let Some(d) = args.iter().find_map(|a| a.strip_prefix(ENDERECO)) else { return String::new() };
    match d.strip_prefix("pc/").and_then(|n| n.parse::<u32>().ok()) {
        Some(n) => format!("#/pc/{n}"),
        None if d == "ajustes" => "#/ajustes".into(),
        None => "#/".into(),
    }
}

/// Até 3 avisos, um por um. Mais que isso, um só com o resumo.
fn textos(mut novos: Vec<Aviso>) -> Vec<(String, String, String)> {
    if novos.len() <= 3 {
        return novos.into_iter().map(|a| (format!("{}: {}", a.nome, a.titulo), a.texto, format!("pc/{}", a.pc))).collect();
    }
    let total = novos.len();
    novos.dedup_by_key(|a| a.pc); // chegam agrupados por PC
    let nomes: Vec<_> = novos.iter().take(4).map(|a| a.nome.as_str()).collect();
    let resto = match novos.len() - nomes.len() { 0 => String::new(), n => format!(" e mais {n}") };
    vec![(format!("{total} problemas novos"), format!("{}{resto}", nomes.join(", ")), String::new())]
}

fn vigiar(c: Arc<Central>) {
    loop {
        thread::sleep(Duration::from_secs(60));
        match c.avisos(agora(), fuso()) {
            Ok(novos) => {
                for (titulo, corpo, destino) in textos(novos) {
                    if let Err(e) = notificar(&titulo, &corpo, &destino) {
                        eprintln!("não mostrei o aviso: {e}");
                    }
                }
            }
            Err(e) => eprintln!("não procurei avisos: {e}"),
        }
    }
}

/// A janela é criada na primeira vez que alguém a abre: quem inicia com o Windows não paga por ela.
/// `rota` vazia deixa a pessoa na tela em que estava.
fn mostrar(app: &AppHandle, rota: &str) {
    let aberta = app.get_webview_window("principal");
    if let (Some(j), false) = (&aberta, rota.is_empty()) {
        let _ = j.eval(format!("location.hash = '{rota}'")); // só rotas montadas aqui, nunca texto de um PC
    }
    let janela = aberta.map_or_else(
        || WebviewWindowBuilder::new(app, "principal", WebviewUrl::App(format!("index.html{rota}").into())).title("Destoa").inner_size(1280.0, 820.0).min_inner_size(900.0, 560.0).decorations(false).build(),
        Ok,
    );
    match janela {
        Ok(j) => {
            let _ = (j.show(), j.unminimize(), j.set_focus());
        }
        Err(e) => eprintln!("não abri a janela: {e}"),
    }
}

fn abrir(app: &AppHandle, exemplo: bool) -> Result<App, Box<dyn Error>> {
    if exemplo {
        let central = Central::abrir(Path::new(":memory:"))?;
        exemplo::encher(&central, fuso())?;
        return Ok(App { central: Arc::new(central), exemplo, sem_porta: None });
    }
    // As duas variáveis servem para testar sem mexer nos dados de verdade nem abrir a porta para a rede.
    let pasta = std::env::var_os("DESTOA_DADOS").map_or_else(|| app.path().app_local_data_dir(), |p| Ok(p.into()))?;
    std::fs::create_dir_all(&pasta)?;
    let central = Arc::new(Central::abrir(&pasta.join("destoa.db"))?);
    let endereco = std::env::var("DESTOA_ESCUTA").unwrap_or_else(|_| PORTA.into());
    let sem_porta = match TcpListener::bind(&endereco) {
        Ok(porta) => {
            let c = central.clone();
            thread::spawn(move || c.escutar(porta));
            None
        }
        Err(e) => Some(format!("Não consegui usar a porta {}: {e}", endereco.rsplit(':').next().unwrap_or_default())),
    };
    // Sem registro o app funciona igual, só não notifica.
    if let Err(e) = registrar(&pasta) {
        eprintln!("não registrei as notificações: {e}");
    }
    let c = central.clone();
    thread::spawn(move || vigiar(c));
    let c = central.clone();
    thread::spawn(move || loop {
        if let Err(e) = c.limpar(agora()) {
            eprintln!("não apaguei os dados antigos: {e}");
        }
        thread::sleep(Duration::from_secs(6 * 3600));
    });
    Ok(App { central, exemplo, sem_porta })
}

fn bandeja(app: &AppHandle) -> tauri::Result<()> {
    let ver = MenuItem::with_id(app, "abrir", "Abrir o Destoa", true, None::<&str>)?;
    let sair = MenuItem::with_id(app, "sair", "Sair e parar de receber", true, None::<&str>)?;
    TrayIconBuilder::new()
        .icon(Image::from_bytes(include_bytes!("../icons/bandeja.png"))?)
        .tooltip("Destoa")
        .menu(&Menu::with_items(app, &[&ver, &sair])?)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, e| match e.id.as_ref() {
            "abrir" => mostrar(app, ""),
            _ => app.exit(0),
        })
        .on_tray_icon_event(|i, e| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e {
                mostrar(i.app_handle(), "");
            }
        })
        .build(app)?;
    Ok(())
}

fn main() {
    let tem = |a: &str| std::env::args().any(|x| x == a);
    let (exemplo, escondido) = (tem("--exemplo"), tem(ESCONDIDO));
    let mut b = tauri::Builder::default();
    if !exemplo {
        // Precisa ser o primeiro: abrir de novo só mostra a janela que já existe.
        b = b.plugin(tauri_plugin_single_instance::init(|app, args, _| mostrar(app, &rota(&args))));
    }
    let r = b
        .plugin(tauri_plugin_autostart::Builder::new().arg(ESCONDIDO).build())
        .invoke_handler(tauri::generate_handler![estado, pc, aprovar, remover, convite, mostrar_agente, abre_com_windows, mudar_abertura, janela, avisos, ligar_aviso, testar_aviso])
        .on_window_event(move |j, e| {
            // Fechar só esconde: o app continua recebendo. O exemplo não recebe nada, então fecha de verdade.
            if let (WindowEvent::CloseRequested { api, .. }, false) = (e, exemplo) {
                api.prevent_close();
                let _ = j.hide();
                // Quem fecha no X acha que encerrou: conta uma vez que não.
                if j.state::<App>().central.primeira_vez("fechar").unwrap_or(false) {
                    if let Err(e) = notificar("O Destoa continua aberto", "Ele segue recebendo e avisando, perto do relógio. Para encerrar, clique com o botão direito no ícone e escolha Sair.", "") {
                        eprintln!("não mostrei o aviso: {e}");
                    }
                }
            }
        })
        .setup(move |app| {
            let h = app.handle();
            let estado = abrir(h, exemplo)?;
            app.manage(estado);
            if !exemplo {
                bandeja(h)?;
            }
            if !escondido {
                mostrar(h, &rota(&std::env::args().collect::<Vec<_>>()));
            }
            Ok(())
        })
        .build(tauri::generate_context!());
    match r {
        Ok(app) => app.run(move |_, e| {
            if let (tauri::RunEvent::ExitRequested { api, code: None, .. }, false) = (e, exemplo) {
                api.prevent_exit(); // sem janela aberta, continua perto do relógio
            }
        }),
        Err(e) => {
            eprintln!("O Destoa não abriu: {e}");
            std::process::exit(1);
        }
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn endereco_de_fora_so_abre_tela_conhecida() {
        let r = |a: &str| rota(&["destoa.exe".into(), a.into()]);
        assert_eq!([r("destoa:pc/12"), r("destoa:ajustes"), r("destoa:"), r("--escondido")], ["#/pc/12", "#/ajustes", "#/", ""]);
        for ruim in ["destoa:pc/1';alert(1)//", "destoa:pc/-1", "destoa:';alert(1)//", "destoa://pc/1"] {
            assert_eq!(r(ruim), "#/", "{ruim}");
        }
    }

    #[test]
    fn muitos_avisos_viram_um_resumo() {
        let a = |pc: i64| Aviso { pc, nome: format!("PC-{pc}"), titulo: "Tela azul".into(), texto: "x".into() };
        assert!(textos(vec![]).is_empty());
        assert_eq!(textos(vec![a(1), a(1), a(2)])[2], ("PC-2: Tela azul".into(), "x".into(), "pc/2".into()));
        assert_eq!(textos(vec![a(1), a(1), a(2), a(3)]), [("4 problemas novos".into(), "PC-1, PC-2, PC-3".into(), String::new())]);
        assert_eq!(textos((1..=6).map(a).collect())[0].1, "PC-1, PC-2, PC-3, PC-4 e mais 2");
    }
}
