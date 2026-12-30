//! O que o agente grava e envia. Campo `None` quer dizer "não medido", nunca zero.
use serde::{Deserialize, Serialize};

/// `t` é sempre segundos desde 1970, em UTC.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[serde(tag = "tipo", rename_all = "snake_case")]
pub enum Registro {
    Uso(Uso),
    Programas { t: i64, lista: Vec<Programa> },
    Evento(Evento),
    Saude(Saude),
}

/// Porcentagens de 0 a 100. `disco` é o do disco mais ocupado.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct Uso {
    pub t: i64,
    pub mem: Option<u8>,
    pub cpu: Option<u8>,
    pub disco: Option<u8>,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct Programa {
    pub nome: String,
    pub mem_mb: u32,
    pub cpu: Option<u8>,
}

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Falha {
    ParouDeResponder,
    FechouComErro,
    MemoriaEsgotada,
    TelaAzul,
    Hardware,
    VideoReiniciou,
    ErroDeDisco,
    Queda,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct Evento {
    pub t: i64,
    pub falha: Falha,
    /// Só nomes de arquivo, sem caminho.
    pub programas: Vec<String>,
    /// Código do erro ou, em hardware e disco, "origem/número do evento".
    pub codigo: Option<String>,
    /// Peça do programa que falhou (FechouComErro).
    pub modulo: Option<String>,
    /// Em Queda: o botão de ligar foi segurado.
    pub botao: Option<bool>,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Default)]
pub struct Saude {
    pub t: i64,
    pub ligado_ha_s: u64,
    pub mem_mb: Option<u32>,
    pub pentes: Vec<Pente>,
    pub encaixes: Option<u32>,
    pub discos: Vec<Disco>,
    pub volumes: Vec<Volume>,
    pub baterias: Vec<Bateria>,
    pub inicia: Option<Vec<String>>,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct Pente {
    pub mb: u32,
    /// DDR3, DDR4, DDR5...
    pub padrao: Option<String>,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct Disco {
    pub nome: String,
    pub ssd: Option<bool>,
    pub situacao: Option<Situacao>,
    pub desgaste: Option<u8>,
    pub temperatura: Option<u8>,
    pub windows: Option<bool>,
}

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Situacao {
    Saudavel,
    Alerta,
    Falha,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct Volume {
    pub letra: char,
    pub total_gb: u32,
    pub livre_gb: u32,
}

/// Capacidades em mWh.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct Bateria {
    pub de_fabrica: Option<u32>,
    pub atual: Option<u32>,
}
