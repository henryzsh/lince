//! Um escritório inventado, com 13 PCs, para testar as telas e tirar imagens. Nenhuma dessas máquinas existe.
use crate::{agora, Central};
use destoa_comum::*;
use std::io;

#[derive(Default, Clone, Copy)]
struct Tipo {
    nome: &'static str,
    gb: u32,
    /// Médias típicas de memória, disco e processador.
    uso: [i64; 3],
    programa: &'static str,
    hd: bool,
    notebook: bool,
    travas: usize,
    livre_pct: u32,
    inicia: usize,
    dias_ligado: u64,
    /// Horas sem contato.
    parado: i64,
    situacao: Option<Situacao>,
    falha: Option<(Falha, usize, Option<&'static str>)>,
    /// Só os últimos minutos medidos: acabou de ser instalado.
    novo: bool,
}

const COMUM: Tipo = Tipo { nome: "", gb: 16, uso: [55, 20, 20], programa: "chrome.exe", hd: false, notebook: true, travas: 0, livre_pct: 45, inicia: 5,
    dias_ligado: 1, parado: 0, situacao: Some(Situacao::Saudavel), falha: None, novo: false };

const PCS: [Tipo; 13] = [
    Tipo { nome: "FINANCEIRO-01", gb: 8, uso: [93, 40, 25], programa: "EXCEL.EXE", travas: 6, ..COMUM },
    Tipo { nome: "FINANCEIRO-02", situacao: Some(Situacao::Alerta), falha: Some((Falha::ErroDeDisco, 14, Some("disk/7"))), notebook: false, ..COMUM },
    Tipo { nome: "RECEPCAO", gb: 4, uso: [94, 93, 45], hd: true, notebook: false, travas: 9, ..COMUM },
    Tipo { nome: "VENDAS-01", gb: 8, uso: [92, 35, 30], inicia: 11, ..COMUM },
    Tipo { nome: "VENDAS-02", ..COMUM },
    Tipo { nome: "VENDAS-03", uso: [58, 18, 93], programa: "atualizador.exe", ..COMUM },
    Tipo { nome: "ESTOQUE", gb: 8, uso: [65, 60, 25], programa: "sistema-estoque.exe", hd: true, notebook: false, ..COMUM },
    Tipo { nome: "DIRETORIA", dias_ligado: 23, programa: "OUTLOOK.EXE", ..COMUM },
    Tipo { nome: "RH", gb: 8, uso: [68, 25, 20], programa: "WINWORD.EXE", travas: 5, ..COMUM },
    Tipo { nome: "PROJETOS-01", gb: 32, uso: [62, 25, 40], programa: "acad.exe", notebook: false, falha: Some((Falha::TelaAzul, 2, Some("0x00000116"))), ..COMUM },
    Tipo { nome: "PROJETOS-02", gb: 32, uso: [57, 22, 35], programa: "acad.exe", notebook: false, livre_pct: 7, ..COMUM },
    Tipo { nome: "REUNIAO", gb: 8, uso: [45, 12, 10], programa: "ms-teams.exe", parado: 51, falha: Some((Falha::Queda, 1, None)), ..COMUM },
    Tipo { nome: "SUPORTE", novo: true, ..COMUM },
];

/// Números que parecem ao acaso, mas saem iguais toda vez.
struct Dado(u64);
impl Dado {
    fn ate(&mut self, n: i64) -> i64 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        ((self.0 >> 33) % n as u64) as i64
    }
}

/// Enche uma central vazia. Os horários terminam agora, no fuso dado em segundos.
pub fn encher(c: &Central, fuso: i64) -> io::Result<()> {
    let agora = agora();
    let mut dado = Dado(13);
    for (i, p) in PCS.iter().enumerate() {
        let pc = contato(c, i as u8 + 1, p.nome)?;
        c.aprovar(pc).map_err(crate::erro)?;
        let mut texto = Vec::new();
        for r in registros(p, agora, fuso, &mut dado) {
            serde_json::to_writer(&mut texto, &r)?;
            texto.push(b'\n');
        }
        c.guardar(pc, &Lote { dia: "2000-01-01".into(), de: 0 }, &texto)?;
        c.banco().execute("UPDATE pcs SET visto = ? WHERE id = ?", [agora - p.parado * 3600, pc]).map_err(crate::erro)?;
    }
    contato(c, 99, "NOTEBOOK-NOVO")?;
    Ok(())
}

fn contato(c: &Central, n: u8, nome: &str) -> io::Result<i64> {
    // Espalha o número para os códigos dos PCs não saírem todos parecidos.
    let chave: Vec<u8> = (1..=32u8).map(|i| n.wrapping_mul(37).wrapping_add(i.wrapping_mul(n | 1)).rotate_left(u32::from(i % 8))).collect();
    Ok(c.contato(&chave, nome).map_err(crate::erro)?.ok_or_else(|| crate::erro("a central de exemplo precisa estar vazia"))?.0)
}

fn registros(p: &Tipo, agora: i64, fuso: i64, dado: &mut Dado) -> Vec<Registro> {
    let mut v = vec![];
    let fim = agora - p.parado * 3600;
    let comeco = if p.novo { fim - 12 * 60 } else { agora - 7 * 86400 + 600 };
    let mut pico = vec![];
    for (n, t) in (comeco..=fim).step_by(60).enumerate() {
        let local = t + fuso;
        let (hora, dia) = (local.rem_euclid(86400) / 3600, (local.div_euclid(86400) + 4).rem_euclid(7)); // 0 = domingo
        let expediente = (1..=5).contains(&dia) && (8..18).contains(&hora);
        if !expediente && t < fim - 600 && !p.novo {
            continue;
        }
        let cheio = matches!(hora, 10 | 11 | 14 | 15 | 16);
        if cheio {
            pico.push(t);
        }
        let mut valor = |base: i64| Some((base + if cheio { 3 } else { -14 } + dado.ate(9) - 4).clamp(2, 100) as u8);
        v.push(Registro::Uso(Uso { t, mem: valor(p.uso[0]), disco: valor(p.uso[1]), cpu: valor(p.uso[2]) }));
        if n % 5 == 0 {
            let cpu = |x: i64| Some((x / 2) as u8);
            v.push(Registro::Programas { t, lista: vec![
                Programa { nome: p.programa.into(), mem_mb: p.gb * 300, cpu: cpu(p.uso[2]) },
                Programa { nome: "svchost.exe".into(), mem_mb: 700, cpu: cpu(4) },
                Programa { nome: "MsMpEng.exe".into(), mem_mb: 240, cpu: cpu(6) },
            ] });
        }
    }
    let quantas = p.falha.map_or(0, |f| f.1);
    for i in 0..p.travas + quantas {
        let t = if pico.is_empty() { fim } else { pico[dado.ate(pico.len() as i64) as usize] };
        let (falha, codigo) = match p.falha {
            Some((f, _, c)) if i >= p.travas => (f, c),
            _ => (if i % 3 == 2 { Falha::FechouComErro } else { Falha::ParouDeResponder }, None),
        };
        let do_programa = matches!(falha, Falha::FechouComErro | Falha::ParouDeResponder);
        v.push(Registro::Evento(Evento {
            t: t + 7, falha, codigo: codigo.map(str::to_owned), modulo: None, botao: (falha == Falha::Queda).then_some(false),
            programas: if do_programa { vec![p.programa.into()] } else { vec![] },
        }));
    }
    let total = if p.hd { 931 } else { 476 };
    v.push(Registro::Saude(Saude {
        t: fim,
        ligado_ha_s: p.dias_ligado * 86400 + 5000,
        mem_mb: Some(p.gb * 1024 - 200),
        pentes: vec![Pente { mb: p.gb * 1024, padrao: Some("DDR4".into()) }],
        encaixes: Some(2),
        discos: vec![Disco { nome: if p.hd { "Disco de 1 TB" } else { "Disco de 480 GB" }.into(), ssd: Some(!p.hd), situacao: p.situacao, desgaste: (!p.hd).then_some(4), temperatura: Some(36), windows: Some(true) }],
        volumes: vec![Volume { letra: 'C', total_gb: total, livre_gb: total * p.livre_pct / 100 + 1 }],
        baterias: if p.notebook { vec![Bateria { de_fabrica: Some(50_000), atual: Some(41_000) }] } else { vec![] },
        inicia: Some((1..=p.inicia).map(|i| format!("Programa {i}")).collect()),
    }));
    v
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn cada_pc_inventado_da_o_diagnostico_esperado() {
        let c = Central::abrir(std::path::Path::new(":memory:")).unwrap();
        encher(&c, -3 * 3600).unwrap();
        let pcs = c.pcs().unwrap();
        assert_eq!((pcs.len(), pcs.iter().filter(|p| p.aprovado).count()), (14, 13));
        let regras = |nome: &str| {
            let id = pcs.iter().find(|p| p.nome == nome).unwrap().id;
            let d = c.diagnosticar(id, agora(), -3 * 3600).unwrap();
            (d.problemas.iter().map(|p| p.regra.clone()).collect::<Vec<_>>().join(" "), d.minutos_medidos)
        };
        for (nome, esperado) in [
            ("FINANCEIRO-01", "falta-memoria programa-trava-por-memoria"),
            ("FINANCEIRO-02", "disco-com-defeito erros-de-disco"),
            ("RECEPCAO", "falta-memoria hd-lento programa-trava-por-memoria"),
            ("VENDAS-01", "falta-memoria muita-coisa-ao-ligar"),
            ("VENDAS-02", ""),
            ("VENDAS-03", "processador-no-limite"),
            ("ESTOQUE", "hd-antigo"),
            ("DIRETORIA", "sem-reiniciar"),
            ("RH", "programa-trava"),
            ("PROJETOS-01", "tela-azul"),
            ("PROJETOS-02", "pouco-espaco"),
            ("REUNIAO", "queda-notebook"),
            ("SUPORTE", ""),
        ] {
            let (r, _) = regras(nome);
            let mut achou: Vec<_> = r.split_whitespace().collect();
            let mut quer: Vec<_> = esperado.split_whitespace().collect();
            achou.sort();
            quer.sort();
            assert_eq!(achou, quer, "{nome}");
        }
        assert!(regras("SUPORTE").1 < 60 && regras("VENDAS-02").1 > 60);
    }
}
