//! O app do técnico: recebe os agentes, fica perto do relógio e mostra as telas de `telas/`.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use destoa_central::{agora, exemplo, regras::Problema, Central, Diagnostico, Pc};
use serde::Serialize;
use std::{error::Error, net::TcpListener, path::Path, sync::Arc, thread, time::Duration};
use tauri::{
    image::Image,
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Manager, State, WebviewUrl, WebviewWindowBuilder, WindowEvent,
};
use tauri_plugin_autostart::ManagerExt;

const PORTA: &str = "0.0.0.0:4780";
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

#[derive(Serialize)]
struct Linha {
    #[serde(flatten)]
    pc: Pc,
    problemas: Vec<Problema>,
    minutos_medidos: usize,
}

#[derive(Serialize)]
struct Estado {
    agora: i64,
    exemplo: bool,
    sem_porta: Option<String>,
    pcs: Vec<Linha>,
    aguardando: Vec<Pc>,
}

// `async` tira os comandos da linha de execução da janela: ela não congela enquanto o banco responde.
#[tauri::command(async)]
fn estado(app: State<App>) -> Res<Estado> {
    let t = agora();
    let (mut pcs, mut aguardando) = (vec![], vec![]);
    for pc in app.central.pcs().map_err(texto)? {
        if !pc.aprovado {
            aguardando.push(pc);
            continue;
        }
        let d = app.central.diagnosticar(pc.id, t, fuso()).map_err(texto)?;
        pcs.push(Linha { pc, problemas: d.problemas, minutos_medidos: d.minutos_medidos });
    }
    // Piores primeiro: o problema mais grave, depois o mais urgente, depois a quantidade.
    pcs.sort_by_key(|l| (l.problemas.first().map_or((3, 0), |p| (2 - p.nivel as u8, p.quando as u8)), std::cmp::Reverse(l.problemas.len())));
    Ok(Estado { agora: t, exemplo: app.exemplo, sem_porta: app.sem_porta.clone(), pcs, aguardando })
}

#[derive(Serialize)]
struct Detalhe {
    agora: i64,
    /// Meia-noite, no fuso do técnico, do primeiro dia da faixa.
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
    Ok(Some(Detalhe { agora: t, comeco: ((t + fuso).div_euclid(86400) - 6) * 86400 - fuso, pc, diagnostico }))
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

#[tauri::command(async)]
fn abre_com_windows(app: AppHandle) -> Res<bool> {
    app.autolaunch().is_enabled().map_err(texto)
}

#[tauri::command(async)]
fn mudar_abertura(app: AppHandle, ligar: bool) -> Res<()> {
    let a = app.autolaunch();
    if ligar { a.enable() } else { a.disable() }.map_err(texto)
}

/// A janela é criada na primeira vez que alguém a abre: quem inicia com o Windows não paga por ela.
fn mostrar(app: &AppHandle) {
    let janela = app.get_webview_window("principal").map_or_else(
        || WebviewWindowBuilder::new(app, "principal", WebviewUrl::default()).title("Destoa").inner_size(1160.0, 800.0).min_inner_size(480.0, 480.0).build(),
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
            "abrir" => mostrar(app),
            _ => app.exit(0),
        })
        .on_tray_icon_event(|i, e| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e {
                mostrar(i.app_handle());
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
        b = b.plugin(tauri_plugin_single_instance::init(|app, _, _| mostrar(app)));
    }
    let r = b
        .plugin(tauri_plugin_autostart::Builder::new().arg(ESCONDIDO).build())
        .invoke_handler(tauri::generate_handler![estado, pc, aprovar, remover, convite, abre_com_windows, mudar_abertura])
        .on_window_event(move |j, e| {
            // Fechar só esconde: o app continua recebendo. O exemplo não recebe nada, então fecha de verdade.
            if let (WindowEvent::CloseRequested { api, .. }, false) = (e, exemplo) {
                api.prevent_close();
                let _ = j.hide();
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
                mostrar(h);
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
