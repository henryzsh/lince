//! Lê do Windows os processos, os ícones e as peças que a tela do próprio PC mostra. Só com a janela aberta, e nada disto sai do PC.
use crate::processos::{gpu_por_processo, papel, Consumo, Ficha, Id, Processo};
use gpui_kit::RenderImage;
use lince_agente::sistema::texto_w;
use std::{collections::{HashMap, HashSet}, ffi::c_void, mem::{size_of, zeroed}, ptr::{null, null_mut}, sync::Arc, thread, time::{Duration, Instant}};
use windows_sys::{
    core::PWSTR,
    Wdk::System::{SystemInformation::NtQuerySystemInformation, Threading::NtQueryInformationProcess},
    Win32::{
        Foundation::*, Graphics::{Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED}, Gdi::*}, Storage::FileSystem::*,
        System::{Performance::*, SystemInformation::{GetLogicalProcessorInformationEx, GetTickCount64, RelationProcessorCore, RelationProcessorPackage}, Threading::*}, UI::{Shell::ShellExecuteW, WindowsAndMessaging::*},
    },
};

fn de_w(t: &[u16]) -> String {
    String::from_utf16_lossy(&t[..t.iter().position(|x| *x == 0).unwrap_or(t.len())])
}

#[repr(C)]
struct TextoNt { bytes: u16, cabe: u16, onde: *mut u16 }

/// SYSTEM_PROCESS_INFORMATION, a mesma lista que o Gerenciador de Tarefas usa. Vem de uma vez só e inclui os processos protegidos.
#[repr(C)]
struct Bruto {
    proximo: u32, threads: u32, mem_propria: i64, _a: [u32; 2], _ciclos: u64, nasceu: i64, usuario: i64, nucleo: i64,
    nome: TextoNt, _prioridade: i32, pid: usize, _pai: usize, identificadores: u32, _sessao: u32, _chave: usize,
    _virtual: [usize; 2], _faltas: u32, _pico: usize, mem_em_uso: usize, _paginas: [usize; 7], _operacoes: [i64; 3], lidos: i64, gravados: i64, _outros: i64,
}
const _: () = assert!(size_of::<Bruto>() == 256);
const LISTA: i32 = 5;
const CAMINHO_DO_PID: i32 = 88;
const LINHA_DE_COMANDO: i32 = 60;

struct Lido { id: Id, exe: String, mem: u64, cpu: u64, lidos: u64, gravados: u64, threads: u32, identificadores: u32 }

fn listar() -> Vec<Lido> {
    let mut b: Vec<u64> = vec![0; 128 * 1024];
    for _ in 0..6 {
        let mut precisa = 0;
        let r = unsafe { NtQuerySystemInformation(LISTA, b.as_mut_ptr() as _, (b.len() * 8) as u32, &mut precisa) };
        if r == STATUS_INFO_LENGTH_MISMATCH { b = vec![0; (precisa as usize / 8 + 8192).max(b.len() * 2)]; continue; }
        if r != 0 { return vec![]; }
        let (mut v, mut onde) = (vec![], 0usize);
        loop {
            let p = unsafe { ((b.as_ptr() as *const u8).add(onde) as *const Bruto).read_unaligned() };
            // O pid 0 é o tempo ocioso, não um programa.
            if p.pid != 0 {
                let nome = if p.nome.onde.is_null() { String::new() } else { String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(p.nome.onde, p.nome.bytes as usize / 2) }) };
                let mem = if p.mem_propria > 0 { p.mem_propria as u64 } else { p.mem_em_uso as u64 };
                v.push(Lido { id: (p.pid as u32, p.nasceu as u64), exe: nome, mem, cpu: (p.usuario + p.nucleo) as u64, lidos: p.lidos as u64, gravados: p.gravados as u64, threads: p.threads, identificadores: p.identificadores });
            }
            if p.proximo == 0 { return v; }
            onde += p.proximo as usize;
        }
    }
    vec![]
}

/// `\Device\HarddiskVolume3` é `C:`.
fn unidades() -> Vec<(String, String)> {
    ('A'..='Z').filter_map(|l| {
        let mut t = [0u16; 512];
        (unsafe { QueryDosDeviceW(texto_w(&format!("{l}:")).as_ptr(), t.as_mut_ptr(), 512) } > 0).then(|| (de_w(&t) + "\\", format!("{l}:\\")))
    }).collect()
}

fn caminho(pid: u32, unidades: &[(String, String)]) -> Option<String> {
    #[repr(C)]
    struct Pedido { pid: usize, nome: TextoNt }
    let mut t = [0u16; 1024];
    if let Some(h) = Aberto::novo(pid, PROCESS_QUERY_LIMITED_INFORMATION) {
        let mut n = 1024;
        if unsafe { QueryFullProcessImageNameW(h.0, PROCESS_NAME_WIN32, t.as_mut_ptr(), &mut n) } != 0 { return Some(String::from_utf16_lossy(&t[..n as usize])); }
    }
    // Sem abrir o processo: funciona também nos que o Windows protege, como o antivírus.
    let mut p = Pedido { pid: pid as usize, nome: TextoNt { bytes: 0, cabe: 2048, onde: t.as_mut_ptr() } };
    if unsafe { NtQuerySystemInformation(CAMINHO_DO_PID, &mut p as *mut _ as _, size_of::<Pedido>() as u32, null_mut()) } != 0 { return None; }
    let nativo = String::from_utf16_lossy(&t[..(p.nome.bytes as usize / 2).min(1024)]);
    unidades.iter().find_map(|(de, para)| nativo.strip_prefix(de.as_str()).map(|r| format!("{para}{r}")))
}

fn funcao(pid: u32, exe: &str) -> Option<&'static str> {
    let h = Aberto::novo(pid, PROCESS_QUERY_LIMITED_INFORMATION)?;
    let mut b = vec![0u64; 8 * 1024];
    let r = unsafe { NtQueryInformationProcess(h.0, LINHA_DE_COMANDO, b.as_mut_ptr() as _, (b.len() * 8) as u32, null_mut()) };
    if r != 0 { return None; }
    let t = unsafe { &*(b.as_ptr() as *const TextoNt) };
    if t.onde.is_null() { return None; }
    papel(&String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(t.onde, t.bytes as usize / 2) }), exe)
}

/// Fecha sozinho ao sair de cena.
struct Aberto(HANDLE);
impl Aberto {
    fn novo(pid: u32, acesso: u32) -> Option<Self> {
        let h = unsafe { OpenProcess(acesso, 0, pid) };
        (!h.is_null()).then_some(Self(h))
    }
    fn nasceu(&self) -> Option<u64> {
        unsafe {
            let (mut n, mut a, mut b, mut c): (FILETIME, FILETIME, FILETIME, FILETIME) = zeroed();
            (GetProcessTimes(self.0, &mut n, &mut a, &mut b, &mut c) != 0).then(|| ((n.dwHighDateTime as u64) << 32) | n.dwLowDateTime as u64)
        }
    }
}
impl Drop for Aberto {
    fn drop(&mut self) { unsafe { CloseHandle(self.0); } }
}

// ---------- Janelas ----------
/// As janelas que a pessoa vê, com o processo dono de cada uma.
fn janelas() -> Vec<(usize, u32)> {
    unsafe extern "system" fn dentro(h: HWND, l: LPARAM) -> BOOL {
        let (de_fora, achado) = &mut *(l as *mut (u32, u32));
        let mut pid = 0;
        GetWindowThreadProcessId(h, &mut pid);
        if pid != *de_fora { *achado = pid; return 0; }
        1
    }
    unsafe extern "system" fn cada(h: HWND, l: LPARAM) -> BOOL {
        let v = &mut *(l as *mut Vec<(usize, u32)>);
        if IsWindowVisible(h) == 0 || !GetWindow(h, GW_OWNER).is_null() || GetWindowTextLengthW(h) == 0 || GetWindowLongPtrW(h, GWL_EXSTYLE) as u32 & WS_EX_TOOLWINDOW != 0 { return 1; }
        // Apps da Loja suspensos têm janela, mas o Windows a esconde.
        let mut oculta = 0u32;
        if DwmGetWindowAttribute(h, DWMWA_CLOAKED as u32, &mut oculta as *mut _ as _, 4) == 0 && oculta != 0 { return 1; }
        let (mut classe, mut pid) = ([0u16; 64], 0);
        GetClassNameW(h, classe.as_mut_ptr(), 64);
        GetWindowThreadProcessId(h, &mut pid);
        // A moldura dos apps da Loja é de outro processo: o dono está dentro.
        if de_w(&classe) == "ApplicationFrameWindow" {
            let mut par = (pid, pid);
            EnumChildWindows(h, Some(dentro), &mut par as *mut _ as LPARAM);
            pid = par.1;
        }
        v.push((h as usize, pid));
        1
    }
    let mut v: Vec<(usize, u32)> = vec![];
    unsafe { EnumWindows(Some(cada), &mut v as *mut _ as LPARAM) };
    v
}

// ---------- Ficha do arquivo ----------
fn ficha(caminho: &str) -> Ficha {
    let (descricao, editora) = versao(caminho);
    Ficha { descricao, editora, icone: icone(caminho) }
}

pub fn versao(caminho: &str) -> (Option<String>, Option<String>) {
    let w = texto_w(caminho);
    unsafe {
        let t = GetFileVersionInfoSizeExW(FILE_VER_GET_LOCALISED, w.as_ptr(), &mut 0);
        if t == 0 { return (None, None); }
        let mut b = vec![0u64; t as usize / 8 + 1];
        if GetFileVersionInfoExW(FILE_VER_GET_LOCALISED, w.as_ptr(), 0, t, b.as_mut_ptr() as _) == 0 { return (None, None); }
        let valor = |nome: &str| {
            let (mut p, mut n): (*mut c_void, u32) = (null_mut(), 0);
            (VerQueryValueW(b.as_ptr() as _, texto_w(nome).as_ptr(), &mut p, &mut n) != 0 && n > 0 && !p.is_null()).then_some((p, n))
        };
        let Some((lingua, _)) = valor(r"\VarFileInfo\Translation").filter(|x| x.1 >= 4) else { return (None, None) };
        let (a, c) = (*(lingua as *const u16), *(lingua as *const u16).add(1));
        let texto = |campo: &str| valor(&format!(r"\StringFileInfo\{a:04x}{c:04x}\{campo}")).map(|(p, n)| de_w(std::slice::from_raw_parts(p as *const u16, n as usize)).trim().chars().take(60).collect::<String>()).filter(|t| !t.is_empty());
        (texto("FileDescription"), texto("CompanyName"))
    }
}

/// Os pontos de um desenho do Windows, de cima para baixo.
unsafe fn pontos_de(dc: HDC, b: HBITMAP, lado: usize) -> Option<Vec<u8>> {
    let mut info: BITMAPINFO = zeroed();
    info.bmiHeader = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: lado as i32, biHeight: -(lado as i32), biPlanes: 1, biBitCount: 32, ..zeroed() };
    let mut v = vec![0u8; lado * lado * 4];
    (GetDIBits(dc, b, 0, lado as u32, v.as_mut_ptr() as _, &mut info, DIB_RGB_COLORS) != 0).then_some(v)
}

fn figura(cor: Vec<u8>, lado: usize) -> Option<Arc<RenderImage>> {
    // O GPUI quer azul, verde, vermelho: a mesma ordem do Windows.
    Some(Arc::new(RenderImage::new(vec![image::Frame::new(image::RgbaImage::from_raw(lado as u32, lado as u32, cor)?)])))
}

/// Um desenho que o Windows entrega já misturado com a transparência. Quem chama continua dono dele.
pub fn figura_pronta(desenho: *mut c_void, lado: usize) -> Option<Arc<RenderImage>> {
    unsafe {
        let mut b: BITMAP = zeroed();
        if GetObjectW(desenho, size_of::<BITMAP>() as i32, &mut b as *mut _ as _) == 0 || b.bmWidth != lado as i32 || b.bmHeight.abs() != lado as i32 { return None; }
        let dc = GetDC(null_mut());
        let v = pontos_de(dc, desenho, lado);
        ReleaseDC(null_mut(), dc);
        let mut v = v?;
        desmisturar(&mut v);
        figura(v, lado)
    }
}

fn desmisturar(v: &mut [u8]) {
    for p in v.chunks_mut(4) {
        let a = p[3] as u32;
        if a > 0 && a < 255 { for x in &mut p[..3] { *x = (*x as u32 * 255 / a).min(255) as u8; } }
    }
}

/// O ícone do próprio .exe, com 32 px.
pub fn icone(caminho: &str) -> Option<Arc<RenderImage>> {
    const L: usize = 32;
    unsafe {
        let mut h: HICON = null_mut();
        // O nome tem limite de 260 letras nesta função.
        let w = texto_w(caminho);
        if w.len() > 260 || !matches!(PrivateExtractIconsW(w.as_ptr(), 0, L as i32, L as i32, &mut h, null_mut(), 1, 0), 1..=0xFFFF_FFFE) || h.is_null() { return None; }
        let mut i: ICONINFO = zeroed();
        let ok = GetIconInfo(h, &mut i) != 0;
        DestroyIcon(h);
        if !ok { return None; }
        let dc = GetDC(null_mut());
        let ler = |b: HBITMAP| (!b.is_null()).then(|| pontos_de(dc, b, L)).flatten();
        let (cor, mascara) = (ler(i.hbmColor), ler(i.hbmMask));
        ReleaseDC(null_mut(), dc);
        DeleteObject(i.hbmColor);
        DeleteObject(i.hbmMask);
        let mut cor = cor?;
        // Ícone antigo não tem transparência na cor: ela vem na máscara, em que branco é o que não aparece.
        if cor.chunks(4).all(|p| p[3] == 0) {
            let m = mascara?;
            for (p, m) in cor.chunks_mut(4).zip(m.chunks(4)) { p[3] = if m[0] == 0 { 255 } else { 0 }; }
        }
        figura(cor, L)
    }
}

// ---------- GPU ----------
pub struct Gpu { consulta: isize, contador: isize }
impl Gpu {
    pub fn nova() -> Option<Self> {
        unsafe {
            let mut g = Gpu { consulta: 0, contador: 0 };
            if PdhOpenQueryW(null(), 0, &mut g.consulta) != 0 { return None; }
            // Em inglês: o nome do contador muda com a língua do Windows.
            if PdhAddEnglishCounterW(g.consulta, texto_w(r"\GPU Engine(*)\Utilization Percentage").as_ptr(), 0, &mut g.contador) != 0 { return None; }
            PdhCollectQueryData(g.consulta);
            Some(g)
        }
    }
    /// O uso do PC desde a leitura anterior.
    pub fn total(&self) -> Option<f64> {
        self.ler().map(|x| x.0)
    }
    fn ler(&self) -> Option<(f64, HashMap<u32, f64>)> {
        unsafe {
            if PdhCollectQueryData(self.consulta) != 0 { return None; }
            varios(self.contador).map(|l| gpu_por_processo(l.iter().map(|x| (x.0.as_str(), x.1))))
        }
    }
}
/// O valor de cada parte de um contador com `*`.
unsafe fn varios(contador: isize) -> Option<Vec<(String, f64)>> {
    let (mut bytes, mut n) = (0, 0);
    PdhGetFormattedCounterArrayW(contador, PDH_FMT_DOUBLE, &mut bytes, &mut n, null_mut());
    if bytes == 0 { return None; }
    let mut b = vec![0u64; bytes as usize / 8 + 1];
    if PdhGetFormattedCounterArrayW(contador, PDH_FMT_DOUBLE, &mut bytes, &mut n, b.as_mut_ptr() as _) != 0 { return None; }
    let l = std::slice::from_raw_parts(b.as_ptr() as *const PDH_FMT_COUNTERVALUE_ITEM_W, n as usize);
    Some(l.iter().filter(|x| matches!(x.FmtValue.CStatus, PDH_CSTATUS_VALID_DATA | PDH_CSTATUS_NEW_DATA)).map(|x| (de_ptr(x.szName), x.FmtValue.Anonymous.doubleValue)).collect())
}
impl Drop for Gpu {
    fn drop(&mut self) { unsafe { PdhCloseQuery(self.consulta); } }
}
unsafe fn de_ptr(p: PWSTR) -> String {
    let n = (0..).take_while(|i| *p.add(*i) != 0).count();
    String::from_utf16_lossy(std::slice::from_raw_parts(p, n))
}

// ---------- Os números de Desempenho ----------
/// O que a tela Desempenho mostra além das curvas. `None` é "não medido".
#[derive(Clone, Debug, Default)]
pub struct Extras {
    /// Parte da CPU usada pelo próprio Windows, em %.
    pub kernel: Option<f64>,
    pub ghz: Option<f64>,
    /// MB por segundo, somando os discos.
    pub leitura: Option<f64>,
    pub gravacao: Option<f64>,
    pub video_mb: Option<f64>,
}

pub struct Contadores { consulta: isize, um: [isize; 4], video: [isize; 2], mhz: Option<u32> }
impl Contadores {
    pub fn novos() -> Self {
        unsafe {
            let mut c = Self { consulta: 0, um: [0; 4], video: [0; 2], mhz: windows_registry::LOCAL_MACHINE.open(r"HARDWARE\DESCRIPTION\System\CentralProcessor\0").and_then(|k| k.get_u32("~MHz")).ok() };
            if PdhOpenQueryW(null(), 0, &mut c.consulta) != 0 { return c; }
            // Contador que este Windows não tem fica em zero, e a tela diz que não mediu.
            let nomes = [r"\Processor Information(_Total)\% Privileged Time", r"\Processor Information(_Total)\% Processor Performance", r"\PhysicalDisk(_Total)\Disk Read Bytes/sec", r"\PhysicalDisk(_Total)\Disk Write Bytes/sec"];
            for (h, nome) in c.um.iter_mut().zip(nomes).chain(c.video.iter_mut().zip([r"\GPU Adapter Memory(*)\Dedicated Usage", r"\GPU Adapter Memory(*)\Shared Usage"])) {
                if PdhAddEnglishCounterW(c.consulta, texto_w(nome).as_ptr(), 0, h) != 0 { *h = 0; }
            }
            PdhCollectQueryData(c.consulta);
            c
        }
    }
    pub fn ler(&self) -> Extras {
        unsafe {
            if self.consulta == 0 || PdhCollectQueryData(self.consulta) != 0 { return Extras::default(); }
            let um = |i: usize| {
                let mut v: PDH_FMT_COUNTERVALUE = zeroed();
                (self.um[i] != 0 && PdhGetFormattedCounterValue(self.um[i], PDH_FMT_DOUBLE, null_mut(), &mut v) == 0).then(|| v.Anonymous.doubleValue)
            };
            let video: Vec<f64> = self.video.iter().filter(|c| **c != 0).filter_map(|c| varios(*c)).map(|l| l.iter().map(|x| x.1).sum()).collect();
            Extras {
                kernel: um(0), ghz: um(1).zip(self.mhz).map(|(p, m)| p / 100. * m as f64 / 1000.).filter(|g| *g > 0.),
                leitura: um(2).map(|b| b / 1048576.), gravacao: um(3).map(|b| b / 1048576.), video_mb: (!video.is_empty()).then(|| video.iter().sum::<f64>() / 1048576.),
            }
        }
    }
}
impl Drop for Contadores {
    fn drop(&mut self) { unsafe { if self.consulta != 0 { PdhCloseQuery(self.consulta); } } }
}

/// Núcleos e soquetes de verdade, sem contar os lógicos.
pub fn nucleos() -> Option<(usize, usize)> {
    let conta = |tipo| unsafe {
        let mut bytes = 0;
        GetLogicalProcessorInformationEx(tipo, null_mut(), &mut bytes);
        let mut b = vec![0u64; bytes as usize / 8 + 1];
        if bytes == 0 || GetLogicalProcessorInformationEx(tipo, b.as_mut_ptr() as _, &mut bytes) == 0 { return None; }
        // Cada item diz o próprio tamanho.
        let (mut i, mut n) = (0usize, 0usize);
        while i + 8 <= bytes as usize {
            let t = ((b.as_ptr() as *const u8).add(i + 4) as *const u32).read_unaligned() as usize;
            if t == 0 { break; }
            (i, n) = (i + t, n + 1);
        }
        (n > 0).then_some(n)
    };
    Some((conta(RelationProcessorCore)?, conta(RelationProcessorPackage)?))
}

pub fn virtualizacao() -> bool {
    // Com o Hyper-V ligado, o Windows diz que não há suporte: quem responde é o próprio processador.
    unsafe { IsProcessorFeaturePresent(PF_VIRT_FIRMWARE_ENABLED) != 0 || std::arch::x86_64::__cpuid(1).ecx >> 31 == 1 }
}

/// O endereço deste PC na rede. Nada é enviado: só pergunta ao Windows por onde sairia.
pub fn endereco() -> Option<String> {
    let s = std::net::UdpSocket::bind("0.0.0.0:0").ok()?;
    s.connect("192.0.2.1:9").ok()?;
    s.local_addr().ok().map(|a| a.ip().to_string())
}

// ---------- Leitura ----------
pub struct Leitor {
    antes: HashMap<Id, (u64, u64, u64)>,
    quando: Instant,
    nucleos: f64,
    unidades: Vec<(String, String)>,
    windows: String,
    /// O que não muda na vida de um processo.
    fixos: HashMap<Id, (Option<String>, Option<&'static str>)>,
    fichas: HashMap<String, Arc<Ficha>>,
    sem_ficha: Arc<Ficha>,
    gpu: Option<Gpu>,
}

impl Leitor {
    pub fn novo() -> Self {
        let windows = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into()).to_lowercase() + "\\";
        let antes = listar().into_iter().map(|p| (p.id, (p.cpu, p.lidos, p.gravados))).collect();
        Self { antes, quando: Instant::now(), nucleos: thread::available_parallelism().map_or(1., |n| n.get() as f64), unidades: unidades(), windows, fixos: HashMap::new(), fichas: HashMap::new(), sem_ficha: Default::default(), gpu: Gpu::nova() }
    }

    /// O uso é a média desde a chamada anterior. O segundo valor é a GPU do PC, se o Windows informar.
    pub fn ler(&mut self) -> (Vec<Processo>, Option<f64>) {
        let lista = listar();
        let s = self.quando.elapsed().as_secs_f64().max(0.001);
        self.quando = Instant::now();
        let (gpu, gpus) = match self.gpu.as_ref().and_then(Gpu::ler) { Some((t, m)) => (Some(t), Some(m)), None => (None, None) };
        let com_janela: HashSet<u32> = janelas().into_iter().map(|j| j.1).collect();
        let mut vistos = HashMap::with_capacity(lista.len());
        let mut fixos = HashMap::with_capacity(lista.len());
        let v = lista.into_iter().map(|p| {
            vistos.insert(p.id, (p.cpu, p.lidos, p.gravados));
            // Quem não estava na leitura anterior nasceu depois dela: tudo que gastou conta.
            let a = self.antes.get(&p.id).copied().unwrap_or_default();
            let (caminho, papel) = self.fixos.remove(&p.id).unwrap_or_else(|| {
                let c = caminho(p.id.0, &self.unidades);
                let e_do_windows = c.as_ref().is_none_or(|c| c.to_lowercase().starts_with(&self.windows));
                (c, if e_do_windows { None } else { funcao(p.id.0, &p.exe) })
            });
            let ficha = match &caminho {
                Some(c) => self.fichas.entry(c.clone()).or_insert_with(|| Arc::new(ficha(c))).clone(),
                None => self.sem_ficha.clone(),
            };
            // Sem caminho é o núcleo do Windows ou algo que ele protege: melhor não oferecer o botão Fechar.
            let do_windows = caminho.as_ref().is_none_or(|c| c.to_lowercase().starts_with(&self.windows));
            fixos.insert(p.id, (caminho, papel));
            let taxa = |agora: u64, antes: u64| agora.saturating_sub(antes) as f64 / s / 1048576.;
            Processo {
                id: p.id, exe: p.exe, do_windows, janela: com_janela.contains(&p.id.0), papel, ficha,
                uso: Consumo {
                    cpu: (p.cpu.saturating_sub(a.0) as f64 / 1e5 / s / self.nucleos).min(100.), mem_mb: p.mem as f64 / 1048576., leitura: taxa(p.lidos, a.1), gravacao: taxa(p.gravados, a.2),
                    gpu: gpus.as_ref().map(|g| g.get(&p.id.0).copied().unwrap_or(0.)), threads: p.threads, identificadores: p.identificadores,
                },
            }
        }).collect();
        (self.antes, self.fixos) = (vistos, fixos);
        (v, gpu)
    }
}

// ---------- Fechar ----------
#[derive(Debug, PartialEq)]
pub enum Fechou {
    Sim,
    /// Continua aberto: deve estar salvando ou perguntando se é para salvar.
    Esperando,
    Negado,
}

/// Pede para o programa fechar, como o X da janela, e só encerra os ajudantes dele, que nunca tiveram janela. Demora até alguns segundos.
/// `forcar` encerra tudo na hora, mesmo com uma pergunta na tela.
pub fn fechar(ids: &[Id], forcar: bool) -> Fechou {
    let (mut abertos, mut negado) = (vec![], false);
    for (pid, nasceu) in ids {
        match Aberto::novo(*pid, PROCESS_TERMINATE | PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE) {
            // Se o pid foi reaproveitado, este já é outro programa.
            Some(h) => if h.nasceu() == Some(*nasceu) { abertos.push((*pid, h)); },
            None => negado |= unsafe { GetLastError() } == ERROR_ACCESS_DENIED,
        }
    }
    if abertos.is_empty() { return if negado { Fechou::Negado } else { Fechou::Sim }; }
    let vivo = |h: &Aberto| unsafe { WaitForSingleObject(h.0, 0) } == WAIT_TIMEOUT;
    let espera = |ate: u64, pronto: &dyn Fn() -> bool| {
        let t = Instant::now();
        while t.elapsed() < Duration::from_millis(ate) { if pronto() { return true; } thread::sleep(Duration::from_millis(100)); }
        pronto()
    };
    if !forcar {
        let dele = || janelas().into_iter().filter(|j| abertos.iter().any(|a| a.0 == j.1)).collect::<Vec<_>>();
        let com_janela = dele();
        for (h, _) in &com_janela { unsafe { PostMessageW(*h as HWND, WM_CLOSE, 0, 0); } }
        if !com_janela.is_empty() {
            if !espera(4000, &|| dele().is_empty()) { return Fechou::Esperando; }
            // Quem tinha janela pode ainda estar salvando: encerrar aqui perderia o trabalho da pessoa.
            if !espera(3000, &|| !abertos.iter().any(|a| com_janela.iter().any(|j| j.1 == a.0) && vivo(&a.1))) { return Fechou::Esperando; }
        }
    }
    for (_, h) in abertos.iter().filter(|a| vivo(&a.1)) { unsafe { TerminateProcess(h.0, 1); } }
    if espera(3000, &|| !abertos.iter().any(|a| vivo(&a.1))) && !negado { Fechou::Sim } else { Fechou::Negado }
}

/// Abre uma tela das Configurações do Windows.
pub fn abrir_configuracoes(tela: &'static str) -> bool {
    unsafe { ShellExecuteW(null_mut(), texto_w("open").as_ptr(), texto_w(&format!("ms-settings:{tela}")).as_ptr(), null(), null(), SW_SHOWNORMAL) as usize > 32 }
}

// ---------- A máquina ----------
pub fn processador() -> Option<String> {
    let t = windows_registry::LOCAL_MACHINE.open(r"HARDWARE\DESCRIPTION\System\CentralProcessor\0").and_then(|k| k.get_string("ProcessorNameString")).ok()?;
    let t = t.replace("(R)", "").replace("(TM)", "").replace("(tm)", "");
    // "Intel Core i5-1235U CPU @ 1.60GHz": a velocidade de fábrica não ajuda ninguém.
    Some(t.split(" @").next()?.trim_end_matches(" CPU").split_whitespace().collect::<Vec<_>>().join(" ")).filter(|t| !t.is_empty())
}

pub fn video() -> Option<String> {
    let mut nomes: Vec<String> = vec![];
    for i in 0.. {
        let mut d: DISPLAY_DEVICEW = unsafe { zeroed() };
        d.cb = size_of::<DISPLAY_DEVICEW>() as u32;
        if unsafe { EnumDisplayDevicesW(null(), i, &mut d, 0) } == 0 { break; }
        let nome = de_w(&d.DeviceString).replace("(R)", "").replace("(TM)", "");
        if d.StateFlags & DISPLAY_DEVICE_ATTACHED_TO_DESKTOP != 0 && !nomes.contains(&nome) { nomes.push(nome); }
    }
    (!nomes.is_empty()).then(|| nomes.join(" e "))
}

pub fn ligado_ha_s() -> i64 {
    (unsafe { GetTickCount64() } / 1000) as i64
}

#[cfg(test)]
mod testes {
    use super::*;
    use std::process::Command;

    #[test]
    fn acha_este_programa_na_lista() {
        let mut l = Leitor::novo();
        let t = Instant::now();
        while t.elapsed().as_millis() < 300 { std::hint::black_box(0); }
        let (v, _) = l.ler();
        let eu = v.iter().find(|p| p.id.0 == std::process::id()).expect("não achei este processo");
        assert!(eu.uso.mem_mb > 1. && eu.uso.mem_mb < 4000. && eu.uso.cpu > 0. && eu.uso.threads > 0, "{:?}", eu.uso);
        assert_eq!(eu.exe, std::env::current_exe().unwrap().file_name().unwrap().to_string_lossy());
        assert!(!eu.do_windows, "este teste não está na pasta do Windows");
        assert!((crate::processos::segundos(eu.id.1) - lince_agente::sistema::agora()).abs() < 600);
        assert!(v.iter().any(|p| p.do_windows));
        // Reler não pode perder o que já se sabia.
        assert_eq!(l.ler().0.iter().filter(|p| p.id.0 == std::process::id() && !p.do_windows).count(), 1);
    }

    #[test]
    fn fecha_so_o_processo_certo() {
        let mut filho = Command::new("cmd").args(["/c", "ping -n 60 127.0.0.1 > nul"]).spawn().unwrap();
        thread::sleep(Duration::from_millis(500));
        let id = listar().into_iter().find(|p| p.id.0 == filho.id()).unwrap().id;
        // Mesmo pid, outro nascimento: não toca.
        assert_eq!(fechar(&[(id.0, id.1 + 1)], true), Fechou::Sim);
        assert!(filho.try_wait().unwrap().is_none());
        assert_eq!(fechar(&[id], false), Fechou::Sim);
        assert!(filho.try_wait().unwrap().is_some());
    }

    #[test]
    fn nao_encerra_quem_ainda_salva_sem_janela() {
        // Fecha a janela na hora e continua trabalhando.
        let script = "Add-Type -A System.Windows.Forms; $f = New-Object Windows.Forms.Form; $f.Text = 'Lince teste'; [void]$f.ShowDialog(); Start-Sleep 60";
        let mut filho = Command::new("powershell").args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", script]).spawn().unwrap();
        let t = Instant::now();
        while !janelas().iter().any(|j| j.1 == filho.id()) && t.elapsed().as_secs() < 30 { thread::sleep(Duration::from_millis(200)); }
        let id = listar().into_iter().find(|p| p.id.0 == filho.id()).unwrap().id;
        let (r, vivo) = (fechar(&[id], false), filho.try_wait().unwrap().is_none());
        let forcado = fechar(&[id], true);
        let _ = filho.kill();
        assert_eq!((r, vivo, forcado), (Fechou::Esperando, true, Fechou::Sim));
    }

    #[test]
    fn le_a_ficha_de_um_programa_do_windows() {
        let c = std::env::var("SystemRoot").unwrap() + r"\explorer.exe";
        let f = ficha(&c);
        assert!(f.descricao.is_some() || f.icone.is_some());
        assert!(ficha(r"C:\nao-existe.exe").icone.is_none());
        assert!(ligado_ha_s() >= 0 && !unidades().is_empty());
    }
}
