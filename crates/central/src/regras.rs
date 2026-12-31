//! Lê `regras/*.toml` e compara com os sinais de um PC. O formato está em `regras/LEIA-ME.md`.
use serde::Deserialize;
use std::collections::HashMap;

/// Embutidas no executável, para o app nunca obedecer a uma regra vinda de fora.
const ARQUIVOS: [&str; 5] = [
    include_str!("../../../regras/memoria.toml"),
    include_str!("../../../regras/disco.toml"),
    include_str!("../../../regras/uso.toml"),
    include_str!("../../../regras/falhas.toml"),
    include_str!("../../../regras/eventos.toml"),
];
const NOMES: &str = include_str!("../../../regras/nomes.toml");

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(untagged)]
pub enum Valor {
    SimNao(bool),
    Numero(i64),
    Texto(String),
}

/// Um sinal ausente é "não medido".
pub type Sinais = HashMap<&'static str, Valor>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Alvo { Pc, Disco, Volume, Programa, Evento }

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Nivel { Atencao, Problema }

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Quando { Hoje, SemGastar, Comprar }

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Confianca { Confirmado, Provavel, SemCausaClara }

#[derive(Clone, Copy, PartialEq)]
enum Tipo { Num, Txt, Sn }
use Alvo::*;
use Tipo::*;

/// Todo sinal que uma regra pode usar.
const SINAIS: &[(&str, Alvo, Tipo)] = &[
    ("memoria_cheia_pct", Pc, Num), ("memoria_hora", Pc, Txt), ("memoria_programa", Pc, Txt), ("memoria_gb", Pc, Num),
    ("memoria_padrao", Pc, Txt), ("encaixes_livres", Pc, Num), ("memoria_esgotada", Pc, Num), ("memoria_esgotada_quem", Pc, Txt),
    ("disco_ocupado_pct", Pc, Num), ("disco_hora", Pc, Txt), ("windows_em_hd", Pc, Sn), ("erros_disco", Pc, Num), ("erros_disco_codigo", Pc, Txt),
    ("processador_alto_pct", Pc, Num), ("processador_hora", Pc, Txt), ("processador_programa", Pc, Txt),
    ("inicia_com_windows", Pc, Num), ("inicia_lista", Pc, Txt), ("ligado_dias", Pc, Num), ("tem_bateria", Pc, Sn), ("bateria_pct", Pc, Num),
    ("telas_azuis", Pc, Num), ("tela_azul_codigo", Pc, Txt), ("tela_azul_nome", Pc, Txt), ("tela_azul_suspeito", Pc, Txt),
    ("erros_hardware", Pc, Num), ("erros_hardware_codigo", Pc, Txt), ("erros_hardware_corrigidos", Pc, Num), ("video_reiniciou", Pc, Num),
    ("minutos_medidos", Pc, Num), ("quedas", Pc, Num), ("quedas_com_botao", Pc, Num), ("quedas_sem_botao", Pc, Num),
    ("disco_nome", Disco, Txt), ("disco_situacao", Disco, Txt), ("disco_gravidade", Disco, Num), ("disco_desgaste", Disco, Num), ("disco_temperatura", Disco, Num), ("disco_ssd", Disco, Sn),
    ("espaco_letra", Volume, Txt), ("espaco_livre_pct", Volume, Num), ("espaco_livre_gb", Volume, Num),
    ("programa_nome", Programa, Txt), ("programa_falhas", Programa, Num), ("programa_memoria_cheia_pct", Programa, Num), ("programa_modulo", Programa, Txt),
    ("evento_tipo", Evento, Txt), ("evento_programa", Evento, Txt), ("evento_verbo", Evento, Txt), ("evento_codigo", Evento, Txt), ("evento_modulo", Evento, Txt),
    ("evento_botao", Evento, Sn), ("evento_memoria", Evento, Num), ("evento_processador", Evento, Num), ("evento_disco", Evento, Num), ("evento_quem", Evento, Txt),
    ("evento_tela_nome", Evento, Txt), ("evento_tela_suspeito", Evento, Txt),
];

/// Tipos de aviso que o técnico liga e desliga.
pub const AVISOS: [(&str, &str); 7] = [
    ("disco", "Disco com defeito"),
    ("espaco", "Pouco espaço em disco"),
    ("tela_azul", "Tela azul"),
    ("hardware", "Erro em uma peça do PC"),
    ("programas", "Programa que trava 3 vezes ou mais em 7 dias"),
    ("memoria", "Memória no limite por muito tempo"),
    ("quedas", "PC que apaga 2 vezes ou mais em 7 dias"),
];

fn sinal(nome: &str, alvo: Alvo) -> Result<(&'static str, Tipo), String> {
    SINAIS.iter().find(|s| s.0 == nome && s.1 == alvo).map(|s| (s.0, s.2)).ok_or_else(|| format!("o sinal \"{nome}\" não existe para este alvo"))
}

#[derive(Clone, Copy)]
enum Op { Maior, MaiorIgual, Menor, MenorIgual, Igual, Diferente, NaoMedido }

struct Condicao { sinal: &'static str, op: Op, valor: Valor }

impl Condicao {
    fn ler(s: &str, alvo: Alvo) -> Result<Self, String> {
        let p: Vec<_> = s.split_whitespace().collect();
        let (nome, op, valor) = match p[..] {
            [n, "nao_medido"] => (n, Op::NaoMedido, ""),
            [n, op, v] => (n, match op {
                ">" => Op::Maior, ">=" => Op::MaiorIgual, "<" => Op::Menor, "<=" => Op::MenorIgual, "=" => Op::Igual, "!=" => Op::Diferente,
                _ => return Err(format!("comparação desconhecida em \"{s}\"")),
            }, v),
            _ => return Err(format!("não entendi \"{s}\": use \"sinal > valor\" ou \"sinal nao_medido\"")),
        };
        let (sinal, tipo) = sinal(nome, alvo)?;
        let valor = match (tipo, op) {
            (_, Op::NaoMedido) => Valor::SimNao(true),
            (Num, _) => Valor::Numero(valor.parse().map_err(|_| format!("\"{s}\" precisa de um número inteiro"))?),
            (Sn, Op::Igual) if valor == "sim" || valor == "nao" => Valor::SimNao(valor == "sim"),
            (Txt, Op::Igual | Op::Diferente) => Valor::Texto(valor.into()),
            _ => return Err(format!("comparação não serve para esse sinal em \"{s}\"")),
        };
        Ok(Self { sinal, op, valor })
    }

    fn vale(&self, s: &Sinais) -> bool {
        match (s.get(self.sinal), self.op, &self.valor) {
            (v, Op::NaoMedido, _) => v.is_none(),
            (None, ..) => false,
            (Some(Valor::Numero(a)), Op::Maior, Valor::Numero(b)) => a > b,
            (Some(Valor::Numero(a)), Op::MaiorIgual, Valor::Numero(b)) => a >= b,
            (Some(Valor::Numero(a)), Op::Menor, Valor::Numero(b)) => a < b,
            (Some(Valor::Numero(a)), Op::MenorIgual, Valor::Numero(b)) => a <= b,
            (Some(a), Op::Igual, b) => a == b,
            (Some(a), Op::Diferente, b) => a != b,
            _ => false,
        }
    }
}

/// Texto com `{sinal}`, `{sinal|vez|vezes}` e `[trecho que some se faltar um sinal dele]`.
#[derive(Default)]
struct Texto(Vec<Peca>);
enum Peca { Fixo(String), Sinal(&'static str, Option<(String, String)>), Opcional(Texto) }

impl Texto {
    fn ler(s: &str, alvo: Alvo) -> Result<Self, String> {
        let mut resto = s;
        let t = Self::pedaco(&mut resto, alvo, false)?;
        Ok(t)
    }

    fn pedaco(resto: &mut &str, alvo: Alvo, dentro: bool) -> Result<Self, String> {
        let mut v = vec![];
        loop {
            let i = resto.find(['{', '}', '[', ']']).unwrap_or(resto.len());
            if i > 0 {
                v.push(Peca::Fixo(resto[..i].into()));
            }
            let marca = resto[i..].chars().next();
            *resto = resto.get(i + 1..).unwrap_or("");
            match marca {
                None if dentro => return Err("falta fechar um colchete".into()),
                None => return Ok(Self(v)),
                Some(']') if dentro => return Ok(Self(v)),
                Some('[') => v.push(Peca::Opcional(Self::pedaco(resto, alvo, true)?)),
                Some('{') => {
                    let (corpo, depois) = resto.split_once('}').ok_or("falta fechar uma chave")?;
                    *resto = depois;
                    let p: Vec<_> = corpo.split('|').collect();
                    v.push(match p[..] {
                        [n] => Peca::Sinal(sinal(n, alvo)?.0, None),
                        [n, um, varios] if sinal(n, alvo)?.1 == Num => Peca::Sinal(sinal(n, alvo)?.0, Some((um.into(), varios.into()))),
                        _ => return Err(format!("não entendi {{{corpo}}}")),
                    });
                }
                Some(c) => return Err(format!("\"{c}\" sobrando no texto")),
            }
        }
    }

    /// O texto e se todos os sinais diretos dele existiam.
    fn montar(&self, s: &Sinais) -> (String, bool) {
        let (mut t, mut completo) = (String::new(), true);
        for p in &self.0 {
            match p {
                Peca::Fixo(f) => t.push_str(f),
                Peca::Opcional(o) => {
                    if let (o, true) = o.montar(s) {
                        t.push_str(&o);
                    }
                }
                Peca::Sinal(n, plural) => match (s.get(n), plural) {
                    (Some(Valor::Numero(x)), Some((um, varios))) => t.push_str(&format!("{x} {}", if *x == 1 { um } else { varios })),
                    (Some(Valor::Numero(x)), None) => t.push_str(&x.to_string()),
                    (Some(Valor::SimNao(x)), _) => t.push_str(if *x { "sim" } else { "não" }),
                    (Some(Valor::Texto(x)), _) => t.push_str(x),
                    (None, _) => {
                        completo = false;
                        t.push_str("(não medido)");
                    }
                },
            }
        }
        (t, completo)
    }

    fn dizer(&self, s: &Sinais) -> String {
        self.montar(s).0.trim().to_owned()
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Crua {
    id: String,
    alvo: Alvo,
    nivel: Option<Nivel>,
    quando: Option<Quando>,
    confianca: Confianca,
    se: Vec<String>,
    #[serde(default)]
    piora: Vec<String>,
    #[serde(default)]
    cede_para: Vec<String>,
    aviso: Option<String>,
    #[serde(default)]
    avisa_se: Vec<String>,
    gravidade: Option<Valor>,
    titulo: String,
    simples: String,
    porque: String,
    faca: Option<String>,
    acao: Option<String>,
    compra: Option<String>,
    #[serde(default)]
    passos: Vec<String>,
    // Exemplos para o teste. O executável só confere que existem.
    dispara: Vec<HashMap<String, Valor>>,
    nao_dispara: Vec<HashMap<String, Valor>>,
}

struct AvisoDaRegra { tipo: &'static str, se: Vec<Condicao>, gravidade: Gravidade }
enum Gravidade { Fixa(i64), Sinal(&'static str) }

struct Regra {
    aviso: Option<AvisoDaRegra>,
    id: String,
    alvo: Alvo,
    nivel: Nivel,
    quando: Quando,
    confianca: Confianca,
    se: Vec<Condicao>,
    piora: Vec<Condicao>,
    cede_para: Vec<String>,
    titulo: Texto,
    simples: Texto,
    porque: Texto,
    faca: Option<Texto>,
    acao: Option<Texto>,
    compra: Option<Texto>,
    passos: Vec<Texto>,
    #[cfg_attr(not(test), allow(dead_code))]
    exemplos: [Vec<Sinais>; 2],
}

impl Regra {
    fn ler(c: Crua) -> Result<Self, String> {
        let a = c.alvo;
        let conds = |v: Vec<String>| v.iter().map(|s| Condicao::ler(s, a)).collect::<Result<Vec<_>, _>>();
        let texto = |s: String| Texto::ler(&s, a);
        let exemplos = |v: Vec<HashMap<String, Valor>>| v.into_iter()
            .map(|m| m.into_iter().map(|(k, v)| Ok((sinal(&k, a)?.0, v))).collect::<Result<Sinais, String>>()).collect::<Result<Vec<_>, _>>();
        if c.se.is_empty() || c.dispara.is_empty() || c.nao_dispara.is_empty() {
            return Err("precisa de \"se\", \"dispara\" e \"nao_dispara\"".into());
        }
        if a != Evento && (c.nivel.is_none() || c.quando.is_none()) {
            return Err("precisa de \"nivel\" e \"quando\"".into());
        }
        let aviso = match c.aviso {
            None if !c.avisa_se.is_empty() || c.gravidade.is_some() => return Err("\"avisa_se\" e \"gravidade\" precisam de \"aviso\"".into()),
            None => None,
            Some(t) => Some(AvisoDaRegra {
                tipo: AVISOS.iter().find(|x| x.0 == t).ok_or_else(|| format!("tipo de aviso desconhecido: \"{t}\""))?.0,
                se: conds(c.avisa_se)?,
                gravidade: match c.gravidade {
                    None => Gravidade::Fixa(1),
                    Some(Valor::Numero(n)) if n > 0 => Gravidade::Fixa(n),
                    Some(Valor::Texto(s)) if sinal(&s, a)?.1 == Num => Gravidade::Sinal(sinal(&s, a)?.0),
                    _ => return Err("\"gravidade\" precisa ser um sinal numérico ou um número maior que zero".into()),
                },
            }),
        };
        Ok(Self {
            aviso, alvo: a, nivel: c.nivel.unwrap_or(Nivel::Atencao), quando: c.quando.unwrap_or(Quando::SemGastar), confianca: c.confianca,
            se: conds(c.se)?, piora: conds(c.piora)?, cede_para: c.cede_para,
            titulo: texto(c.titulo)?, simples: texto(c.simples)?, porque: texto(c.porque)?,
            faca: c.faca.map(texto).transpose()?, acao: c.acao.map(texto).transpose()?, compra: c.compra.map(texto).transpose()?,
            passos: c.passos.into_iter().map(texto).collect::<Result<_, _>>()?,
            exemplos: [exemplos(c.dispara)?, exemplos(c.nao_dispara)?],
            id: c.id,
        })
    }

    fn vale(&self, s: &Sinais) -> bool {
        self.se.iter().all(|c| c.vale(s))
    }
}

/// O que o técnico vê. `simples` e `faca` são para quem usa o PC; `porque` e `passos`, para o técnico.
#[derive(Debug, Clone, PartialEq)]
pub struct Problema {
    /// `regra` e `alvo` juntos dizem se é o mesmo problema de antes.
    pub regra: String,
    pub alvo: String,
    pub nivel: Nivel,
    pub quando: Quando,
    pub confianca: Confianca,
    pub titulo: String,
    pub simples: String,
    pub faca: Option<String>,
    /// Vazio quando é consequência de outro problema.
    pub acao: Option<String>,
    /// O que comprar, quando o problema é urgente e por isso fica fora de `Quando::Comprar`.
    pub compra: Option<String>,
    pub porque: String,
    pub passos: Vec<String>,
    /// Tipo de aviso e gravidade, se este problema merece notificação.
    pub aviso: Option<(&'static str, i64)>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Explicacao {
    pub confianca: Confianca,
    pub titulo: String,
    pub simples: String,
    pub porque: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Nomes {
    programas: HashMap<String, String>,
    pub(crate) telas_azuis: HashMap<String, TelaAzul>,
}
#[derive(Deserialize)]
pub(crate) struct TelaAzul { pub nome: String, pub suspeito: String }

impl Nomes {
    /// "EXCEL.EXE" vira "Excel". Sem apelido, fica o nome do arquivo sem o ".exe".
    pub fn programa(&self, arquivo: &str) -> String {
        let curto = match arquivo.len().checked_sub(4) {
            Some(i) if arquivo.is_char_boundary(i) && arquivo[i..].eq_ignore_ascii_case(".exe") => &arquivo[..i],
            _ => arquivo,
        };
        self.programas.get(&curto.to_lowercase()).cloned().unwrap_or_else(|| curto.chars().take(60).collect())
    }
}

pub struct Regras {
    lista: Vec<Regra>,
    pub nomes: Nomes,
}

impl Regras {
    pub fn embutidas() -> Result<Self, String> {
        Self::ler(&ARQUIVOS, NOMES)
    }

    fn ler(arquivos: &[&str], nomes: &str) -> Result<Self, String> {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Arquivo { regra: Vec<Crua> }
        let mut lista: Vec<Regra> = vec![];
        for a in arquivos {
            for c in toml::from_str::<Arquivo>(a).map_err(|e| e.to_string())?.regra {
                let id = c.id.clone();
                if lista.iter().any(|r| r.id == id) {
                    return Err(format!("regra {id}: repetida"));
                }
                lista.push(Regra::ler(c).map_err(|e| format!("regra {id}: {e}"))?);
            }
        }
        for r in &lista {
            if let Some(x) = r.cede_para.iter().find(|x| !lista.iter().any(|o| o.id == **x && o.alvo == r.alvo)) {
                return Err(format!("regra {}: cede para \"{x}\", que não existe neste alvo", r.id));
            }
        }
        Ok(Self { lista, nomes: toml::from_str(nomes).map_err(|e| e.to_string())? })
    }

    /// As regras que apontam um problema. As da linha do tempo ficam de fora.
    pub fn ids(&self) -> impl Iterator<Item = &str> {
        self.lista.iter().filter(|r| r.alvo != Evento).map(|r| r.id.as_str())
    }

    /// Problemas de um PC, os mais graves e urgentes primeiro. O texto de cada alvo é o nome dele: "C", "Excel"...
    pub fn problemas(&self, alvos: &[(Alvo, String, Sinais)]) -> Vec<Problema> {
        let mut v = vec![];
        for (alvo, nome, s) in alvos {
            let valem: Vec<_> = self.lista.iter().filter(|r| r.alvo == *alvo && r.vale(s)).collect();
            for r in valem.iter().filter(|r| !valem.iter().any(|o| r.cede_para.contains(&o.id))) {
                let piorou = !r.piora.is_empty() && r.piora.iter().all(|c| c.vale(s));
                v.push(Problema {
                    aviso: r.aviso.as_ref().filter(|a| a.se.iter().all(|c| c.vale(s))).map(|a| (a.tipo, match a.gravidade {
                        Gravidade::Fixa(n) => n,
                        Gravidade::Sinal(x) => match s.get(x) { Some(Valor::Numero(n)) => (*n).max(1), _ => 1 },
                    })),
                    regra: r.id.clone(),
                    alvo: nome.clone(),
                    nivel: if piorou { Nivel::Problema } else { r.nivel },
                    quando: r.quando,
                    confianca: r.confianca,
                    titulo: r.titulo.dizer(s),
                    simples: r.simples.dizer(s),
                    faca: r.faca.as_ref().map(|t| t.dizer(s)),
                    acao: r.acao.as_ref().map(|t| t.dizer(s)),
                    compra: r.compra.as_ref().map(|t| t.dizer(s)),
                    porque: r.porque.dizer(s),
                    passos: r.passos.iter().map(|t| t.dizer(s)).collect(),
                });
            }
        }
        v.sort_by_key(|p| (std::cmp::Reverse(p.nivel), p.quando, p.confianca));
        v
    }

    /// Explicação de uma falha: a primeira regra que serve. `None` para falhas que não merecem aparecer.
    pub fn explicar(&self, s: &Sinais) -> Option<Explicacao> {
        let r = self.lista.iter().find(|r| r.alvo == Evento && r.vale(s))?;
        Some(Explicacao { confianca: r.confianca, titulo: r.titulo.dizer(s), simples: r.simples.dizer(s), porque: r.porque.dizer(s) })
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    fn todas() -> Regras {
        Regras::embutidas().unwrap()
    }
    fn s(v: &[(&'static str, Valor)]) -> Sinais {
        v.iter().cloned().collect()
    }
    use Valor::{Numero as N, Texto as T};

    #[test]
    fn exemplos_de_todas_as_regras() {
        for r in &todas().lista {
            for (i, x) in r.exemplos[0].iter().enumerate() {
                assert!(r.vale(x), "{}: deveria disparar no exemplo {i}", r.id);
                let textos = [&r.titulo, &r.simples, &r.porque].into_iter().chain(&r.faca).chain(&r.acao).chain(&r.compra).chain(&r.passos);
                for t in textos {
                    let (t, completo) = t.montar(x);
                    assert!(completo, "{}: \"{t}\" usa um sinal que pode faltar; ponha entre colchetes ou no exemplo", r.id);
                }
            }
            for (i, x) in r.exemplos[1].iter().enumerate() {
                assert!(!r.vale(x), "{}: não deveria disparar no exemplo {i}", r.id);
            }
        }
    }

    #[test]
    fn camada_simples_sem_jargao() {
        for r in &todas().lista {
            for x in &r.exemplos[0] {
                let t = format!("{} {}", r.simples.dizer(x), r.faca.as_ref().map_or(String::new(), |t| t.dizer(x)));
                for ruim in ["%", "DDR", "Kernel", "driver", "BIOS", "WHEA", "°C", "0x"] {
                    assert!(!t.contains(ruim), "{}: \"{ruim}\" na parte simples", r.id);
                }
            }
        }
    }

    #[test]
    fn guia_e_pasta_em_dia() {
        let pasta = concat!(env!("CARGO_MANIFEST_DIR"), "/../../regras/");
        let guia = std::fs::read_to_string(format!("{pasta}LEIA-ME.md")).unwrap();
        for (n, ..) in SINAIS {
            assert!(guia.contains(&format!("`{n}`")), "{n} falta no LEIA-ME.md");
        }
        let tomls = std::fs::read_dir(pasta).unwrap().filter(|e| e.as_ref().unwrap().path().extension().is_some_and(|x| x == "toml")).count();
        assert_eq!(tomls, ARQUIVOS.len() + 1, "arquivo de regra novo? inclua em ARQUIVOS");
    }

    #[test]
    fn nada_medido_nao_gera_problema() {
        let v: Vec<_> = [Pc, Disco, Volume, Programa].map(|a| (a, String::new(), Sinais::new())).into();
        assert_eq!(todas().problemas(&v), vec![]);
        assert_eq!(todas().explicar(&Sinais::new()), None);
    }

    #[test]
    fn textos() {
        let monta = |t: &str, x: &Sinais| Texto::ler(t, Pc).unwrap().dizer(x);
        let x = s(&[("quedas_sem_botao", N(1)), ("memoria_programa", T("{x} [y]".into()))]);
        assert_eq!(monta("{quedas_sem_botao|vez|vezes}[, pior {memoria_hora}][: {memoria_programa}[ ({disco_hora})]].", &x), "1 vez: {x} [y].");
        assert_eq!(monta("{memoria_gb} GB", &x), "(não medido) GB");
        assert_eq!(monta("{quedas_sem_botao|vez|vezes}", &s(&[("quedas_sem_botao", N(2))])), "2 vezes");
    }

    #[test]
    fn erro_de_digitacao_diz_qual_regra() {
        let base = |se: &str, porque: &str| format!("[[regra]]\nid='minha'\nalvo='pc'\nnivel='atencao'\nquando='hoje'\nconfianca='provavel'\nse=['{se}']\ntitulo='t'\nsimples='s'\nporque='{porque}'\ndispara=[{{memoria_gb=1}}]\nnao_dispara=[{{}}]");
        let ler = |a: &str| Regras::ler(&[a], NOMES).map(|_| ()).map_err(|e| e.to_string());
        assert_eq!(ler(&base("memoria_gb < 8", "ok {memoria_gb}")), Ok(()));
        for (se, porque) in [("memoria_bg < 8", "x"), ("memoria_gb < muito", "x"), ("memoria_gb => 8", "x"), ("espaco_livre_gb < 8", "x"),
            ("windows_em_hd > 3", "x"), ("memoria_gb", "x"), ("memoria_gb < 8", "{memoria_bg}"), ("memoria_gb < 8", "[aberto"), ("memoria_gb < 8", "sobra]"), ("memoria_gb < 8", "{memoria_gb")] {
            assert!(ler(&base(se, porque)).unwrap_err().contains("minha"), "{se} / {porque}");
        }
        assert!(ler(&base("memoria_gb < 8", "x").replace("titulo", "titlo")).is_err());
        for a in ["aviso='x'", "gravidade=2", "aviso='disco'\ngravidade='memoria_hora'", "aviso='disco'\ngravidade=0", "aviso='disco'\navisa_se=['x > 1']"] {
            assert!(ler(&base("memoria_gb < 8", "x").replace("titulo=", &format!("{a}\ntitulo="))).unwrap_err().contains("minha"), "{a}");
        }
    }

    #[test]
    fn cede_piora_e_ordem() {
        let x = s(&[("windows_em_hd", Valor::SimNao(true)), ("disco_ocupado_pct", N(50)), ("memoria_cheia_pct", N(50)), ("memoria_gb", N(8)), ("memoria_esgotada", N(2)),
            ("erros_disco", N(1)), ("video_reiniciou", N(3))]);
        let v = todas().problemas(&[(Pc, "pc".into(), x)]);
        let ids: Vec<_> = v.iter().map(|p| (p.regra.as_str(), p.nivel)).collect();
        use Nivel::*;
        assert_eq!(ids, [("video-reiniciou", Problema), ("falta-memoria", Problema), ("hd-lento", Problema), ("erros-de-disco", Atencao)]);
    }

    #[test]
    fn apelidos() {
        let n = todas().nomes;
        assert_eq!(["EXCEL.EXE", "ms-teams.exe", "Foo.exe", "é.x", ""].map(|p| n.programa(p)), ["Excel", "Teams", "Foo", "é.x", ""]);
    }
}
