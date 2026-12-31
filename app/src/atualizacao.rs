//! Versão nova do Lince: procura no GitHub, avisa, baixa, confere e instala. Só busca: nenhum dado deste PC vai junto.
use crate::{dados::{vale, ATUALIZACAO}, windows_api::{ajuste, mudar_ajuste, notificar}};
use lince_agente::sistema::texto_w;
use std::{fs, io::Read, os::windows::fs::OpenOptionsExt, path::Path, ptr::{null, null_mut}, sync::Mutex, thread, time::Duration};
use windows_sys::Win32::{Foundation::{ERROR_CANCELLED, ERROR_SYSTEM_INTEGRITY_POLICY_VIOLATION}, Security::Cryptography::{BCryptHash, BCRYPT_SHA256_ALG_HANDLE}, Storage::FileSystem::FILE_SHARE_READ, System::Com::Urlmon::URLDownloadToFileW, UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL}};

const ULTIMA: &str = "https://api.github.com/repos/henryzsh/lince/releases/latest";
const ARQUIVOS: &str = "https://github.com/henryzsh/lince/releases/download";

#[derive(Clone, Debug, PartialEq)]
pub struct Nova { pub versao: String, sha256: String }

static NOVA: Mutex<Option<Nova>> = Mutex::new(None);
/// A versão nova achada desde que o Lince abriu.
pub fn nova() -> Option<Nova> {
    NOVA.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

/// Só três números: o texto entra em um endereço e no nome de um arquivo.
fn numeros(v: &str) -> Option<[u32; 3]> {
    let p: Vec<u32> = v.split('.').map(|x| x.parse().ok().filter(|n: &u32| n.to_string() == x)).collect::<Option<_>>()?;
    p.try_into().ok()
}
fn instalador(versao: &str) -> String {
    format!("Lince_{versao}_x64-setup.exe")
}

/// `None` se não há versão maior que `atual`, ou se o instalador dela ainda não foi publicado por inteiro.
fn ler(resposta: &[u8], atual: &str) -> Result<Option<Nova>, String> {
    let j: serde_json::Value = serde_json::from_slice(resposta).map_err(|_| "resposta inesperada do GitHub")?;
    let versao = j["tag_name"].as_str().and_then(|t| t.strip_prefix('v')).ok_or("resposta inesperada do GitHub")?;
    if numeros(versao).ok_or("resposta inesperada do GitHub")? <= numeros(atual).unwrap_or_default() { return Ok(None); }
    let arquivo = instalador(versao);
    let sha256 = j["assets"].as_array().into_iter().flatten().find(|a| a["name"] == arquivo.as_str()).and_then(|a| a["digest"].as_str()?.strip_prefix("sha256:")).filter(|h| h.len() == 64);
    Ok(sha256.map(|h| Nova { versao: versao.into(), sha256: h.to_lowercase() }))
}

fn baixar(endereco: &str, arquivo: &Path) -> Result<(), String> {
    let r = unsafe { URLDownloadToFileW(null_mut(), texto_w(endereco).as_ptr(), texto_w(&arquivo.to_string_lossy()).as_ptr(), 0, null_mut()) };
    if r == 0 { Ok(()) } else { Err(format!("sem resposta do GitHub (0x{r:08X})")) }
}

fn sha256(b: &[u8]) -> Result<String, String> {
    let mut h = [0u8; 32];
    let tamanho = u32::try_from(b.len()).map_err(|_| "arquivo grande demais")?;
    let r = unsafe { BCryptHash(BCRYPT_SHA256_ALG_HANDLE, null(), 0, b.as_ptr(), tamanho, h.as_mut_ptr(), 32) };
    if r == 0 { Ok(lince_central::hex(&h)) } else { Err("o Windows não calculou a conferência".into()) }
}

/// Demora: chame fora da linha da janela.
pub fn procurar() -> Result<Option<Nova>, String> {
    let arquivo = std::env::temp_dir().join(format!("lince-versao-{}.json", std::process::id()));
    let r = baixar(ULTIMA, &arquivo).and_then(|_| fs::read(&arquivo).map_err(|e| e.to_string()));
    let _ = fs::remove_file(&arquivo);
    let n = ler(&r?, env!("CARGO_PKG_VERSION"))?;
    *NOVA.lock().unwrap_or_else(|e| e.into_inner()) = n.clone();
    Ok(n)
}

/// Com `Ok`, o instalador já está rodando e espera este Lince sair para trocar o programa. Demora: chame fora da linha da janela.
pub fn instalar(n: &Nova) -> Result<(), String> {
    let nome = instalador(&n.versao);
    let arquivo = std::env::temp_dir().join(&nome);
    baixar(&format!("{ARQUIVOS}/v{}/{nome}", n.versao), &arquivo)?;
    // Enquanto `aberto` existir, ninguém troca o arquivo entre a conferência e a permissão de administrador.
    let mut aberto = fs::OpenOptions::new().read(true).share_mode(FILE_SHARE_READ).open(&arquivo).map_err(|e| e.to_string())?;
    let mut b = vec![];
    aberto.read_to_end(&mut b).map_err(|e| e.to_string())?;
    if sha256(&b)? != n.sha256 {
        drop(aberto);
        let _ = fs::remove_file(&arquivo);
        return Err("o arquivo baixado não é o que foi publicado".into());
    }
    let r = unsafe { ShellExecuteW(null_mut(), texto_w("runas").as_ptr(), texto_w(&arquivo.to_string_lossy()).as_ptr(), texto_w("/S /ABRIR").as_ptr(), null(), SW_SHOWNORMAL) };
    if r as usize > 32 { Ok(()) } else { Err(por_que_nao_abriu(std::io::Error::last_os_error())) }
}

fn por_que_nao_abriu(e: std::io::Error) -> String {
    match e.raw_os_error().map(|c| c as u32) {
        Some(ERROR_CANCELLED) => "o Windows não teve a sua permissão".into(),
        // O Controle Inteligente de Aplicativos barra o que não tem assinatura digital nem fama.
        Some(ERROR_SYSTEM_INTEGRITY_POLICY_VIOLATION) => "a segurança do Windows bloqueou o instalador, que ainda não tem assinatura digital".into(),
        _ => format!("o instalador não abriu ({e})"),
    }
}

/// Procura logo depois de abrir e uma vez por dia. Cada versão avisa uma vez só.
pub fn vigiar() {
    thread::spawn(|| {
        thread::sleep(Duration::from_secs(60));
        loop {
            let certo = vale(ATUALIZACAO) && match procurar() {
                Ok(Some(n)) => { avisar(&n); true }
                Ok(None) => true,
                Err(e) => { eprintln!("não procurei versão nova: {e}"); false }
            };
            // Sem internet ou desligado: olha de novo em 1 hora.
            thread::sleep(Duration::from_secs(if certo { 24 * 3600 } else { 3600 }));
        }
    });
}

fn avisar(n: &Nova) {
    let Some([a, b, c]) = numeros(&n.versao) else { return };
    let codigo = a.saturating_mul(1_000_000).saturating_add(b.saturating_mul(1000)).saturating_add(c);
    if ajuste("AvisouVersao", 0) == codigo { return; }
    match notificar(&format!("Lince {} disponível", n.versao), "Clique para abrir o Lince e atualizar.", "este") {
        Ok(()) => { let _ = mudar_ajuste("AvisouVersao", codigo); }
        Err(e) => eprintln!("não mostrei o aviso: {e}"),
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    fn resposta(tag: &str, nome: &str, digest: &str) -> Vec<u8> {
        format!(r#"{{"tag_name":"{tag}","assets":[{{"name":"outro.txt","digest":"sha256:x"}},{{"name":"{nome}","digest":"{digest}"}}]}}"#).into_bytes()
    }

    #[test]
    fn so_oferece_versao_maior_e_completa() {
        let h = "AB".repeat(32);
        let (certo, nome) = (format!("sha256:{h}"), "Lince_0.10.0_x64-setup.exe");
        assert_eq!(ler(&resposta("v0.10.0", nome, &certo), "0.9.9"), Ok(Some(Nova { versao: "0.10.0".into(), sha256: h.to_lowercase() })));
        for atual in ["0.10.0", "0.10.1", "1.0.0"] { assert_eq!(ler(&resposta("v0.10.0", nome, &certo), atual), Ok(None), "{atual}"); }
        // Ainda sem o instalador, ou sem como conferir.
        assert_eq!(ler(&resposta("v0.10.0", "x.exe", &certo), "0.1.0"), Ok(None));
        assert_eq!(ler(&resposta("v0.10.0", nome, "sha256:abc"), "0.1.0"), Ok(None));
    }

    #[test]
    fn versao_estranha_nao_vira_endereco() {
        for tag in ["0.2.0", "v0.2", "v0.2.0.1", "v0.2.0-beta", "v0.2.0/../x", "v+1.0.0", "v01.0.0", ""] { assert!(ler(&resposta(tag, "x", "y"), "0.1.0").is_err(), "{tag}"); }
        assert!(ler(b"<html>", "0.1.0").is_err() && ler(br#"{"message":"rate limit"}"#, "0.1.0").is_err());
    }

    #[test]
    fn conferencia_e_a_sha256() {
        assert_eq!(sha256(b"abc").unwrap(), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
    }

    #[test]
    fn bloqueio_do_windows_nao_parece_um_nao_da_pessoa() {
        let e = |c: u32| por_que_nao_abriu(std::io::Error::from_raw_os_error(c as i32));
        assert!(e(1223).contains("sua permissão") && e(4551).contains("bloqueou") && e(2).contains("não abriu"));
    }

    /// Usa a internet: `cargo test -p lince -- --ignored`.
    #[test]
    #[ignore]
    fn baixa_e_confere_a_ultima_publicada() {
        let p = std::env::temp_dir().join(format!("lince-teste-{}", std::process::id()));
        baixar(ULTIMA, &p).unwrap();
        let n = ler(&fs::read(&p).unwrap(), "0.0.1").unwrap().unwrap();
        baixar(&format!("{ARQUIVOS}/v{}/{}", n.versao, instalador(&n.versao)), &p).unwrap();
        assert_eq!(sha256(&fs::read(&p).unwrap()).unwrap(), n.sha256);
        assert!(baixar(&format!("{ARQUIVOS}/v0.0.0/nao-existe.exe"), &p).is_err());
        fs::remove_file(p).unwrap();
    }
}
