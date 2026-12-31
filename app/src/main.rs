//! Lince: mostra a saúde deste PC e, no PC do técnico, a de todos os outros.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod atualizacao;
mod dados;
mod historico;
mod inicio;
mod leitura;
mod processos;
mod telas;
mod windows_api;

use dados::{fuso, vale, Nucleo, Pedido, BARRA, CARTAO, CONTINUAR, ICONE, MESA};
use futures::{channel::mpsc::{unbounded, UnboundedSender}, StreamExt};
use gpui_kit::{component::TitleBar, *};
use lince_central::{agora, Central};
use std::{borrow::Cow, cell::Cell, error::Error, net::TcpListener, path::PathBuf, rc::Rc, sync::Arc, thread, time::Duration};
use raw_window_handle::RawWindowHandle;
use telas::{monitor::{self, Janelinha}, Tela};
use tray_icon::{menu::{Menu, MenuEvent, MenuItem}, Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};
use windows_api::{ajuste, cuidar_da_janelinha, mudar_ajuste, notificar, registrar, rota, tecnico, textos, unico, Rota, ESCONDIDO, TROCA};

const PORTA: &str = "0.0.0.0:4780";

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
        match icones!("activity", "app-window", "battery", "book-open", "circle-dot", "cpu", "download", "external-link", "file-text", "folder", "github", "hard-drive", "memory-stick", "messages-square", "monitor", "network", "panel-bottom", "power", "shield", "tag", "triangle-alert", "wrench", "x", "zap") {
            Some(b) => Ok(Some(b.into())),
            None => assets::Assets.load(nome),
        }
    }
    fn list(&self, p: &str) -> Result<Vec<SharedString>> {
        assets::Assets.list(p)
    }
}

/// A janela aberta, se houver. Ela é destruída ao fechar: perto do relógio, o app quase não pesa.
struct Aberta(Option<(AnyWindowHandle, WeakEntity<Tela>)>);
impl Global for Aberta {}

/// O app continua quando a janela fecha.
struct Fica(bool);
impl Global for Fica {}

/// Uma das janelinhas com as medidas de agora.
struct Monitor { aberto: Rc<Cell<Option<(WindowHandle<Janelinha>, isize)>>>, desistiu: Rc<Cell<bool>>, barra: bool }
impl Monitor {
    fn abrir(n: &Arc<Nucleo>, barra: bool, cx: &mut App) -> Self {
        let opcoes = WindowOptions {
            window_bounds: Some(WindowBounds::centered(None, if barra { monitor::BARRA } else { monitor::MESA }, cx)),
            titlebar: None, focus: false, kind: WindowKind::PopUp, is_movable: !barra, is_resizable: false, is_minimizable: false, window_background: WindowBackgroundAppearance::Transparent,
            ..Default::default()
        };
        let n = n.clone();
        let abrindo = cx.open_window(opcoes, move |_, cx| cx.new(|_| Janelinha { nucleo: n, barra }));
        let m = Self { aberto: Default::default(), desistiu: Default::default(), barra };
        let (aberto, desistiu) = (m.aberto.clone(), m.desistiu.clone());
        cx.spawn(async move |cx| {
            let janela = match abrindo.await { Ok(j) => j, Err(e) => return eprintln!("não abri o monitor: {e}") };
            let h = janela.update(cx, |_, w, _| match raw_window_handle::HasWindowHandle::window_handle(w).map(|h| h.as_raw()) { Ok(RawWindowHandle::Win32(h)) => h.hwnd.get(), _ => 0 }).unwrap_or(0);
            // Primeiro vai para o lugar; antes disso, a posição do meio da tela seria guardada como escolha da pessoa.
            cx.background_executor().spawn(async move { cuidar_da_janelinha(h, barra, true) }).await;
            // A pessoa pode ter desligado antes de a janela abrir.
            if desistiu.get() { let _ = janela.update(cx, |_, w, _| w.remove_window()); } else { aberto.set(Some((janela, h))); }
        }).detach();
        m
    }
    fn atualizar(&self, cx: &mut App) {
        let (Some((janela, h)), barra) = (self.aberto.get(), self.barra) else { return };
        let _ = janela.update(cx, |_, _, cx| cx.notify());
        cx.background_executor().spawn(async move { cuidar_da_janelinha(h, barra, false) }).detach();
    }
    /// Abre ou fecha conforme o ajuste.
    fn acertar(atual: &mut Option<Self>, quer: bool, barra: bool, n: &Arc<Nucleo>, cx: &mut App) {
        if quer && atual.is_none() { *atual = Some(Self::abrir(n, barra, cx)); }
        if quer { return; }
        if let Some(m) = atual.take() {
            m.desistiu.set(true);
            if let Some((janela, _)) = m.aberto.take() { let _ = janela.update(cx, |_, w, _| w.remove_window()); }
        }
    }
}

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
        let (exemplo, tecnico) = (n.exemplo, n.central.is_some());
        w.on_window_should_close(cx, move |_, cx| {
            cx.set_global(Aberta(None));
            // Quem fecha no X acha que encerrou: conta uma vez que não.
            if !cx.global::<Fica>().0 { cx.defer(|cx| cx.quit()); return true; }
            if !exemplo && ajuste("AvisouFechar", 0) == 0 {
                let _ = mudar_ajuste("AvisouFechar", 1);
                let faz = if tecnico { "recebendo e avisando" } else { "guardando o uso deste PC e avisando" };
                if let Err(e) = notificar("O Lince continua aberto", &format!("Ele segue {faz}. {}", if vale(ICONE) { "Para encerrar, clique com o botão direito no ícone perto do relógio e escolha Sair." } else { "Para encerrar, abra o Lince e use Sair do Lince, em Sobre." }), "") {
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

/// Com `tecnico`, também recebe dos outros PCs.
fn preparar(tecnico: bool, pede: UnboundedSender<Pedido>) -> Result<Nucleo, Box<dyn Error>> {
    // As duas variáveis servem para testar sem mexer nos dados de verdade nem abrir a porta para a rede.
    let pasta = match std::env::var_os("LINCE_DADOS") {
        Some(p) => PathBuf::from(p),
        None => PathBuf::from(std::env::var_os("LOCALAPPDATA").ok_or("o Windows não informou a pasta de dados")?).join("io.github.lince"),
    };
    std::fs::create_dir_all(&pasta)?;
    // Sem registro o app funciona igual, só não notifica.
    if let Err(e) = registrar(&pasta) { eprintln!("não registrei as notificações: {e}"); }
    let historico = Arc::<historico::Historico>::default();
    historico.clone().guardar(&pasta);
    let vivo = Arc::<dados::Vivo>::default();
    vivo.clone().medir(pede.clone());
    if !tecnico { return Ok(Nucleo { central: None, exemplo: false, sem_porta: None, historico, vivo, pede: Some(pede) }); }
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
    let c = central.clone();
    thread::spawn(move || vigiar(c));
    let c = central.clone();
    thread::spawn(move || loop {
        if let Err(e) = c.limpar(agora()) { eprintln!("não apaguei os dados antigos: {e}"); }
        thread::sleep(Duration::from_secs(6 * 3600));
    });
    Ok(Nucleo { central: Some(central), exemplo: false, sem_porta, historico, vivo, pede: Some(pede) })
}

/// O ícone some quando o valor devolvido é solto.
fn bandeja(pede: UnboundedSender<Pedido>, tecnico: bool) -> Result<TrayIcon, Box<dyn Error>> {
    let (ver, sair) = (MenuItem::new("Abrir o Lince", true, None), MenuItem::new(if tecnico { "Sair e parar de receber" } else { "Sair" }, true, None));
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
        // Quem veio de "Abrir como administrador" espera o Lince anterior sair.
        let tentativas = if tem(TROCA) { 50 } else { 1 };
        let p = pede.clone();
        let sozinho = (0..tentativas).any(|i| {
            if i > 0 { thread::sleep(Duration::from_millis(100)); }
            let p = p.clone();
            unico(&args, i + 1 == tentativas, move |r| { let _ = p.unbounded_send(Pedido::Mostrar(r)); })
        });
        if !sozinho { return; }
    }
    let nucleo = if exemplo { Nucleo::exemplo().map(|n| Nucleo { pede: Some(pede.clone()), ..n }).map_err(Into::into) } else { preparar(tecnico(), pede.clone()) };
    let nucleo = match nucleo {
        Ok(n) => Arc::new(n),
        Err(e) => {
            avisar_falha(&e.to_string());
            std::process::exit(1);
        }
    };
    if !exemplo { atualizacao::vigiar(); }
    application().with_assets(Desenhos).run(move |cx| {
        gpui_kit::init(cx);
        cx.set_global(Aberta(None));
        let tecnico = nucleo.central.is_some();
        let mut icone: Option<TrayIcon> = None;
        let mut monitores: [Option<Monitor>; 2] = [None, None];
        let nucleo_ = nucleo.clone();
        let mut acertar = move |cx: &mut App, medido: bool| {
            if exemplo { return true; }
            if medido {
                for m in monitores.iter().flatten() { m.atualizar(cx); }
            } else {
                if !vale(ICONE) { icone = None } else if icone.is_none() { icone = bandeja(pede.clone(), tecnico).inspect_err(|e| eprintln!("sem ícone perto do relógio: {e}")).ok() }
                let [mesa, barra] = &mut monitores;
                Monitor::acertar(mesa, vale(MESA), false, &nucleo_, cx);
                Monitor::acertar(barra, vale(BARRA), true, &nucleo_, cx);
                // Se o ícone falhou, ficar aberto sem janela deixaria o app perdido.
                let fica = vale(CONTINUAR) && (icone.is_some() || !vale(ICONE));
                cx.set_global(Fica(fica));
                cx.set_quit_mode(if fica { QuitMode::Explicit } else { QuitMode::LastWindowClosed });
            }
            if let Some(i) = &icone { let _ = i.set_tooltip(Some(if medido && vale(CARTAO) { nucleo_.vivo.ler().frase() } else { "Lince".into() })); }
            // Sem como voltar ao app, a janela precisa abrir.
            icone.is_some() || !vale(ICONE)
        };
        cx.set_global(Fica(false));
        let ha_volta = acertar(cx, false);
        if exemplo || !escondido || !ha_volta || !vale(CONTINUAR) { mostrar(&nucleo, rota(&args), cx); }
        cx.spawn(async move |cx| {
            while let Some(p) = pedidos.next().await {
                let _ = cx.update(|cx| match p {
                    Pedido::Mostrar(r) => mostrar(&nucleo, r, cx),
                    Pedido::Ajustar => { acertar(cx, false); }
                    Pedido::Medido => { acertar(cx, true); }
                    Pedido::Sair => cx.quit(),
                });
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
