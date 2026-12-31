//! Saúde dos componentes. Usa WMI, que é pesado: poucas vezes por dia.
use crate::sistema::{agora, memoria, texto_w};
use lince_comum::*;
use serde::{de::DeserializeOwned, Deserialize};
use std::{collections::BTreeSet, ptr::null_mut};
use windows_sys::Win32::{Storage::FileSystem::*, System::{SystemInformation::GetTickCount64, WindowsProgramming::DRIVE_FIXED}};
use windows_registry::{Key, LOCAL_MACHINE, USERS};
use wmi::{COMLibrary, WMIConnection};

const DISCOS: &str = r"ROOT\Microsoft\Windows\Storage";

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct DiscoFisico { #[serde(rename = "__RELPATH")] caminho: String, device_id: String, friendly_name: Option<String>, health_status: Option<u16>, media_type: Option<u16> }
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Contador { wear: Option<u8>, temperature: Option<u8> }
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct DiscoLogico { number: Option<u32>, is_boot: Option<bool> }
#[derive(Deserialize)]
struct PenteWmi { #[serde(rename = "Capacity")] capacidade: Option<u64>, #[serde(rename = "SMBIOSMemoryType")] tipo: Option<u32> }
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Placa { memory_devices: Option<u16> }
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Inicia { name: Option<String>, location: Option<String>, #[serde(rename = "UserSID")] sid: Option<String> }
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct BateriaFabrica { instance_name: String, designed_capacity: Option<u32> }
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct BateriaAtual { instance_name: String, full_charged_capacity: Option<u32> }

/// `None` quando a consulta falha: não medido.
fn consultar<T: DeserializeOwned>(c: Option<&WMIConnection>, q: &str) -> Option<Vec<T>> {
    c?.raw_query(q).ok()
}

pub fn ler() -> Saude {
    // Abre e fecha aqui dentro para não segurar memória entre as leituras.
    let com = COMLibrary::new().ok();
    let abrir = |ns: &str| com.and_then(|c| WMIConnection::with_namespace_path(ns, c).ok());
    let (geral, armazem, driver) = (abrir(r"ROOT\CIMV2"), abrir(DISCOS), abrir(r"ROOT\WMI"));
    let (geral, armazem, driver) = (geral.as_ref(), armazem.as_ref(), driver.as_ref());

    let placas: Option<Vec<Placa>> = consultar(geral, "SELECT MemoryDevices FROM Win32_PhysicalMemoryArray");
    let inicia: Option<Vec<Inicia>> = consultar(geral, "SELECT Name, Location, UserSID FROM Win32_StartupCommand");
    Saude {
        t: agora(),
        ligado_ha_s: unsafe { GetTickCount64() } / 1000,
        mem_mb: memoria().map(|m| m.1),
        pentes: consultar::<PenteWmi>(geral, "SELECT Capacity, SMBIOSMemoryType FROM Win32_PhysicalMemory").unwrap_or_default().into_iter()
            .filter_map(|p| Some(Pente { mb: (p.capacidade? >> 20) as u32, padrao: padrao(p.tipo?).map(str::to_owned) })).collect(),
        encaixes: placas.map(|v| v.iter().filter_map(|p| p.memory_devices).map(u32::from).sum()).filter(|n| *n > 0),
        discos: discos(armazem),
        volumes: volumes(),
        baterias: baterias(driver),
        inicia: inicia.map(|v| v.into_iter().filter(ativado).filter_map(|i| i.name).collect::<BTreeSet<_>>().into_iter().collect()),
    }
}

/// O primeiro byte ímpar quer dizer que a pessoa desativou. Sem valor, está ativado.
pub fn liberado(chave: &Key, nome: &str) -> bool {
    chave.get_value(nome).map_or(true, |v| v.first().is_none_or(|b| b % 2 == 0))
}

/// Em StartupApproved: se vale para todas as contas, a subchave e o nome do valor.
fn onde_libera(i: &Inicia) -> Option<(bool, &'static str, String)> {
    let (nome, local) = (i.name.as_deref()?, i.location.as_deref()?);
    Some(match local {
        "Common Startup" => (true, "StartupFolder", format!("{nome}.lnk")),
        "Startup" => (false, "StartupFolder", format!("{nome}.lnk")),
        l => (l.starts_with("HKLM"), if l.to_lowercase().contains("wow6432node") { "Run32" } else { "Run" }, nome.into()),
    })
}

/// O Windows lista também quem foi desativado no Gerenciador de Tarefas ou no Lince.
fn ativado(i: &Inicia) -> bool {
    let Some((todos, sub, nome)) = onde_libera(i) else { return true };
    let chave = format!(r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\{sub}");
    // O agente roda na conta do sistema: a marca de cada pessoa está no registro dela.
    let k = if todos { LOCAL_MACHINE.open(chave) } else { let Some(sid) = &i.sid else { return true }; USERS.open(format!(r"{sid}\{chave}")) };
    k.map_or(true, |k| liberado(&k, &nome))
}

fn padrao(smbios: u32) -> Option<&'static str> {
    Some(match smbios { 24 => "DDR3", 26 => "DDR4", 29 => "LPDDR3", 30 => "LPDDR4", 34 => "DDR5", 35 => "LPDDR5", _ => return None })
}

fn discos(c: Option<&WMIConnection>) -> Vec<Disco> {
    let logicos: Option<Vec<DiscoLogico>> = consultar(c, "SELECT Number, IsBoot FROM MSFT_Disk");
    consultar::<DiscoFisico>(c, "SELECT * FROM MSFT_PhysicalDisk").unwrap_or_default().into_iter().map(|d| {
        // Só vem disco por disco (listar todos os contadores volta vazio) e só como administrador.
        let k = consultar::<Contador>(c, &format!("ASSOCIATORS OF {{{}}} WHERE ResultClass = MSFT_StorageReliabilityCounter", d.caminho)).and_then(|v| v.into_iter().next());
        Disco {
            nome: d.friendly_name.unwrap_or_else(|| "Disco".into()),
            ssd: match d.media_type { Some(3) => Some(false), Some(4) => Some(true), _ => None },
            situacao: match d.health_status { Some(0) => Some(Situacao::Saudavel), Some(1) => Some(Situacao::Alerta), Some(2) => Some(Situacao::Falha), _ => None },
            desgaste: k.as_ref().and_then(|k| k.wear).filter(|w| *w <= 100),
            // Disco que não tem sensor responde 0.
            temperatura: k.as_ref().and_then(|k| k.temperature).filter(|t| *t > 0),
            windows: logicos.as_ref().and_then(|v| v.iter().find(|l| l.number.map(|n| n.to_string()).as_deref() == Some(&d.device_id))?.is_boot),
        }
    }).collect()
}

fn baterias(c: Option<&WMIConnection>) -> Vec<Bateria> {
    let fabrica: Vec<BateriaFabrica> = consultar(c, "SELECT InstanceName, DesignedCapacity FROM BatteryStaticData").unwrap_or_default();
    consultar::<BateriaAtual>(c, "SELECT InstanceName, FullChargedCapacity FROM BatteryFullChargedCapacity").unwrap_or_default().into_iter().map(|b| Bateria {
        de_fabrica: fabrica.iter().find(|f| f.instance_name == b.instance_name).and_then(|f| f.designed_capacity).filter(|x| *x > 0),
        atual: b.full_charged_capacity.filter(|x| *x > 0),
    }).collect()
}

fn volumes() -> Vec<Volume> {
    let mapa = unsafe { GetLogicalDrives() };
    (0..26u8).filter(|i| mapa & (1 << i) != 0).filter_map(|i| {
        let letra = (b'A' + i) as char;
        let raiz = texto_w(&format!(r"{letra}:\"));
        let (mut total, mut livre) = (0u64, 0u64);
        let ok = unsafe { GetDriveTypeW(raiz.as_ptr()) == DRIVE_FIXED && GetDiskFreeSpaceExW(raiz.as_ptr(), null_mut(), &mut total, &mut livre) != 0 };
        (ok && total > 0).then(|| Volume { letra, total_gb: (total >> 30) as u32, livre_gb: (livre >> 30) as u32 })
    }).collect()
}

#[cfg(test)]
mod testes {
    #[test]
    fn acha_a_marca_de_desativado() {
        let onde = |local: &str| super::onde_libera(&super::Inicia { name: Some("X".into()), location: Some(local.into()), sid: None });
        assert_eq!(onde(r"HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\Run"), Some((true, "Run", "X".into())));
        assert_eq!(onde(r"HKLM\SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Run"), Some((true, "Run32", "X".into())));
        assert_eq!(onde(r"HKU\S-1-5-21-1\SOFTWARE\Microsoft\Windows\CurrentVersion\Run"), Some((false, "Run", "X".into())));
        assert_eq!([onde("Startup"), onde("Common Startup")], [Some((false, "StartupFolder", "X.lnk".into())), Some((true, "StartupFolder", "X.lnk".into()))]);
    }

    #[test]
    fn le_este_pc() {
        println!("abre com o Windows: {:?}", super::ler().inicia);
        let s = super::ler();
        assert!(s.mem_mb.is_some_and(|m| m > 1000));
        assert!(!s.pentes.is_empty() && s.encaixes.is_some());
        assert!(s.volumes.iter().any(|v| v.letra == 'C' && v.livre_gb <= v.total_gb));
        assert_eq!(s.discos.iter().filter(|d| d.windows == Some(true)).count(), 1, "{:?}", s.discos);
        assert!(s.discos.iter().all(|d| d.situacao.is_some()));
    }
}
