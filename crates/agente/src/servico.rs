//! Instalação e execução como serviço do Windows.
use crate::{ciclo::Agente, envio};
use std::{error::Error, ffi::OsString, fs, path::PathBuf, process::Command, sync::mpsc, thread::sleep, time::Duration};
use windows_service::{
    define_windows_service,
    service::*,
    service_control_handler::{self, ServiceControlHandlerResult},
    service_dispatcher,
    service_manager::{ServiceManager, ServiceManagerAccess},
};

const NOME: &str = "LinceAgente";
type Res<T> = Result<T, Box<dyn Error>>;

/// Em Arquivos de Programas, onde só administrador escreve. Nunca a pasta "Lince", que é a do app:
/// `remover` apaga esta pasta inteira.
fn pasta() -> PathBuf {
    PathBuf::from(std::env::var_os("ProgramFiles").unwrap_or_else(|| r"C:\Program Files".into())).join("Lince Agente")
}

/// Sem `app`, mantém o destino de uma instalação anterior.
pub fn instalar(app: Option<(&str, &str)>) -> Res<()> {
    let app = app.map(|(endereco, chave)| envio::conferir(endereco, chave)).transpose()?;
    let gerente = ServiceManager::local_computer(None::<&str>, ServiceManagerAccess::CONNECT | ServiceManagerAccess::CREATE_SERVICE)
        .map_err(|e| format!("abra o terminal como administrador ({e})"))?;
    let (dir, exe) = (pasta(), pasta().join("lince-agente.exe"));
    let dados = dir.join("dados");
    fs::create_dir_all(&dados)?;
    let atual = std::env::current_exe()?;
    // Copia antes de mexer no serviço: com disco cheio ou arquivo barrado, o agente antigo continua medindo.
    let novo = dir.join("lince-agente.novo.exe");
    if atual != exe {
        fs::copy(&atual, &novo)?;
    }
    // Reinstalar por cima atualiza o executável e mantém as medições.
    parar_e_apagar(&gerente)?;
    if atual != exe {
        insistir(|| fs::rename(&novo, &exe))?;
    }
    // Só o sistema e administradores leem as medições. SIDs porque os nomes mudam com o idioma.
    let ok = Command::new("icacls").arg(&dados).args(["/inheritance:r", "/grant:r", "*S-1-5-18:(OI)(CI)F", "*S-1-5-32-544:(OI)(CI)F", "/Q"]).output()?;
    if !ok.status.success() {
        return Err(format!("não consegui proteger a pasta de dados: {}", String::from_utf8_lossy(&ok.stderr)).into());
    }
    // Depois de proteger a pasta: o destino guarda a chave privada deste PC.
    if let Some((endereco, chave)) = app {
        envio::Destino::gravar(&dados, endereco, chave)?;
    }
    let s = gerente.create_service(&ServiceInfo {
        name: NOME.into(),
        display_name: "Lince (agente)".into(),
        service_type: ServiceType::OWN_PROCESS,
        start_type: ServiceStartType::AutoStart,
        error_control: ServiceErrorControl::Normal,
        executable_path: exe,
        launch_arguments: vec!["servico".into()],
        dependencies: vec![],
        account_name: None, // conta do sistema: sem ela o Windows não informa desgaste e temperatura do disco
        account_password: None,
    }, ServiceAccess::CHANGE_CONFIG | ServiceAccess::START)?;
    s.set_description("Mede a saúde deste PC e registra travamentos. Não coleta arquivos, sites nem a tela.")?;
    s.set_delayed_auto_start(true)?;
    s.update_failure_actions(ServiceFailureActions {
        reset_period: ServiceFailureResetPeriod::After(Duration::from_secs(86400)),
        reboot_msg: None,
        command: None,
        actions: Some(vec![ServiceAction { action_type: ServiceActionType::Restart, delay: Duration::from_secs(60) }; 3]),
    })?;
    s.start::<&str>(&[])?;
    println!("Agente instalado e rodando.");
    match envio::Destino::ler(&dados)? {
        None => println!("Sem app configurado: as medições ficam só neste PC."),
        Some(d) => {
            println!("Código deste PC: {}", d.codigo());
            match envio::enviar(&dados, &d) {
                Ok(envio::Situacao::Aguardando) => println!("Falei com o app. Confira o código e aprove este PC lá."),
                Ok(envio::Situacao::AppAntigo) => println!("O app é mais antigo que este agente. Atualize o app."),
                Ok(envio::Situacao::EmDia) => println!("Este PC já está aprovado e enviando."),
                Err(e) => println!("Ainda não consegui falar com o app em {}: {e}. Vou continuar tentando.", d.endereco),
            }
        }
    }
    Ok(())
}

pub fn remover() -> Res<()> {
    let dir = pasta();
    if std::env::current_exe()?.starts_with(&dir) {
        return Err("rode o remover a partir do executável que você baixou, fora da pasta de instalação".into());
    }
    let gerente = ServiceManager::local_computer(None::<&str>, ServiceManagerAccess::CONNECT)?;
    parar_e_apagar(&gerente).map_err(|e| format!("abra o terminal como administrador ({e})"))?;
    if dir.exists() {
        insistir(|| fs::remove_dir_all(&dir))?;
    }
    println!("Agente, serviço e medições removidos.");
    Ok(())
}

/// O processo ainda segura o executável por um instante depois que o serviço diz que parou.
fn insistir<T>(mut f: impl FnMut() -> std::io::Result<T>) -> std::io::Result<T> {
    for _ in 0..50 {
        match f() {
            Err(e) if matches!(e.raw_os_error(), Some(5 | 32)) => sleep(Duration::from_millis(200)),
            r => return r,
        }
    }
    f()
}

fn parar_e_apagar(g: &ServiceManager) -> Res<()> {
    const NAO_EXISTE: i32 = 1060;
    let s = match g.open_service(NOME, ServiceAccess::QUERY_STATUS | ServiceAccess::STOP | ServiceAccess::DELETE) {
        Ok(s) => s,
        Err(windows_service::Error::Winapi(e)) if e.raw_os_error() == Some(NAO_EXISTE) => return Ok(()),
        Err(e) => return Err(e.into()),
    };
    if s.query_status()?.current_state != ServiceState::Stopped {
        s.stop()?;
        for i in 0.. {
            if s.query_status()?.current_state == ServiceState::Stopped {
                break;
            }
            if i == 100 {
                return Err("o serviço não parou em 20 segundos".into());
            }
            sleep(Duration::from_millis(200));
        }
    }
    s.delete()?;
    drop(s);
    // O Windows só some com o serviço depois que todos soltam: espera para poder criar de novo.
    for _ in 0..50 {
        if g.open_service(NOME, ServiceAccess::QUERY_STATUS).is_err() {
            break;
        }
        sleep(Duration::from_millis(100));
    }
    Ok(())
}

define_windows_service!(entrada, principal);

pub fn rodar() -> Res<()> {
    Ok(service_dispatcher::start(NOME, entrada)?)
}

fn principal(_: Vec<OsString>) {
    if let Err(e) = servir() {
        // Sem console num serviço: deixa o motivo num arquivo.
        let _ = fs::write(pasta().join("dados").join("erro.txt"), e.to_string());
    }
}

fn servir() -> Res<()> {
    let (avisa, parar) = mpsc::channel();
    let controle = service_control_handler::register(NOME, move |c| match c {
        ServiceControl::Stop | ServiceControl::Shutdown => {
            let _ = avisa.send(());
            ServiceControlHandlerResult::NoError
        }
        ServiceControl::Interrogate => ServiceControlHandlerResult::NoError,
        _ => ServiceControlHandlerResult::NotImplemented,
    })?;
    let estado = |atual, codigo| ServiceStatus {
        service_type: ServiceType::OWN_PROCESS,
        current_state: atual,
        controls_accepted: if atual == ServiceState::Running { ServiceControlAccept::STOP | ServiceControlAccept::SHUTDOWN } else { ServiceControlAccept::empty() },
        exit_code: ServiceExitCode::Win32(codigo),
        checkpoint: 0,
        wait_hint: Duration::from_secs(10),
        process_id: None,
    };
    controle.set_service_status(estado(ServiceState::Running, 0))?;
    let (dados, minuto) = (pasta().join("dados"), Duration::from_secs(60));
    let r = Agente::novo(&dados).map(|mut a| {
        envio::iniciar(dados, minuto);
        a.rodar(parar, minuto)
    });
    controle.set_service_status(estado(ServiceState::Stopped, r.is_err() as u32))?;
    Ok(r?)
}
