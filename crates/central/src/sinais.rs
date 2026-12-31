//! Resume o histórico de um PC em sinais com nome, para as regras compararem.
use crate::regras::{Alvo, Explicacao, Nomes, Regras, Sinais, Valor};
use lince_comum::*;
use std::collections::BTreeMap;

pub const DIAS: i64 = 7;
const CHEIO: u8 = 90;
/// "% do tempo" exige pelo menos uma hora medida.
const MINIMO: usize = 60;
const JANELA: i64 = 600;
/// Partes do Windows que juntam o uso de outros programas: apontar para elas não ajuda ninguém.
const IGNORAR: [&str; 5] = ["memory compression", "svchost.exe", "system", "registry", "secure system"];
pub fn do_windows(programa: &str) -> bool {
    IGNORAR.contains(&programa.to_lowercase().as_str())
}

/// Tudo em ordem de horário.
#[derive(Default)]
pub struct Historico {
    pub usos: Vec<Uso>,
    pub programas: Vec<(i64, Vec<lince_comum::Programa>)>,
    pub eventos: Vec<Evento>,
    pub saude: Option<Saude>,
}

/// Uma falha na linha do tempo.
#[derive(Debug, Clone, PartialEq)]
pub struct Ocorrencia {
    pub t: i64,
    /// Queda e tela azul só são registradas ao religar: `t` é a última medição antes disso.
    pub aproximado: bool,
    pub explicacao: Explicacao,
}

fn num(v: impl TryInto<i64>) -> Valor {
    Valor::Numero(v.try_into().unwrap_or(i64::MAX))
}

fn mais_comum<T: Ord>(v: impl Iterator<Item = T>) -> Option<T> {
    let mut m = BTreeMap::new();
    for x in v {
        *m.entry(x).or_insert(0) += 1;
    }
    m.into_iter().max_by_key(|x| x.1).map(|x| x.0)
}

fn lider(lista: &[lince_comum::Programa], peso: fn(&lince_comum::Programa) -> u32) -> Option<&str> {
    lista.iter().filter(|p| peso(p) > 0 && !do_windows(&p.nome)).max_by_key(|p| peso(p)).map(|p| p.nome.as_str())
}
fn por_memoria(p: &lince_comum::Programa) -> u32 { p.mem_mb }
fn por_cpu(p: &lince_comum::Programa) -> u32 { p.cpu.unwrap_or(0).into() }

/// Itens com horário em `de..=ate`, de uma lista em ordem.
fn entre<T>(v: &[T], hora: fn(&T) -> i64, de: i64, ate: i64) -> &[T] {
    let a = v.partition_point(|x| hora(x) < de);
    let b = v.partition_point(|x| hora(x) <= ate);
    &v[a..b.max(a)]
}

struct Contexto<'a> { t: i64, memoria: Option<u8>, processador: Option<u8>, disco: Option<u8>, quem: Option<&'a str> }

impl Historico {
    /// Como estava o PC nos 10 minutos até a falha. Queda e tela azul são registradas ao religar, então vale a última medição antes disso.
    fn contexto(&self, e: &Evento) -> Contexto<'_> {
        let mut t = e.t;
        if matches!(e.falha, Falha::Queda | Falha::TelaAzul) {
            t = self.usos[..self.usos.partition_point(|u| u.t < e.t)].last().map_or(e.t, |u| u.t);
        }
        let usos = entre(&self.usos, |u| u.t, t - JANELA, t);
        let pico = |f: fn(&Uso) -> Option<u8>| usos.iter().filter_map(f).max();
        let quem = entre(&self.programas, |p| p.0, t - JANELA, t).last().and_then(|p| lider(&p.1, por_memoria));
        Contexto { t, memoria: pico(|u| u.mem), processador: pico(|u| u.cpu), disco: pico(|u| u.disco), quem }
    }

    /// Junta os registros de uma mesma tela azul e descarta horários impossíveis.
    pub fn arrumar(&mut self, agora: i64) {
        self.usos.retain(|u| u.t <= agora + 3600);
        self.programas.retain(|p| p.0 <= agora + 3600);
        self.eventos.retain(|e| e.t <= agora + 3600);
        for e in &mut self.eventos {
            if e.falha == Falha::Queda && e.codigo.is_some() {
                e.falha = Falha::TelaAzul;
            }
        }
        let azuis: Vec<_> = self.eventos.iter().filter(|e| e.falha == Falha::TelaAzul).map(|e| e.t).collect();
        let mut ultima = i64::MIN / 2;
        self.eventos.retain(|e| match e.falha {
            Falha::Queda => !azuis.iter().any(|t| (t - e.t).abs() <= JANELA),
            Falha::TelaAzul => {
                let nova = e.t - ultima > JANELA;
                if nova { ultima = e.t; }
                nova
            }
            _ => true,
        });
    }
}

/// Recurso acima de 90%: parte do tempo, hora do dia em que mais acontece e quem estava na frente.
fn aperto(h: &Historico, desde: i64, fuso: i64, campo: fn(&Uso) -> Option<u8>, peso: fn(&lince_comum::Programa) -> u32) -> Option<(i64, Option<String>, Option<String>)> {
    let medidos: Vec<_> = h.usos.iter().filter(|u| u.t >= desde).filter_map(|u| Some((u.t, campo(u)?))).collect();
    if medidos.len() < MINIMO {
        return None;
    }
    let cheios: Vec<i64> = medidos.iter().filter(|x| x.1 > CHEIO).map(|x| x.0).collect();
    let hora = mais_comum(cheios.iter().map(|t| (t + fuso).rem_euclid(86400) / 3600)).map(|h| format!("por volta das {h}h"));
    let quem = mais_comum(h.programas.iter().filter(|p| !entre(&cheios, |t| *t, p.0 - 299, p.0).is_empty()).filter_map(|p| lider(&p.1, peso)));
    Some(((100 * cheios.len() / medidos.len()) as i64, hora, quem.map(str::to_owned)))
}

/// Erros que o próprio hardware corrigiu: comuns e quase sempre inofensivos.
fn corrigido(e: &Evento) -> bool {
    e.falha == Falha::Hardware && matches!(e.codigo.as_deref(), Some("WHEA/17" | "WHEA/19" | "WHEA/47"))
}

/// Dois discos do mesmo modelo são dois alvos.
pub fn nome_do_disco(discos: &[Disco], i: usize) -> String {
    let nome = &discos[i].nome;
    match discos[..i].iter().filter(|o| o.nome == *nome).count() { 0 => nome.clone(), n => format!("{nome} ({})", n + 1) }
}

/// Os sinais do PC e de cada disco, volume e programa. `fuso` em segundos.
pub fn resumir(h: &Historico, agora: i64, fuso: i64, nomes: &Nomes) -> Vec<(Alvo, String, Sinais)> {
    let desde = agora - DIAS * 86400;
    let mut pc = Sinais::new();
    let mut saida = vec![];

    type Campo = fn(&Uso) -> Option<u8>;
    type Peso = fn(&lince_comum::Programa) -> u32;
    let recursos: [(Campo, Peso, [&'static str; 3]); 3] = [
        (|u| u.mem, por_memoria, ["memoria_cheia_pct", "memoria_hora", "memoria_programa"]),
        (|u| u.disco, por_cpu, ["disco_ocupado_pct", "disco_hora", ""]), // o agente não mede disco por programa
        (|u| u.cpu, por_cpu, ["processador_alto_pct", "processador_hora", "processador_programa"]),
    ];
    for (campo, peso, [pct, hora, quem]) in recursos {
        if let Some((p, h, q)) = aperto(h, desde, fuso, campo, peso) {
            pc.insert(pct, num(p));
            pc.extend(h.map(|h| (hora, Valor::Texto(h))));
            pc.extend(q.filter(|_| !quem.is_empty()).map(|q| (quem, Valor::Texto(nomes.programa(&q)))));
        }
    }

    let eventos: Vec<_> = h.eventos.iter().filter(|e| e.t >= desde).collect();
    let conta = |f: &dyn Fn(&Evento) -> bool| num(eventos.iter().filter(|e| f(e)).count());
    let codigo = |f: &dyn Fn(&Evento) -> bool| eventos.iter().rev().filter(|e| f(e)).find_map(|e| e.codigo.clone());
    pc.insert("minutos_medidos", num(h.usos.iter().filter(|u| u.t >= desde).count()));
    // Sem contato nenhum, zero falhas seria mentira.
    if h.saude.is_some() || !h.usos.is_empty() {
        let grave = |e: &Evento| e.falha == Falha::Hardware && !corrigido(e);
        let botao = |e: &Evento| e.falha == Falha::Queda && e.botao == Some(true);
        pc.insert("memoria_esgotada", conta(&|e| e.falha == Falha::MemoriaEsgotada));
        pc.insert("erros_disco", conta(&|e| e.falha == Falha::ErroDeDisco));
        pc.insert("telas_azuis", conta(&|e| e.falha == Falha::TelaAzul));
        pc.insert("erros_hardware", conta(&grave));
        pc.insert("erros_hardware_corrigidos", conta(&corrigido));
        pc.insert("video_reiniciou", conta(&|e| e.falha == Falha::VideoReiniciou));
        pc.insert("quedas", conta(&|e| e.falha == Falha::Queda));
        pc.insert("quedas_com_botao", conta(&botao));
        pc.insert("quedas_sem_botao", conta(&|e| e.falha == Falha::Queda && !botao(e)));
        pc.extend(codigo(&|e| e.falha == Falha::ErroDeDisco).map(|c| ("erros_disco_codigo", Valor::Texto(c))));
        pc.extend(codigo(&grave).map(|c| ("erros_hardware_codigo", Valor::Texto(c))));
        if let Some(e) = eventos.iter().rev().find(|e| e.falha == Falha::MemoriaEsgotada && !e.programas.is_empty()) {
            pc.insert("memoria_esgotada_quem", Valor::Texto(lista(&e.programas, nomes)));
        }
        if let Some(c) = codigo(&|e| e.falha == Falha::TelaAzul) {
            tela_azul(&mut pc, nomes, &c, ["tela_azul_nome", "tela_azul_suspeito"]);
            pc.insert("tela_azul_codigo", Valor::Texto(c));
        }
    }

    // Travamentos por programa.
    let mut grupos: BTreeMap<String, Vec<&Evento>> = BTreeMap::new();
    for e in eventos.iter().filter(|e| matches!(e.falha, Falha::ParouDeResponder | Falha::FechouComErro)) {
        if let Some(p) = e.programas.first().filter(|p| !p.is_empty()) {
            grupos.entry(nomes.programa(p)).or_default().push(e);
        }
    }
    for (nome, v) in grupos {
        let medidos: Vec<u8> = v.iter().filter_map(|e| h.contexto(e).memoria).collect();
        let mut s = Sinais::from([("programa_nome", Valor::Texto(nome.clone())), ("programa_falhas", num(v.len()))]);
        if !medidos.is_empty() {
            s.insert("programa_memoria_cheia_pct", num(100 * medidos.iter().filter(|m| **m > CHEIO).count() / medidos.len()));
        }
        s.extend(mais_comum(v.iter().filter_map(|e| e.modulo.clone())).map(|m| ("programa_modulo", Valor::Texto(m))));
        saida.push((Alvo::Programa, nome, s));
    }

    if let Some(x) = &h.saude {
        let pentes: u32 = x.pentes.iter().map(|p| p.mb).sum();
        // Os pentes dão o tamanho comprado; o total do Windows desconta o que o vídeo reserva.
        if let Some(mb) = Some(pentes).filter(|p| *p > 0).or(x.mem_mb) {
            pc.insert("memoria_gb", num((mb + 512) / 1024));
        }
        pc.extend(x.pentes.iter().find_map(|p| p.padrao.clone()).map(|p| ("memoria_padrao", Valor::Texto(p))));
        if let Some(n) = x.encaixes.filter(|_| pentes > 0) {
            pc.insert("encaixes_livres", num(n.saturating_sub(x.pentes.len() as u32)));
        }
        pc.extend(x.discos.iter().find(|d| d.windows == Some(true)).and_then(|d| d.ssd).map(|ssd| ("windows_em_hd", Valor::SimNao(!ssd))));
        if let Some(v) = &x.inicia {
            pc.insert("inicia_com_windows", num(v.len()));
            let mais = if v.len() > 6 { " e outros" } else { "" };
            pc.insert("inicia_lista", Valor::Texto(v.iter().take(6).map(|n| nomes.programa(n)).collect::<Vec<_>>().join(", ") + mais));
        }
        // Leitura velha não diz há quanto tempo está ligado agora.
        if x.t >= agora - 86400 {
            pc.insert("ligado_dias", num(x.ligado_ha_s / 86400));
        }
        if !x.baterias.is_empty() {
            pc.insert("tem_bateria", Valor::SimNao(true));
        }
        pc.extend(x.baterias.iter().filter_map(|b| Some(100 * u64::from(b.atual?) / u64::from(b.de_fabrica.filter(|f| *f > 0)?))).min().map(|p| ("bateria_pct", num(p))));
        for (i, d) in x.discos.iter().enumerate() {
            let nome = nome_do_disco(&x.discos, i);
            let mut s = Sinais::from([("disco_nome", Valor::Texto(nome.clone()))]);
            s.extend(d.situacao.map(|x| ("disco_gravidade", num(match x { Situacao::Saudavel => 0, Situacao::Alerta => 1, Situacao::Falha => 2 }))));
            s.extend(d.situacao.map(|x| ("disco_situacao", Valor::Texto(match x { Situacao::Saudavel => "saudavel", Situacao::Alerta => "alerta", Situacao::Falha => "falha" }.into()))));
            s.extend(d.desgaste.map(|x| ("disco_desgaste", num(x))));
            s.extend(d.temperatura.map(|x| ("disco_temperatura", num(x))));
            s.extend(d.ssd.map(|x| ("disco_ssd", Valor::SimNao(x))));
            saida.push((Alvo::Disco, nome, s));
        }
        for v in x.volumes.iter().filter(|v| v.total_gb > 0) {
            let letra = v.letra.to_string();
            let s = Sinais::from([("espaco_letra", Valor::Texto(letra.clone())), ("espaco_livre_gb", num(v.livre_gb)),
                ("espaco_livre_pct", num(100 * u64::from(v.livre_gb) / u64::from(v.total_gb)))]);
            saida.push((Alvo::Volume, letra, s));
        }
    }
    saida.insert(0, (Alvo::Pc, String::new(), pc));
    saida
}

/// Uma coluna por hora em 7 dias de calendário, até hoje.
pub fn faixa(h: &Historico, agora: i64, fuso: i64) -> Vec<[Option<u8>; 3]> {
    let comeco = (agora + fuso).div_euclid(86400) * 86400 - (DIAS - 1) * 86400 - fuso;
    let mut soma = vec![[(0u32, 0u32); 3]; DIAS as usize * 24];
    for u in &h.usos {
        let Some(hora) = usize::try_from((u.t - comeco).div_euclid(3600)).ok().and_then(|i| soma.get_mut(i)) else { continue };
        for (s, v) in hora.iter_mut().zip([u.mem, u.disco, u.cpu]) {
            if let Some(v) = v {
                *s = (s.0 + u32::from(v), s.1 + 1);
            }
        }
    }
    soma.into_iter().map(|hora| hora.map(|(s, n)| (n > 0).then(|| (s / n) as u8))).collect()
}

fn lista(programas: &[String], nomes: &Nomes) -> String {
    programas.iter().take(3).map(|p| nomes.programa(p)).collect::<Vec<_>>().join(", ")
}

fn tela_azul(s: &mut Sinais, nomes: &Nomes, codigo: &str, [nome, suspeito]: [&'static str; 2]) {
    if let Some(t) = nomes.telas_azuis.get(&codigo.to_lowercase()) {
        s.insert(nome, Valor::Texto(t.nome.clone()));
        s.insert(suspeito, Valor::Texto(t.suspeito.clone()));
    }
}

/// Linha do tempo, da falha mais recente à mais antiga.
pub fn ocorrencias(h: &Historico, regras: &Regras) -> Vec<Ocorrencia> {
    let nomes = &regras.nomes;
    let mut v: Vec<_> = h.eventos.iter().filter(|e| !corrigido(e)).filter_map(|e| {
        let c = h.contexto(e);
        let texto = |t: &str| Valor::Texto(t.to_owned());
        let mut s = Sinais::from([("evento_tipo", texto(match e.falha {
            Falha::ParouDeResponder | Falha::FechouComErro => "programa",
            Falha::MemoriaEsgotada => "memoria_esgotada",
            Falha::TelaAzul => "tela_azul",
            Falha::Hardware => "hardware",
            Falha::VideoReiniciou => "video",
            Falha::ErroDeDisco => "disco",
            Falha::Queda => "queda",
        }))]);
        s.insert("evento_verbo", texto(if e.falha == Falha::ParouDeResponder { "parou de responder" } else { "fechou com erro" }));
        if !e.programas.is_empty() {
            s.insert("evento_programa", Valor::Texto(lista(&e.programas, nomes)));
        } else if matches!(e.falha, Falha::ParouDeResponder | Falha::FechouComErro) {
            s.insert("evento_programa", texto("Um programa"));
        }
        if let Some(c) = &e.codigo {
            s.insert("evento_codigo", texto(c));
            if e.falha == Falha::TelaAzul {
                tela_azul(&mut s, nomes, c, ["evento_tela_nome", "evento_tela_suspeito"]);
            }
        }
        s.extend(e.modulo.as_deref().map(|m| ("evento_modulo", texto(m))));
        s.extend(e.botao.map(|b| ("evento_botao", Valor::SimNao(b))));
        s.extend(c.memoria.map(|x| ("evento_memoria", num(x))));
        s.extend(c.processador.map(|x| ("evento_processador", num(x))));
        s.extend(c.disco.map(|x| ("evento_disco", num(x))));
        s.extend(c.quem.map(|x| ("evento_quem", Valor::Texto(nomes.programa(x)))));
        Some(Ocorrencia { t: c.t, aproximado: c.t != e.t, explicacao: regras.explicar(&s)? })
    }).collect();
    v.sort_by_key(|o| std::cmp::Reverse(o.t));
    v
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::regras::{Confianca, Problema};

    const AGORA: i64 = 1_798_632_000; // 2026-12-30 12:00 UTC

    fn usos(min_atras: std::ops::Range<i64>, mem: u8) -> Vec<Uso> {
        min_atras.rev().map(|m| Uso { t: AGORA - m * 60, mem: Some(mem), cpu: Some(10), disco: Some(5) }).collect()
    }
    fn ev(min_atras: i64, falha: Falha, programa: &str) -> Evento {
        Evento { t: AGORA - min_atras * 60, falha, programas: if programa.is_empty() { vec![] } else { vec![programa.into()] }, codigo: None, modulo: None, botao: None }
    }
    fn saude(gb: u32) -> Saude {
        Saude { t: AGORA, mem_mb: Some(gb * 1024 - 300), ..Default::default() }
    }
    fn problemas(mut h: Historico) -> Vec<Problema> {
        let r = Regras::embutidas().unwrap();
        h.arrumar(AGORA);
        r.problemas(&resumir(&h, AGORA, -3 * 3600, &r.nomes))
    }
    fn linha(mut h: Historico) -> Vec<Ocorrencia> {
        h.arrumar(AGORA);
        ocorrencias(&h, &Regras::embutidas().unwrap())
    }
    fn ids(v: &[Problema]) -> Vec<&str> {
        v.iter().map(|p| p.regra.as_str()).collect()
    }

    #[test]
    fn notebook_de_8_gb_sem_memoria() {
        let programas = vec![(AGORA - 120, vec![
            Programa { nome: "Memory Compression".into(), mem_mb: 3000, cpu: None },
            Programa { nome: "chrome.exe".into(), mem_mb: 2000, cpu: Some(4) },
            Programa { nome: "EXCEL.EXE".into(), mem_mb: 500, cpu: Some(9) },
        ])];
        let v = problemas(Historico { usos: usos(0..90, 96), programas, saude: Some(saude(8)), ..Default::default() });
        assert_eq!(ids(&v), ["falta-memoria"]);
        assert!(v[0].porque.contains("100% do tempo") && v[0].porque.contains("8 GB"), "{}", v[0].porque);
        assert!(v[0].faca.as_ref().unwrap().contains("começando por: Chrome"));
        assert!(v[0].simples.contains("por volta das 8h") || v[0].simples.contains("por volta das 7h"), "{}", v[0].simples);
    }

    #[test]
    fn pc_recem_instalado_ainda_nao_tem_porcentagem() {
        assert!(problemas(Historico { usos: usos(0..59, 99), saude: Some(saude(8)), ..Default::default() }).is_empty());
    }

    #[test]
    fn travamento_com_memoria_cheia_livre_e_sem_medicao() {
        let tres = |inicio: i64| (0..3).map(|i| ev(inicio - i, Falha::ParouDeResponder, "EXCEL.EXE")).collect::<Vec<_>>();
        let h = |mem, inicio| Historico { usos: usos(0..40, mem), eventos: tres(inicio), ..Default::default() };
        assert_eq!(ids(&problemas(h(97, 20))), ["programa-trava-por-memoria"]);
        assert_eq!(ids(&problemas(h(40, 20))), ["programa-trava"]);
        // Travou horas antes da primeira medição.
        let v = problemas(h(40, 600));
        assert_eq!((ids(&v), v[0].confianca), (vec!["programa-trava-sem-medicao"], Confianca::SemCausaClara));
        assert_eq!(linha(h(40, 600))[0].explicacao.confianca, Confianca::SemCausaClara);
        // Mais de 7 dias: só na linha do tempo.
        assert!(problemas(h(40, 8 * 1440)).is_empty());
        assert_eq!(linha(h(40, 8 * 1440)).len(), 3);
    }

    #[test]
    fn queda_usa_a_ultima_medicao_antes_de_religar() {
        // Congelou há 100 min com a memória cheia; religou há 60 min e voltou a medir com ela livre.
        let mut u = usos(100..130, 98);
        u.extend(usos(0..58, 30));
        let h = || Historico { usos: u.clone(), eventos: vec![ev(60, Falha::Queda, "")], ..Default::default() };
        let l = linha(h());
        assert_eq!((l[0].t, l[0].aproximado), (AGORA - 100 * 60, true));
        assert_eq!(l[0].explicacao.titulo, "O PC apagou com a memória cheia");
assert_eq!(ids(&problemas(h())), ["queda-energia"]);
    }

    #[test]
    fn tela_azul_com_dois_registros_conta_uma_vez() {
        let azul = Evento { codigo: Some("0x0000009F".into()), ..ev(60, Falha::TelaAzul, "") };
        let queda = Evento { codigo: Some("0x0000009f".into()), ..ev(61, Falha::Queda, "") };
        let h = || Historico { usos: usos(0..10, 30), eventos: vec![queda.clone(), azul.clone()], ..Default::default() };
        let v = problemas(h());
        assert_eq!(ids(&v), ["tela-azul"]);
        assert!(v[0].simples.contains("1 vez ") && v[0].porque.contains("DRIVER_POWER_STATE_FAILURE"), "{v:?}");
        assert_eq!(linha(h()).len(), 1);
    }

    #[test]
    fn notebook_e_botao_mudam_a_explicacao_da_queda() {
        let com_bateria = Saude { baterias: vec![Bateria { de_fabrica: Some(50000), atual: Some(40000) }], ..saude(16) };
        let queda = |botao| Evento { botao, ..ev(60, Falha::Queda, "") };
        let caso = |s: Saude, b| ids(&problemas(Historico { saude: Some(s), eventos: vec![queda(b)], ..Default::default() })).join(",");
        assert_eq!(caso(com_bateria.clone(), Some(false)), "queda-notebook");
        assert_eq!(caso(saude(16), Some(false)), "queda-energia");
        assert_eq!(caso(com_bateria, Some(true)), "congelou-ate-segurar-o-botao");
    }

    #[test]
    fn hardware_corrigido_nao_assusta_nem_enche_a_linha_do_tempo() {
        let w = |n, c: &str| (0..n).map(|i| Evento { codigo: Some(c.into()), ..ev(60 + i, Falha::Hardware, "") }).rev().collect::<Vec<_>>();
        let h = |e| Historico { saude: Some(saude(16)), eventos: e, ..Default::default() };
        assert!(problemas(h(w(9, "WHEA/17"))).is_empty());
        assert_eq!(ids(&problemas(h(w(50, "WHEA/17")))), ["hardware-corrigindo-erros"]);
        assert!(linha(h(w(50, "WHEA/17"))).is_empty());
        assert_eq!(ids(&problemas(h(w(1, "WHEA/18")))), ["defeito-de-hardware"]);
    }

    #[test]
    fn discos_e_volumes_cada_um_no_seu() {
        let d = |nome: &str, situacao, desgaste| Disco { nome: nome.into(), ssd: Some(true), situacao, desgaste, temperatura: None, windows: Some(nome == "A") };
        let s = Saude { discos: vec![d("A", Some(Situacao::Saudavel), Some(85)), d("B", Some(Situacao::Falha), Some(85)), d("C", None, None)],
            volumes: vec![Volume { letra: 'C', total_gb: 200, livre_gb: 19 }, Volume { letra: 'D', total_gb: 0, livre_gb: 0 }], ..saude(16) };
        let v = problemas(Historico { saude: Some(s), ..Default::default() });
        let r: Vec<_> = v.iter().map(|p| (p.regra.as_str(), p.alvo.as_str())).collect();
        assert_eq!(r, [("disco-com-defeito", "B"), ("pouco-espaco", "C"), ("disco-gasto", "A")]);
    }

    #[test]
    fn faixa_segue_o_fuso_e_deixa_vazio_o_que_nao_mediu() {
        let h = Historico { usos: usos(0..1, 50), ..Default::default() };
        // 12:00 UTC é 9:00 no Brasil, no sétimo dia.
        let f = faixa(&h, AGORA, -3 * 3600);
        assert_eq!((f.len(), f[6 * 24 + 9], f[6 * 24 + 12]), (168, [Some(50), Some(5), Some(10)], [None; 3]));
    }

    #[test]
    fn relogio_no_futuro_e_nome_estranho_nao_atrapalham() {
        let mut h = Historico { usos: usos(0..40, 40), eventos: (0..3).map(|i| ev(20 - i, Falha::FechouComErro, "a{b}[c].exe")).collect(), ..Default::default() };
        h.eventos.push(ev(-100_000, Falha::TelaAzul, ""));
        let v = problemas(h);
        assert_eq!(v.len(), 1);
        assert_eq!(v[0].titulo, "a{b}[c] trava muito");
    }
}
