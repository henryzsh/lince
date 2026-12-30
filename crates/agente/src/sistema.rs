//! Uso de memória, processador, disco e programas, direto do Windows, sem WMI.
use destoa_comum::{Programa, Uso};
use std::{collections::{HashMap, HashSet}, mem::{size_of, zeroed}, ptr::{null, null_mut}, time::Instant};
use windows_sys::Win32::{
    Foundation::*,
    Storage::FileSystem::*,
    System::{Diagnostics::ToolHelp::*, Ioctl::*, ProcessStatus::*, SystemInformation::*, Threading::*, IO::DeviceIoControl},
};

pub fn texto_w(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
pub fn agora() -> i64 {
    time::OffsetDateTime::now_utc().unix_timestamp()
}
fn cem_ns(f: FILETIME) -> u64 {
    ((f.dwHighDateTime as u64) << 32) | f.dwLowDateTime as u64
}

pub fn memoria() -> Option<(u8, u32)> {
    unsafe {
        let mut m: MEMORYSTATUSEX = zeroed();
        m.dwLength = size_of::<MEMORYSTATUSEX>() as u32;
        (GlobalMemoryStatusEx(&mut m) != 0).then(|| (m.dwMemoryLoad.min(100) as u8, (m.ullTotalPhys >> 20) as u32))
    }
}

/// (ocioso, total), somando todos os núcleos.
fn tempos_cpu() -> Option<(u64, u64)> {
    unsafe {
        let (mut i, mut k, mut u) = (zeroed(), zeroed(), zeroed());
        // O tempo de kernel já inclui o ocioso.
        (GetSystemTimes(&mut i, &mut k, &mut u) != 0).then(|| (cem_ns(i), cem_ns(k) + cem_ns(u)))
    }
}

/// (ocioso, relógio) de cada disco físico.
fn tempos_disco() -> HashMap<u32, (i64, i64)> {
    let mut saida = HashMap::new();
    for n in 0..16 {
        unsafe {
            // Acesso 0: só consulta, não lê nem escreve no disco.
            let h = CreateFileW(texto_w(&format!(r"\\.\PhysicalDrive{n}")).as_ptr(), 0, FILE_SHARE_READ | FILE_SHARE_WRITE, null(), OPEN_EXISTING, 0, null_mut());
            if h == INVALID_HANDLE_VALUE {
                continue;
            }
            let mut d: DISK_PERFORMANCE = zeroed();
            let mut lidos = 0;
            if DeviceIoControl(h, IOCTL_DISK_PERFORMANCE, null(), 0, &mut d as *mut _ as _, size_of::<DISK_PERFORMANCE>() as u32, &mut lidos, null_mut()) != 0 {
                saida.insert(n, (d.IdleTime, d.QueryTime));
            }
            CloseHandle(h);
        }
    }
    saida
}

fn ocupado(ocioso: u64, total: u64) -> Option<u8> {
    (total > 0).then(|| (100 - 100 * ocioso.min(total) / total) as u8)
}

pub struct Medidor {
    cpu: Option<(u64, u64)>,
    disco: HashMap<u32, (i64, i64)>,
    // (pid, criação) -> processador gasto. A criação evita confundir um pid reaproveitado.
    processos: HashMap<(u32, u64), u64>,
    quando: Instant,
    nucleos: u64,
}

impl Medidor {
    pub fn novo() -> Self {
        let nucleos = std::thread::available_parallelism().map_or(1, |n| n.get() as u64);
        let mut m = Self { cpu: tempos_cpu(), disco: tempos_disco(), processos: HashMap::new(), quando: Instant::now(), nucleos };
        m.programas();
        m
    }

    /// Média desde a chamada anterior.
    pub fn uso(&mut self) -> Uso {
        let cpu = tempos_cpu();
        let disco = tempos_disco();
        let pct_cpu = self.cpu.zip(cpu).and_then(|(a, b)| ocupado(b.0.saturating_sub(a.0), b.1.saturating_sub(a.1)));
        let pct_disco = disco.iter().filter_map(|(n, b)| {
            let a = self.disco.get(n)?;
            ocupado(b.0.saturating_sub(a.0).max(0) as u64, b.1.saturating_sub(a.1).max(0) as u64)
        }).max();
        self.cpu = cpu;
        self.disco = disco;
        Uso { t: agora(), mem: memoria().map(|m| m.0), cpu: pct_cpu, disco: pct_disco }
    }

    /// Os 5 que mais ocupam memória e os 3 que mais usaram processador desde a chamada anterior.
    pub fn programas(&mut self) -> Vec<Programa> {
        let janela = self.quando.elapsed().as_nanos() as u64 / 100 * self.nucleos;
        self.quando = Instant::now();
        let mut vistos = HashMap::new();
        let mut soma: HashMap<String, (u64, u64)> = HashMap::new();
        for (pid, nome) in processos() {
            unsafe {
                let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
                if h.is_null() {
                    continue;
                }
                let mut c: PROCESS_MEMORY_COUNTERS = zeroed();
                let (mut nasceu, mut fim, mut k, mut u) = (zeroed(), zeroed(), zeroed(), zeroed());
                if K32GetProcessMemoryInfo(h, &mut c, size_of::<PROCESS_MEMORY_COUNTERS>() as u32) != 0
                    && GetProcessTimes(h, &mut nasceu, &mut fim, &mut k, &mut u) != 0
                {
                    let (chave, gasto) = ((pid, cem_ns(nasceu)), cem_ns(k) + cem_ns(u));
                    // Processo que não estava na leitura anterior nasceu depois dela: tudo que gastou conta.
                    let antes = self.processos.get(&chave).copied().unwrap_or(0);
                    let s = soma.entry(nome).or_default();
                    s.0 += c.WorkingSetSize as u64;
                    s.1 += gasto.saturating_sub(antes);
                    vistos.insert(chave, gasto);
                }
                CloseHandle(h);
            }
        }
        self.processos = vistos;
        let mut v: Vec<_> = soma.into_iter().collect();
        v.sort_by_key(|x| std::cmp::Reverse(x.1 .1));
        let mut nomes: HashSet<String> = v.iter().take(3).filter(|x| x.1 .1 > 0).map(|x| x.0.clone()).collect();
        v.sort_by_key(|x| std::cmp::Reverse(x.1 .0));
        nomes.extend(v.iter().take(5).map(|x| x.0.clone()));
        v.into_iter().filter(|x| nomes.contains(&x.0)).map(|(nome, (mem, cpu))| Programa {
            nome,
            mem_mb: (mem >> 20) as u32,
            cpu: (janela > 0).then(|| (100 * cpu / janela).min(100) as u8),
        }).collect()
    }
}

fn processos() -> Vec<(u32, String)> {
    let mut v = Vec::new();
    unsafe {
        let s = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if s == INVALID_HANDLE_VALUE {
            return v;
        }
        let mut p: PROCESSENTRY32W = zeroed();
        p.dwSize = size_of::<PROCESSENTRY32W>() as u32;
        let mut ok = Process32FirstW(s, &mut p);
        while ok != 0 {
            let n = p.szExeFile.iter().position(|x| *x == 0).unwrap_or(p.szExeFile.len());
            v.push((p.th32ProcessID, String::from_utf16_lossy(&p.szExeFile[..n])));
            ok = Process32NextW(s, &mut p);
        }
        CloseHandle(s);
    }
    v
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn mede_este_pc() {
        let mut m = Medidor::novo();
        // Ocupa um núcleo, para o próprio teste aparecer na conta de processador.
        let t = Instant::now();
        while t.elapsed().as_millis() < 400 { std::hint::black_box(0); }
        let u = m.uso();
        for v in [u.mem, u.cpu, u.disco] {
            assert!(v.is_some_and(|x| x <= 100), "{u:?}");
        }
        let lista = m.programas();
        assert!(lista.len() >= 5 && lista.iter().any(|p| p.mem_mb > 0), "{lista:?}");
        assert!(processos().iter().any(|p| p.0 == std::process::id()));
    }

    #[test]
    fn conta_de_ocupado() {
        assert_eq!(ocupado(25, 100), Some(75));
        assert_eq!(ocupado(200, 100), Some(0));
        assert_eq!(ocupado(0, 0), None);
    }
}
