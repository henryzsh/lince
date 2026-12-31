//! O que o agente grava e envia. Campo `None` quer dizer "não medido", nunca zero.
pub mod canal;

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

pub const PORTA: u16 = 4780;
/// Sobe quando um registro muda de um jeito que o app antigo não entende: ele ignoraria a linha e nunca mais a pediria.
pub const VERSAO: u32 = 1;

/// Primeira mensagem do agente.
#[derive(Serialize, Deserialize, Debug)]
pub struct Ola {
    pub versao: u32,
    pub nome: String,
    /// Dias guardados no PC, "AAAA-MM-DD".
    pub dias: Vec<String>,
}

#[derive(Serialize, Deserialize, Debug, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum Resposta {
    Aguardando,
    /// O app é mais antigo que o agente: os dados esperam no PC.
    AppAntigo,
    /// Até que byte o app já tem de cada dia do `Ola`, na mesma ordem.
    Aprovado { posicoes: Vec<u64> },
    Recebido,
}

/// Cabeçalho de um lote. Vem seguido de quebra de linha e do trecho do arquivo, como está no PC.
#[derive(Serialize, Deserialize, Debug)]
pub struct Lote {
    pub dia: String,
    pub de: u64,
}

#[cfg(test)]
mod testes {
    use super::*;

    /// Quebrou aqui? O formato mudou. Se um app antigo não entende o novo, suba `VERSAO` e só depois acerte o texto.
    #[test]
    fn formato_dos_registros() {
        use Falha::*;
        let evento = |falha| Registro::Evento(Evento { t: 1, falha, programas: vec!["a.exe".into()], codigo: None, modulo: None, botao: None });
        let saude = Saude { t: 1, ligado_ha_s: 2, mem_mb: Some(3), pentes: vec![Pente { mb: 4, padrao: None }], encaixes: None, discos: vec![Disco { nome: "D".into(), ssd: None, situacao: Some(Situacao::Alerta), desgaste: None, temperatura: None, windows: None }],
            volumes: vec![Volume { letra: 'C', total_gb: 5, livre_gb: 6 }], baterias: vec![Bateria { de_fabrica: None, atual: None }], inicia: None };
        let registros = [Registro::Uso(Uso { t: 1, mem: Some(2), cpu: None, disco: None }), Registro::Programas { t: 1, lista: vec![Programa { nome: "a.exe".into(), mem_mb: 2, cpu: None }] }, Registro::Saude(saude)];
        let j = |r: &Registro| serde_json::to_string(r).unwrap();
        assert_eq!(registros.iter().map(j).collect::<Vec<_>>(), [
            r#"{"tipo":"uso","t":1,"mem":2,"cpu":null,"disco":null}"#,
            r#"{"tipo":"programas","t":1,"lista":[{"nome":"a.exe","mem_mb":2,"cpu":null}]}"#,
            r#"{"tipo":"saude","t":1,"ligado_ha_s":2,"mem_mb":3,"pentes":[{"mb":4,"padrao":null}],"encaixes":null,"discos":[{"nome":"D","ssd":null,"situacao":"alerta","desgaste":null,"temperatura":null,"windows":null}],"volumes":[{"letra":"C","total_gb":5,"livre_gb":6}],"baterias":[{"de_fabrica":null,"atual":null}],"inicia":null}"#,
        ]);
        let falhas = [(ParouDeResponder, "parou_de_responder"), (FechouComErro, "fechou_com_erro"), (MemoriaEsgotada, "memoria_esgotada"), (TelaAzul, "tela_azul"), (Hardware, "hardware"), (VideoReiniciou, "video_reiniciou"), (ErroDeDisco, "erro_de_disco"), (Queda, "queda")];
        for (f, nome) in falhas {
            assert_eq!(j(&evento(f)), format!(r#"{{"tipo":"evento","t":1,"falha":"{nome}","programas":["a.exe"],"codigo":null,"modulo":null,"botao":null}}"#));
        }
    }
}
