//! Lince: mostra a saúde deste PC e, no PC do técnico, a de todos os outros.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod dados;
mod leitura;
mod processos;
mod telas;
mod windows_api;

use dados::{fuso, Nucleo};
use futures::{channel::mpsc::{unbounded, UnboundedSender}, StreamExt};
use gpui_kit::{component::TitleBar, *};
use lince_central::{agora, Central};
use std::{borrow::Cow, error::Error, net::TcpListener, path::PathBuf, sync::Arc, thread, time::Duration};
use telas::Tela;
use tray_icon::{menu::{Menu, MenuEvent, MenuItem}, Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};
use windows_api::{notificar, registrar, rota, tecnico, textos, unico, Rota, ESCONDIDO};

const PORTA: &str = "0.0.0.0:4780";

enum Pedido { Mostrar(Rota), Sair }

/// Os desenhos do app junto com os ícones prontos.
struct Desenhos;
impl AssetSource for Desenhos {
    fn load(&self, nome: &str) -> Result<Option<Cow<'static, [u8]>>> {
        macro_rules! icones { ($($n:literal),*) => { match nome {
            "lince-atencao.svg" => Some(&include_bytes!("../../docs/marca/lince-atencao.svg")[..]),
            "lince-problema.svg" => Some(&include_bytes!("../../docs/marca/lince-problema.svg")[..]),
            $(concat!("icons/", $n, ".svg") => Some(&include_bytes!(concat!("../icons/lucide/", $n, ".svg"))[..]),)*
            _ => None,
        } } }
        match icones!("activity", "app-window", "battery", "cpu", "folder", "hard-drive", "memory-stick", "monitor", "wrench", "x", "zap") {
            Some(b) => Ok(Some(b.into())),
            None => assets::Assets.load(nome),
        }
    }
    fn list(&self, p: &str) -> Result<Vec<SharedString>> {
        assets::Assets.list(p)
    }
}

/// A janela aberta, se houver. No PC do técnico ela é destruída ao fechar: perto do relógio, o app quase não pesa.
struct Aberta(Option<(AnyWindowHandle, WeakEntity<Tela>)>);
impl Global for Aberta {}

fn mostrar(n: &Arc<Nucleo>, rota: Rota, cx: &mut App) {
    if let Some((janela, tela)) = &cx.global::<Aberta>().0 {
        let (janela, tela) = (*janela, tela.clone());
        let foi = janela.update(cx, |_, w, cx| {
            w.activate_window();
            let _ = tela.update(cx, |t, cx| t.abrir_rota(rota, cx));
        });
        if foi.is_ok() { return; }
    }
    let opcoes = WindowOptions {
        window_bounds: Some(WindowBounds::centered(None, size(px(1280.), px(820.)), cx)),
        window_min_size: Some(size(px(900.), px(560.))),
        ..TitleBar::window_options()
    };
    let n = n.clone();
    open_window(opcoes, cx, move |w, cx| {
        w.set_window_title("Lince");
        let fica = n.central.is_some() && !n.exemplo;
        let c = n.central.clone();
        w.on_window_should_close(cx, move |_, cx| {
            cx.set_global(Aberta(None));
            // Quem fecha no X acha que encerrou: conta uma vez que não.
            if fica && c.as_ref().is_some_and(|c| c.primeira_vez("fechar").unwrap_or(false)) {
                if let Err(e) = notificar("O Lince continua aberto", "Ele segue recebendo e avisando, perto do relógio. Para encerrar, clique com o botão direito no ícone e escolha Sair.", "") {
                    eprintln!("não mostrei o aviso: {e}");
                }
            }
            true
        });
        let tela = cx.new(|cx| Tela::nova(n, rota, w, cx));
        cx.set_global(Aberta(Some((w.window_handle(), tela.downgrade()))));
        tela
    }).detach_and_log_err(cx);
}

fn vigiar(c: Arc<Central>) {
    loop {
        thread::sleep(Duration::from_secs(60));
        match c.avisos(agora(), fuso()) {
            Ok(novos) => {
                for (titulo, corpo, destino) in textos(novos) {
                    if let Err(e) = notificar(&titulo, &corpo, &destino) { eprintln!("não mostrei o aviso: {e}"); }
                }
            }
            Err(e) => eprintln!("não procurei avisos: {e}"),
        }
    }
}

fn preparar_tecnico() -> Result<Nucleo, Box<dyn Error>> {
    // As duas variáveis servem para testar sem mexer nos dados de verdade nem abrir a porta para a rede.
    let pasta = match std::env::var_os("LINCE_DADOS") {
        Some(p) => PathBuf::from(p),
        None => PathBuf::from(std::env::var_os("LOCALAPPDATA").ok_or("o Windows não informou a pasta de dados")?).join("io.github.lince"),
    };
    std::fs::create_dir_all(&pasta)?;
    let central = Arc::new(Central::abrir(&pasta.join("lince.db"))?);
    let endereco = std::env::var("LINCE_ESCUTA").unwrap_or_else(|_| PORTA.into());
    let sem_porta = match TcpListener::bind(&endereco) {
        Ok(porta) => {
            let c = central.clone();
            thread::spawn(move || c.escutar(porta));
            None
        }
        Err(e) => {
            let porta = endereco.rsplit(':').next().unwrap_or_default();
            Some(if e.kind() == std::io::ErrorKind::AddrInUse {
                format!("Nenhum PC consegue enviar: outro programa usa a porta {porta}. Feche ele e abra o Lince de novo.")
            } else {
                format!("Nenhum PC consegue enviar: a porta {porta} não abriu ({e})")
            })
        }
    };
    // Sem registro o app funciona igual, só não notifica.
    if let Err(e) = registrar(&pasta) { eprintln!("não registrei as notificações: {e}"); }
    let c = central.clone();
    thread::spawn(move || vigiar(c));
    let c = central.clone();
    thread::spawn(move || loop {
        if let Err(e) = c.limpar(agora()) { eprintln!("não apaguei os dados antigos: {e}"); }
        thread::sleep(Duration::from_secs(6 * 3600));
    });
    Ok(Nucleo { central: Some(central), exemplo: false, sem_porta })
}

/// O ícone some quando o valor devolvido é solto.
fn bandeja(pede: UnboundedSender<Pedido>) -> Result<TrayIcon, Box<dyn Error>> {
    let (ver, sair) = (MenuItem::new("Abrir o Lince", true, None), MenuItem::new("Sair e parar de receber", true, None));
    let menu = Menu::with_items(&[&ver, &sair])?;
    let (p, id) = (pede.clone(), sair.id().clone());
    MenuEvent::set_event_handler(Some(Arc::new(move |e: MenuEvent| { let _ = p.unbounded_send(if e.id == id { Pedido::Sair } else { Pedido::Mostrar(Rota::Mesma) }); })));
    TrayIconEvent::set_event_handler(Some(move |e| {
        if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e { let _ = pede.unbounded_send(Pedido::Mostrar(Rota::Mesma)); }
    }));
    // 1 é o ícone que build.rs põe no executável.
    Ok(TrayIconBuilder::new().with_icon(Icon::from_resource(1, None)?).with_tooltip("Lince").with_menu(Box::new(menu)).with_menu_on_left_click(false).build()?)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let tem = |a: &str| args.iter().any(|x| x == a);
    let (exemplo, escondido) = (tem("--exemplo"), tem(ESCONDIDO));
    let (pede, mut pedidos) = unbounded();
    if !exemplo {
        let p = pede.clone();
        if !unico(&args, move |r| { let _ = p.unbounded_send(Pedido::Mostrar(r)); }) { return; }
    }
    let nucleo = if exemplo { Nucleo::exemplo().map_err(Into::into) } else if tecnico() { preparar_tecnico() } else { Ok(Nucleo { central: None, exemplo: false, sem_porta: None }) };
    let nucleo = match nucleo {
        Ok(n) => Arc::new(n),
        Err(e) => {
            avisar_falha(&e.to_string());
            std::process::exit(1);
        }
    };
    let fica = nucleo.central.is_some() && !exemplo;
    application().with_assets(Desenhos).run(move |cx| {
        gpui_kit::init(cx);
        cx.set_global(Aberta(None));
        cx.set_quit_mode(if fica { QuitMode::Explicit } else { QuitMode::LastWindowClosed });
        let icone = if fica { bandeja(pede.clone()).inspect_err(|e| eprintln!("sem ícone perto do relógio: {e}")).ok() } else { None };
        // Sem ícone não haveria como voltar: abre a janela mesmo que peçam escondido.
        if !(fica && escondido && icone.is_some()) { mostrar(&nucleo, rota(&args), cx); }
        cx.spawn(async move |cx| {
            let _icone = icone;
            while let Some(p) = pedidos.next().await {
                let _ = cx.update(|cx| match p { Pedido::Mostrar(r) => mostrar(&nucleo, r, cx), Pedido::Sair => cx.quit() });
            }
        }).detach();
    });
}

/// O programa não tem console: sem isto, uma falha ao abrir seria silêncio.
fn avisar_falha(e: &str) {
    use lince_agente::sistema::texto_w;
    use windows_sys::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR};
    unsafe { MessageBoxW(std::ptr::null_mut(), texto_w(&format!("O Lince não abriu: {e}")).as_ptr(), texto_w("Lince").as_ptr(), MB_ICONERROR) };
}
