//! O que o app pede ao Windows: papel deste PC, instância única, notificação e início automático.
use lince_central::Aviso;
use std::{error::Error, fs::OpenOptions, io::Write, path::Path, ptr::{null, null_mut}, thread, time::Duration};
use windows::{core::h, UI::Notifications::{ToastNotification, ToastNotificationManager, ToastTemplateType}};
use windows_registry::{Key, CURRENT_USER, LOCAL_MACHINE};
use windows_sys::Win32::{Foundation::*, Storage::FileSystem::*, System::Pipes::*, UI::WindowsAndMessaging::{AllowSetForegroundWindow, ASFW_ANY}};

/// É o nome pelo qual o Windows conhece as notificações do app.
const IDENTIDADE: &str = "io.github.lince";
const ENDERECO: &str = "lince:";
pub const ESCONDIDO: &str = "--escondido";
/// Quem abre assim espera o Lince anterior sair.
pub const TROCA: &str = "--trocar";
const INICIO: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";

/// Quem escolhe é o instalador, que precisa de administrador: ninguém vira técnico pelo app.
/// `LINCE_TECNICO` serve para testar sem instalar.
pub fn tecnico() -> bool {
    std::env::var_os("LINCE_TECNICO").is_some() || LOCAL_MACHINE.open(r"Software\Lince").and_then(|k| k.get_u32("Tecnico")).is_ok_and(|v| v == 1)
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Rota {
    /// Deixa a pessoa na tela em que estava.
    Mesma,
    /// O próprio PC, de onde vêm os avisos de limite.
    EstePc,
    Pcs,
    Pc(i64),
    Ajustes,
}

/// A tela pedida em `lince:pc/3`. Qualquer programa pode chamar esse endereço: só passa o que está aqui.
pub fn rota<S: AsRef<str>>(args: &[S]) -> Rota {
    let Some(d) = args.iter().find_map(|a| a.as_ref().strip_prefix(ENDERECO)) else { return Rota::Mesma };
    match d.strip_prefix("pc/").and_then(|n| n.parse::<u32>().ok()) {
        Some(n) => Rota::Pc(n.into()),
        None if d == "ajustes" => Rota::Ajustes,
        None if d == "este" => Rota::EstePc,
        None => Rota::Pcs,
    }
}

/// `false` se o Lince deste usuário já está aberto: ele recebe os argumentos e mostra a janela.
/// Sem `chamar`, só tenta, sem incomodar o outro.
pub fn unico(args: &[String], chamar: bool, avisa: impl Fn(Rota) + Send + 'static) -> bool {
    let nome = format!(r"\\.\pipe\lince-{}", std::env::var("USERNAME").unwrap_or_default());
    let nome_w = lince_agente::sistema::texto_w(&nome);
    // FIRST_PIPE_INSTANCE: só um consegue criar.
    let canal = unsafe {
        CreateNamedPipeW(nome_w.as_ptr(), PIPE_ACCESS_INBOUND | FILE_FLAG_FIRST_PIPE_INSTANCE, PIPE_TYPE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS, 1, 0, 512, 0, null())
    };
    if canal == INVALID_HANDLE_VALUE {
        if !chamar { return false; }
        // Sem isto o Windows não deixa o outro processo trazer a janela para a frente.
        unsafe { AllowSetForegroundWindow(ASFW_ANY) };
        let pedido = args.iter().find(|a| a.starts_with(ENDERECO)).map_or("abrir", String::as_str);
        for _ in 0..20 {
            // Falha enquanto o outro ainda atende um pedido anterior.
            if OpenOptions::new().write(true).open(&nome).and_then(|mut f| f.write_all(pedido.as_bytes())).is_ok() {
                break;
            }
            thread::sleep(Duration::from_millis(100));
        }
        return false;
    }
    let canal = canal as usize;
    thread::spawn(move || loop {
        let canal = canal as HANDLE;
        let mut b = [0u8; 256];
        let mut n = 0;
        unsafe {
            if ConnectNamedPipe(canal, null_mut()) == 0 && GetLastError() != ERROR_PIPE_CONNECTED {
                thread::sleep(Duration::from_secs(1));
                continue;
            }
            let leu = ReadFile(canal, b.as_mut_ptr(), b.len() as u32, &mut n, null_mut()) != 0;
            DisconnectNamedPipe(canal);
            if !leu {
                continue;
            }
        }
        avisa(rota(&[String::from_utf8_lossy(&b[..n as usize])]));
    });
    true
}

/// O Windows só mostra notificação de quem está registrado, e só entrega o clique a quem é dono do endereço.
pub fn registrar(pasta: &Path) -> Result<(), Box<dyn Error>> {
    let icone = pasta.join("icone.png");
    std::fs::write(&icone, include_bytes!("../icons/lince.png"))?;
    let k = CURRENT_USER.create(format!(r"Software\Classes\AppUserModelId\{IDENTIDADE}"))?;
    k.set_string("DisplayName", "Lince")?;
    k.set_string("IconUri", icone.to_string_lossy())?;
    let k = CURRENT_USER.create(r"Software\Classes\lince")?;
    k.set_string("", "URL:Lince")?;
    k.set_string("URL Protocol", "")?;
    k.create(r"shell\open\command")?.set_string("", format!("\"{}\" \"%1\"", std::env::current_exe()?.display()))?;
    Ok(())
}

/// O clique abre um endereço `lince:`: funciona com o app aberto, escondido ou fechado.
pub fn notificar(titulo: &str, corpo: &str, destino: &str) -> windows::core::Result<()> {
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

/// Até 3 avisos, um por um. Mais que isso, um só com o resumo.
pub fn textos(mut novos: Vec<Aviso>) -> Vec<(String, String, String)> {
    if novos.len() <= 3 {
        return novos.into_iter().map(|a| (format!("{}: {}", a.nome, a.titulo), a.texto, format!("pc/{}", a.pc))).collect();
    }
    let total = novos.len();
    novos.dedup_by_key(|a| a.pc); // chegam agrupados por PC
    let nomes: Vec<_> = novos.iter().take(4).map(|a| a.nome.as_str()).collect();
    let resto = match novos.len() - nomes.len() { 0 => String::new(), n => format!(" e mais {n}") };
    vec![(format!("{total} problemas novos"), format!("{}{resto}", nomes.join(", ")), String::new())]
}

/// Os ajustes desta conta. Sem valor guardado, vale o padrão.
const AJUSTES: &str = r"Software\Lince";
pub fn ajuste(nome: &str, padrao: u32) -> u32 {
    CURRENT_USER.open(AJUSTES).and_then(|k| k.get_u32(nome)).unwrap_or(padrao)
}
pub fn mudar_ajuste(nome: &str, valor: u32) -> Result<(), String> {
    CURRENT_USER.create(AJUSTES).and_then(|k| k.set_u32(nome, valor)).map_err(|e| e.to_string())
}

/// Um jogo, um filme ou uma apresentação ocupa a tela inteira.
fn tela_cheia() -> bool {
    use windows_sys::Win32::UI::Shell::{SHQueryUserNotificationState, QUNS_BUSY, QUNS_PRESENTATION_MODE, QUNS_RUNNING_D3D_FULL_SCREEN};
    let mut s = 0;
    unsafe { SHQueryUserNotificationState(&mut s) == 0 && matches!(s, QUNS_BUSY | QUNS_RUNNING_D3D_FULL_SCREEN | QUNS_PRESENTATION_MODE) }
}

/// Onde a janelinha da barra fica: à esquerda do relógio e no meio da altura. `None` se a barra está escondida ou em pé.
fn lugar_na_barra(barra: Rect, relogio: Option<Rect>, tela: Rect, eu: (i32, i32)) -> Option<(i32, i32)> {
    let altura = barra.3 - barra.1;
    let a_vista = barra.3.min(tela.3) - barra.1.max(tela.1);
    if altura <= 0 || a_vista * 2 < altura || barra.2 - barra.0 < altura { return None; }
    Some((relogio.map_or(barra.2 - 260, |r| r.0) - eu.0 - 8, barra.1 + (altura - eu.1) / 2))
}
/// Esquerda, cima, direita e baixo.
type Rect = (i32, i32, i32, i32);

/// Põe a janelinha no lugar dela e a mantém por cima. Chame fora da linha da janela: mover por dentro reentraria nela.
pub fn cuidar_da_janelinha(janela: isize, barra: bool, nova: bool) {
    use windows_sys::Win32::{Foundation::RECT, Graphics::Gdi::*, UI::WindowsAndMessaging::*};
    use lince_agente::sistema::texto_w;
    unsafe {
        let h = janela as windows_sys::Win32::Foundation::HWND;
        let rect = |h| { let mut r: RECT = std::mem::zeroed(); (GetWindowRect(h, &mut r) != 0).then_some((r.left, r.top, r.right, r.bottom)) };
        let Some(eu) = rect(h) else { return };
        if tela_cheia() { ShowWindowAsync(h, SW_HIDE); return; }
        let mover = |l: Option<(i32, i32)>| {
            let (x, y) = l.unwrap_or_default();
            SetWindowPos(h, HWND_TOPMOST, x, y, 0, 0, SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW | SWP_ASYNCWINDOWPOS | if l.is_none() { SWP_NOMOVE } else { 0 });
        };
        let tamanho = (eu.2 - eu.0, eu.3 - eu.1);
        if barra {
            let b = FindWindowW(texto_w("Shell_TrayWnd").as_ptr(), null());
            let relogio = if b.is_null() { null_mut() } else { FindWindowExW(b, null_mut(), texto_w("TrayNotifyWnd").as_ptr(), null()) };
            let mut m: MONITORINFO = std::mem::zeroed();
            m.cbSize = size_of::<MONITORINFO>() as u32;
            GetMonitorInfoW(MonitorFromWindow(b, MONITOR_DEFAULTTOPRIMARY), &mut m);
            let t = m.rcMonitor;
            match rect(b).and_then(|r| lugar_na_barra(r, rect(relogio).filter(|r| r.2 > r.0), (t.left, t.top, t.right, t.bottom), tamanho)) { Some(l) => mover(Some(l)), None => { ShowWindowAsync(h, SW_HIDE); } }
            return;
        }
        // O registro só guarda números sem sinal, e um monitor à esquerda tem posição negativa.
        let salvo = (ajuste("MesaX", u32::MAX) as i32, ajuste("MesaY", u32::MAX) as i32);
        if !nova {
            if (eu.0, eu.1) != salvo { let _ = mudar_ajuste("MesaX", eu.0 as u32).and_then(|_| mudar_ajuste("MesaY", eu.1 as u32)); }
            return mover(None);
        }
        let r = RECT { left: salvo.0, top: salvo.1, right: salvo.0 + tamanho.0, bottom: salvo.1 + tamanho.1 };
        // O monitor em que ela estava pode ter sido desligado.
        if salvo != (-1, -1) && !MonitorFromRect(&r, MONITOR_DEFAULTTONULL).is_null() { return mover(Some(salvo)); }
        let mut livre: RECT = std::mem::zeroed();
        SystemParametersInfoW(SPI_GETWORKAREA, 0, &mut livre as *mut RECT as _, 0);
        mover(Some((livre.right - tamanho.0 - 16, livre.bottom - tamanho.1 - 16)));
    }
}

pub fn administrador() -> bool {
    unsafe { windows_sys::Win32::UI::Shell::IsUserAnAdmin() != 0 }
}

/// Abre outro Lince como administrador. `true` se a pessoa deixou: aí este precisa sair, porque só pode haver um.
pub fn abrir_como_administrador() -> bool {
    use lince_agente::sistema::texto_w;
    let Ok(exe) = std::env::current_exe() else { return false };
    let r = unsafe { windows_sys::Win32::UI::Shell::ShellExecuteW(null_mut(), texto_w("runas").as_ptr(), texto_w(&exe.to_string_lossy()).as_ptr(), texto_w(TROCA).as_ptr(), null(), windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL) };
    r as usize > 32
}

pub fn abre_com_windows() -> bool {
    CURRENT_USER.open(INICIO).and_then(|k| k.get_string("Lince")).is_ok() && CURRENT_USER.open(LIBERADOS).map_or(true, |k| liberado(&k, "Lince"))
}

/// Onde o Windows guarda quem a pessoa desativou, sem apagar o cadastro.
pub const LIBERADOS: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
/// O primeiro byte ímpar quer dizer desativado. Sem valor, está ativado.
pub fn liberado(chave: &Key, nome: &str) -> bool {
    chave.get_value(nome).map_or(true, |v| v.first().is_none_or(|b| b % 2 == 0))
}

/// O comando que abre o Lince junto com o Windows, sem janela.
pub fn comando_de_abertura() -> String {
    std::env::current_exe().map_or(String::new(), |e| format!("\"{}\" {ESCONDIDO}", e.display()))
}

pub fn mudar_abertura(ligar: bool) -> Result<(), String> {
    let mudar = || -> Result<(), Box<dyn Error>> {
        let k = CURRENT_USER.create(INICIO)?;
        if ligar {
            // A pessoa pode ter desativado pelo Gerenciador de Tarefas.
            if let Ok(k) = CURRENT_USER.options().read().write().open(LIBERADOS) { if !liberado(&k, "Lince") { k.remove_value("Lince")?; } }
            k.set_string("Lince", comando_de_abertura())?;
        } else {
            k.remove_value("Lince")?;
        }
        Ok(())
    };
    mudar().map_err(|e| e.to_string())
}

/// Bytes que passaram pelas placas de rede de verdade, somando entrada e saída, e o nome da que está em uso.
pub fn rede() -> (u64, Option<String>) {
    use windows_sys::Win32::NetworkManagement::{IpHelper::*, Ndis::IfOperStatusUp};
    unsafe {
        let mut t = null_mut();
        if GetIfTable2(&mut t) != 0 {
            return (0, None);
        }
        let linhas = std::slice::from_raw_parts((*t).Table.as_ptr(), (*t).NumEntries as usize);
        // O primeiro bit marca placa física: VPN e rede virtual contariam o mesmo tráfego duas vezes.
        let fisicas = || linhas.iter().filter(|l| l.InterfaceAndOperStatusFlags._bitfield & 1 == 1);
        let bytes = |l: &MIB_IF_ROW2| l.InOctets + l.OutOctets;
        let nome = fisicas().filter(|l| l.OperStatus == IfOperStatusUp).max_by_key(|l| bytes(l)).map(|l| {
            String::from_utf16_lossy(&l.Description[..l.Description.iter().position(|x| *x == 0).unwrap_or(257)]).replace("(R)", "").replace("(TM)", "")
        });
        let soma = fisicas().map(bytes).sum();
        FreeMibTable(t as _);
        (soma, nome)
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn janelinha_da_barra_fica_ao_lado_do_relogio() {
        let (tela, relogio) = ((0, 0, 1920, 1080), Some((1700, 1032, 1920, 1080)));
        assert_eq!(lugar_na_barra((0, 1032, 1920, 1080), relogio, tela, (196, 32)), Some((1496, 1040)));
        // Escondida sozinha, em pé, ou sem barra.
        assert_eq!([(0, 1078, 1920, 1126), (0, 0, 60, 1080), (0, 0, 0, 0)].map(|b| lugar_na_barra(b, relogio, tela, (196, 32))), [None; 3]);
    }

    #[test]
    fn endereco_de_fora_so_abre_tela_conhecida() {
        let r = |a: &str| rota(&["lince.exe", a]);
        assert_eq!([r("lince:pc/12"), r("lince:ajustes"), r("lince:este"), r("lince:"), r("--escondido")], [Rota::Pc(12), Rota::Ajustes, Rota::EstePc, Rota::Pcs, Rota::Mesma]);
        for ruim in ["lince:pc/1';alert(1)//", "lince:pc/-1", "lince://pc/1", "lince:pc/99999999999"] {
            assert_eq!(r(ruim), Rota::Pcs, "{ruim}");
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
