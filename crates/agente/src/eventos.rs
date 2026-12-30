//! Registros de falha do Windows, só os novos desde a última leitura.
use crate::sistema::texto_w;
use destoa_comum::{Evento, Falha};
use serde::{Deserialize, Serialize};
use std::io;
use time::{format_description::well_known::Rfc3339, Duration, OffsetDateTime};
use windows_sys::Win32::{Foundation::*, System::EventLog::*};

const APLICATIVO: &str = "(Provider[@Name='Application Hang'] and EventID=1002) or (Provider[@Name='Application Error'] and EventID=1000)";
const SISTEMA: &str = "(Provider[@Name='Microsoft-Windows-WER-SystemErrorReporting'] and EventID=1001) \
    or (Provider[@Name='Microsoft-Windows-WHEA-Logger'] and (Level=1 or Level=2 or Level=3)) \
    or (Provider[@Name='Display'] and EventID=4101) \
    or (Provider[@Name='Microsoft-Windows-Resource-Exhaustion-Detector'] and EventID=2004) \
    or (Provider[@Name='Microsoft-Windows-Kernel-Power'] and EventID=41) \
    or (Provider[@Name='disk' or @Name='stornvme' or @Name='storahci'] and (Level=1 or Level=2))";

/// Hora do último evento lido em cada canal, como o Windows escreve.
#[derive(Serialize, Deserialize, Default, Clone, PartialEq, Debug)]
pub struct Posicao {
    aplicativo: Option<String>,
    sistema: Option<String>,
}

/// De onde ler: 30 dias na primeira vez. Posição no futuro (o relógio estava adiantado) volta para agora.
fn inicio(salva: Option<&str>, agora: OffsetDateTime) -> String {
    let iso = |t: OffsetDateTime| t.format(&Rfc3339).expect("data válida");
    match salva.and_then(|s| Some((s, OffsetDateTime::parse(s, &Rfc3339).ok()?))) {
        Some((s, t)) if t <= agora => s.to_owned(),
        Some(_) => iso(agora),
        None => iso(agora - Duration::days(30)),
    }
}

/// Lê os dois canais. Se um falhar, a posição dele não anda e a próxima leitura tenta de novo.
pub fn ler_novos(pos: &mut Posicao) -> Vec<Evento> {
    let agora = OffsetDateTime::now_utc();
    let mut todos = Vec::new();
    for (canal, filtro, salva) in [("Application", APLICATIVO, &mut pos.aplicativo), ("System", SISTEMA, &mut pos.sistema)] {
        let desde = inicio(salva.as_deref(), agora);
        match consultar(canal, filtro, &desde) {
            Ok(xmls) => {
                let ultimo = xmls.iter().filter_map(|x| hora(x)).max();
                todos.extend(xmls.iter().filter_map(|x| interpretar(x)));
                *salva = Some(ultimo.unwrap_or(desde));
            }
            Err(e) => eprintln!("não li os eventos de {canal}: {e}"),
        }
    }
    todos
}

fn consultar(canal: &str, filtro: &str, desde: &str) -> io::Result<Vec<String>> {
    let q = format!("*[System[({filtro}) and TimeCreated[@SystemTime > '{desde}']]]");
    let mut saida = Vec::new();
    unsafe {
        let r = EvtQuery(0, texto_w(canal).as_ptr(), texto_w(&q).as_ptr(), EvtQueryChannelPath);
        if r == 0 {
            return Err(io::Error::last_os_error());
        }
        let (mut lote, mut n) = ([0isize; 32], 0u32);
        let mut buf = vec![0u16; 4096];
        while EvtNext(r, 32, lote.as_mut_ptr(), 5000, 0, &mut n) != 0 {
            for e in &lote[..n as usize] {
                if let Some(x) = xml(*e, &mut buf) {
                    saida.push(x);
                }
                EvtClose(*e);
            }
        }
        let fim = GetLastError();
        EvtClose(r);
        if fim != ERROR_NO_MORE_ITEMS {
            return Err(io::Error::from_raw_os_error(fim as i32));
        }
    }
    Ok(saida)
}

unsafe fn xml(e: EVT_HANDLE, buf: &mut Vec<u16>) -> Option<String> {
    let (mut usado, mut props) = (0, 0);
    if EvtRender(0, e, EvtRenderEventXml, (buf.len() * 2) as u32, buf.as_mut_ptr() as _, &mut usado, &mut props) == 0 {
        if GetLastError() != ERROR_INSUFFICIENT_BUFFER {
            return None;
        }
        buf.resize(usado as usize / 2 + 1, 0);
        if EvtRender(0, e, EvtRenderEventXml, (buf.len() * 2) as u32, buf.as_mut_ptr() as _, &mut usado, &mut props) == 0 {
            return None;
        }
    }
    Some(String::from_utf16_lossy(&buf[..usado as usize / 2]).trim_end_matches('\0').to_owned())
}

fn hora(xml: &str) -> Option<String> {
    let d = roxmltree::Document::parse(xml).ok()?;
    let t = d.descendants().find(|n| n.has_tag_name_local("TimeCreated"))?;
    Some(t.attribute("SystemTime")?.to_owned())
}

trait NomeLocal {
    fn has_tag_name_local(&self, n: &str) -> bool;
}
impl NomeLocal for roxmltree::Node<'_, '_> {
    fn has_tag_name_local(&self, n: &str) -> bool {
        self.tag_name().name() == n
    }
}

fn so_arquivo(s: &str) -> String {
    s.rsplit(['\\', '/']).next().unwrap_or(s).trim().to_owned()
}

fn interpretar(xml: &str) -> Option<Evento> {
    let d = roxmltree::Document::parse(xml).ok()?;
    let achar = |n: &str| d.descendants().find(|x| x.has_tag_name_local(n));
    let origem = achar("Provider")?.attribute("Name")?;
    let id = achar("EventID")?.text()?.trim();
    let t = OffsetDateTime::parse(achar("TimeCreated")?.attribute("SystemTime")?, &Rfc3339).ok()?.unix_timestamp();
    let dados: Vec<_> = d.descendants().filter(|x| x.has_tag_name_local("Data")).collect();
    let pos = |i: usize| dados.get(i).and_then(|x| x.text()).map(str::trim).filter(|s| !s.is_empty());
    let campo = |n: &str| dados.iter().find(|x| x.attribute("Name") == Some(n)).and_then(|x| x.text()).map(str::trim);

    let mut ev = Evento { t, falha: Falha::Hardware, programas: vec![], codigo: None, modulo: None, botao: None };
    match origem {
        "Application Hang" => {
            ev.falha = Falha::ParouDeResponder;
            ev.programas.extend(pos(0).map(so_arquivo));
        }
        "Application Error" => {
            ev.falha = Falha::FechouComErro;
            ev.programas.extend(pos(0).map(so_arquivo));
            ev.modulo = pos(3).map(so_arquivo);
            ev.codigo = pos(6).map(str::to_owned);
        }
        "Microsoft-Windows-WER-SystemErrorReporting" => {
            ev.falha = Falha::TelaAzul;
            ev.codigo = pos(0).and_then(|s| s.split_whitespace().next()).map(str::to_owned);
        }
        "Display" => ev.falha = Falha::VideoReiniciou,
        "Microsoft-Windows-Resource-Exhaustion-Detector" => {
            ev.falha = Falha::MemoriaEsgotada;
            ev.programas = d.descendants().filter(|x| x.has_tag_name_local("Name")).filter_map(|x| x.text()).map(so_arquivo).filter(|s| !s.is_empty()).take(3).collect();
        }
        "Microsoft-Windows-Kernel-Power" => {
            ev.falha = Falha::Queda;
            // Código diferente de zero: a queda foi uma tela azul.
            ev.codigo = campo("BugcheckCode").filter(|c| *c != "0").and_then(|c| c.parse::<u32>().ok()).map(|c| format!("0x{c:08x}"));
            ev.botao = campo("PowerButtonTimestamp").map(|c| c != "0");
        }
        "Microsoft-Windows-WHEA-Logger" => ev.codigo = Some(format!("WHEA/{id}")),
        _ => {
            ev.falha = Falha::ErroDeDisco;
            ev.codigo = Some(format!("{origem}/{id}"));
        }
    }
    Some(ev)
}

#[cfg(test)]
mod testes {
    use super::*;

    fn ev(origem: &str, id: u32, corpo: &str) -> Evento {
        interpretar(&format!("<Event xmlns='http://schemas.microsoft.com/win/2004/08/events/event'><System><Provider Name='{origem}'/><EventID>{id}</EventID><TimeCreated SystemTime='2026-12-30T12:00:00.1234567Z'/></System>{corpo}</Event>")).unwrap()
    }

    #[test]
    fn programa_que_fechou_com_erro_sem_caminho() {
        let e = ev("Application Error", 1000, r"<EventData><Data>C:\Users\ana\EXCEL.EXE</Data><Data>16</Data><Data>x</Data><Data>C:\Windows\ntdll.dll</Data><Data>1</Data><Data>y</Data><Data>c0000005</Data></EventData>");
        assert_eq!((e.t, e.falha), (1798632000, Falha::FechouComErro));
        assert_eq!(e.programas, ["EXCEL.EXE"]);
        assert_eq!((e.modulo.as_deref(), e.codigo.as_deref()), (Some("ntdll.dll"), Some("c0000005")));
        assert!(!format!("{e:?}").contains("ana"));
    }

    #[test]
    fn tela_azul_pega_so_o_codigo() {
        let e = ev("Microsoft-Windows-WER-SystemErrorReporting", 1001, "<EventData><Data Name='param1'>0x0000009f (0x3, 0x0)</Data><Data Name='param2'>C:\\Windows\\MEMORY.DMP</Data></EventData>");
        assert_eq!((e.falha, e.codigo.as_deref()), (Falha::TelaAzul, Some("0x0000009f")));
    }

    #[test]
    fn queda_separa_botao_tela_azul_e_energia() {
        let q = |c, b| ev("Microsoft-Windows-Kernel-Power", 41, &format!("<EventData><Data Name='BugcheckCode'>{c}</Data><Data Name='PowerButtonTimestamp'>{b}</Data></EventData>"));
        assert_eq!((q(0, 0).codigo, q(0, 0).botao), (None, Some(false)));
        assert_eq!(q(0, 133).botao, Some(true));
        assert_eq!(q(159, 0).codigo.as_deref(), Some("0x0000009f"));
        assert_eq!(ev("Microsoft-Windows-Kernel-Power", 41, "").botao, None);
    }

    #[test]
    fn memoria_esgotada_disco_video_e_hardware() {
        let m = ev("Microsoft-Windows-Resource-Exhaustion-Detector", 2004, "<UserData><MemoryExhaustionInfo xmlns='x'><ProcessInfo><Process_1><Name>chrome.exe</Name></Process_1><Process_2><Name>Teams.exe</Name></Process_2></ProcessInfo></MemoryExhaustionInfo></UserData>");
        assert_eq!((m.falha, m.programas), (Falha::MemoriaEsgotada, vec!["chrome.exe".to_owned(), "Teams.exe".to_owned()]));
        assert_eq!(ev("stornvme", 11, "").codigo.as_deref(), Some("stornvme/11"));
        assert_eq!(ev("disk", 7, "").falha, Falha::ErroDeDisco);
        assert_eq!(ev("Display", 4101, "").falha, Falha::VideoReiniciou);
        assert_eq!(ev("Microsoft-Windows-WHEA-Logger", 18, "").falha, Falha::Hardware);
    }

    #[test]
    fn posicao_no_futuro_volta_para_agora() {
        let agora = OffsetDateTime::parse("2026-12-30T12:00:00Z", &Rfc3339).unwrap();
        assert_eq!(inicio(Some("2027-05-01T00:00:00Z"), agora), "2026-12-30T12:00:00Z");
        assert_eq!(inicio(Some("2026-12-30T11:59:59.1234567Z"), agora), "2026-12-30T11:59:59.1234567Z");
        assert_eq!(inicio(None, agora), "2026-11-30T12:00:00Z");
    }

    #[test]
    fn segunda_leitura_nao_repete() {
        let mut p = Posicao::default();
        ler_novos(&mut p);
        assert!(p.aplicativo.is_some() && p.sistema.is_some(), "não leu os canais: {p:?}");
        assert!(ler_novos(&mut p).is_empty());
    }

    #[test]
    fn canal_ilegivel_da_erro() {
        assert!(consultar("Canal-Que-Nao-Existe", "EventID=1", "2026-01-01T00:00:00Z").is_err());
    }
}
