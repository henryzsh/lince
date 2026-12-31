//! Lado do técnico: recebe os agentes, controla a aprovação e guarda as medições.
pub mod exemplo;
pub mod regras;
pub mod sinais;

pub use lince_comum::canal::hex;
use lince_comum::{canal::{self, Canal}, Lote, Ola, Registro, Resposta, VERSAO};
pub use lince_comum::{Disco, Evento, Falha, Programa, Saude, Situacao, Uso, Volume};
use regras::{Problema, Regras};
use sinais::{Historico, Ocorrencia};
use rusqlite::{params, Connection, OptionalExtension};
use std::{
    io,
    net::{TcpListener, TcpStream},
    path::Path,
    sync::{Arc, Mutex, MutexGuard},
    thread,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

const DIAS: i64 = 90;
const CONEXOES: usize = 64;
/// Qualquer um na rede pode pedir aprovação: sem limite, encheria a lista e o disco.
const AGUARDANDO: i64 = 100;
/// Quem não foi aprovado e sumiu sai da fila. Se for um PC de verdade, volta sozinho, com o mesmo código.
const DIAS_AGUARDANDO: i64 = 1;

const TABELAS: &str = "
CREATE TABLE IF NOT EXISTS ajustes(nome TEXT PRIMARY KEY, valor BLOB NOT NULL);
CREATE TABLE IF NOT EXISTS pcs(id INTEGER PRIMARY KEY AUTOINCREMENT, chave BLOB NOT NULL UNIQUE, nome TEXT NOT NULL,
    aprovado INTEGER NOT NULL DEFAULT 0, visto INTEGER NOT NULL);
CREATE TABLE IF NOT EXISTS posicoes(pc INTEGER NOT NULL REFERENCES pcs(id) ON DELETE CASCADE, dia TEXT NOT NULL,
    byte INTEGER NOT NULL, PRIMARY KEY(pc, dia)) WITHOUT ROWID;
CREATE TABLE IF NOT EXISTS usos(pc INTEGER NOT NULL REFERENCES pcs(id) ON DELETE CASCADE, t INTEGER NOT NULL,
    mem INTEGER, cpu INTEGER, disco INTEGER, PRIMARY KEY(pc, t)) WITHOUT ROWID;
CREATE TABLE IF NOT EXISTS registros(pc INTEGER NOT NULL REFERENCES pcs(id) ON DELETE CASCADE, t INTEGER NOT NULL,
    tipo TEXT NOT NULL, json TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS avisos(pc INTEGER NOT NULL REFERENCES pcs(id) ON DELETE CASCADE, tipo TEXT NOT NULL, alvo TEXT NOT NULL,
    t INTEGER NOT NULL, gravidade INTEGER NOT NULL, PRIMARY KEY(pc, tipo, alvo)) WITHOUT ROWID;
CREATE INDEX IF NOT EXISTS registros_pc ON registros(pc, tipo, t);
";

#[derive(Debug, Clone, PartialEq)]
pub struct Pc {
    pub id: i64,
    pub nome: String,
    /// O mesmo código que a instalação mostrou no PC.
    pub codigo: String,
    pub aprovado: bool,
    /// Último contato, em segundos desde 1970.
    pub visto: i64,
}

/// Um problema novo, para virar notificação.
#[derive(Debug, Clone, PartialEq)]
pub struct Aviso {
    pub pc: i64,
    pub nome: String,
    pub titulo: String,
    pub texto: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TipoDeAviso {
    pub tipo: &'static str,
    pub nome: &'static str,
    pub ligado: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Diagnostico {
    pub problemas: Vec<Problema>,
    /// Falhas dos últimos 30 dias, da mais recente à mais antiga.
    pub linha_do_tempo: Vec<Ocorrencia>,
    /// Minutos medidos em 7 dias. Com menos de 60 ainda não dá para falar em "% do tempo".
    pub minutos_medidos: usize,
    /// Sinais do PC, para os números da tela de componentes. O que falta aqui não foi medido.
    pub sinais: regras::Sinais,
    pub saude: Option<Saude>,
    /// Médias de memória, disco e processador por hora, desde a meia-noite de 6 dias atrás.
    pub faixa: Vec<[Option<u8>; 3]>,
    pub ultimo: Option<Uso>,
    /// Cada minuto medido em 7 dias, para os gráficos.
    pub usos: Vec<Uso>,
    /// Quem mais usava na última leitura, com os nomes que as pessoas conhecem.
    pub programas: Vec<Programa>,
}

pub struct Central {
    regras: Regras,
    banco: Mutex<Connection>,
    privada: Vec<u8>,
    publica: Vec<u8>,
}

fn erro(e: impl Into<Box<dyn std::error::Error + Send + Sync>>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, e)
}

pub fn agora() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

/// "AAAA-MM-DD"
fn dia_valido(d: &str) -> bool {
    d.len() == 10 && d.bytes().enumerate().all(|(i, b)| if i == 4 || i == 7 { b == b'-' } else { b.is_ascii_digit() })
}

/// O mesmo diagnóstico, de um PC da rede ou deste aqui.
pub fn diagnosticar_historico(regras: &Regras, mut h: Historico, agora: i64, fuso: i64) -> Diagnostico {
    let mut alvos = sinais::resumir(&h, agora, fuso, &regras.nomes);
    Diagnostico {
        problemas: regras.problemas(&alvos),
        linha_do_tempo: sinais::ocorrencias(&h, regras),
        minutos_medidos: h.usos.len(),
        sinais: alvos.swap_remove(0).2, // o primeiro alvo é sempre o PC
        faixa: sinais::faixa(&h, agora, fuso),
        programas: h.programas.pop().map_or(vec![], |p| p.1.into_iter().filter(|x| !sinais::do_windows(&x.nome)).map(|x| Programa { nome: regras.nomes.programa(&x.nome), ..x }).collect()),
        ultimo: h.usos.last().cloned(),
        usos: h.usos,
        saude: h.saude,
    }
}

impl Central {
    /// Abre ou cria o banco. A chave do app mora nele: perder o arquivo obriga a reinstalar os agentes.
    pub fn abrir(arquivo: &Path) -> io::Result<Self> {
        let b = Connection::open(arquivo).map_err(erro)?;
        b.busy_timeout(Duration::from_secs(5)).map_err(erro)?;
        b.execute_batch("PRAGMA journal_mode=WAL; PRAGMA foreign_keys=ON;").map_err(erro)?;
        b.execute_batch(TABELAS).map_err(erro)?;
        // Banco de antes dos avisos não tem a data do primeiro contato: conta a partir de agora.
        if b.prepare("SELECT desde FROM pcs").is_err() {
            b.execute_batch(&format!("ALTER TABLE pcs ADD COLUMN desde INTEGER NOT NULL DEFAULT {}", agora())).map_err(erro)?;
        }
        let nova = canal::gerar()?;
        for (n, v) in [("privada", nova.privada), ("publica", nova.publica)] {
            b.execute("INSERT OR IGNORE INTO ajustes VALUES(?, ?)", params![n, v]).map_err(erro)?;
        }
        let le = |n| b.query_row("SELECT valor FROM ajustes WHERE nome = ?", [n], |r| r.get::<_, Vec<u8>>(0)).map_err(erro);
        let (privada, publica) = (le("privada")?, le("publica")?);
        Ok(Self { regras: Regras::embutidas().map_err(erro)?, banco: Mutex::new(b), privada, publica })
    }

    pub fn chave_publica(&self) -> String {
        canal::hex(&self.publica)
    }

    fn banco(&self) -> MutexGuard<'_, Connection> {
        self.banco.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn pcs(&self) -> rusqlite::Result<Vec<Pc>> {
        let b = self.banco();
        let mut q = b.prepare("SELECT id, nome, chave, aprovado, visto FROM pcs ORDER BY nome, id")?;
        let v = q.query_map([], |r| {
            Ok(Pc { id: r.get(0)?, nome: r.get(1)?, codigo: canal::codigo(&r.get::<_, Vec<u8>>(2)?), aprovado: r.get(3)?, visto: r.get(4)? })
        })?;
        v.collect()
    }

    /// `false` se o PC não existe.
    pub fn aprovar(&self, id: i64) -> rusqlite::Result<bool> {
        Ok(self.banco().execute("UPDATE pcs SET aprovado = 1 WHERE id = ?", [id])? > 0)
    }

    /// Apaga o PC e tudo o que ele mandou. Se o agente continuar instalado, volta a pedir aprovação.
    pub fn remover(&self, id: i64) -> rusqlite::Result<bool> {
        Ok(self.banco().execute("DELETE FROM pcs WHERE id = ?", [id])? > 0)
    }

    /// Quantos usos, outros registros e dias já recebidos.
    pub fn contagem(&self) -> rusqlite::Result<(i64, i64, i64)> {
        self.banco().query_row(
            "SELECT (SELECT count(*) FROM usos), (SELECT count(*) FROM registros), (SELECT count(*) FROM posicoes)",
            [], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
    }

    pub fn limpar(&self, agora: i64) -> rusqlite::Result<()> {
        let mut b = self.banco();
        let x = b.transaction()?;
        let corte = agora - DIAS * 86400;
        x.execute("DELETE FROM usos WHERE t < ?", [corte])?;
        x.execute("DELETE FROM registros WHERE t < ?", [corte])?;
        x.execute("DELETE FROM posicoes WHERE dia < date(?, 'unixepoch')", [corte])?;
        x.execute("DELETE FROM pcs WHERE NOT aprovado AND visto < ?", [agora - DIAS_AGUARDANDO * 86400])?;
        x.commit()
    }

    /// Usos e programas de 7 dias, falhas de 30 e a última leitura de saúde.
    pub fn historico(&self, pc: i64, agora: i64) -> rusqlite::Result<Historico> {
        let b = self.banco();
        let semana = agora - sinais::DIAS * 86400;
        let mut h = Historico::default();
        let mut q = b.prepare_cached("SELECT t, mem, cpu, disco FROM usos WHERE pc = ? AND t >= ? ORDER BY t")?;
        for u in q.query_map([pc, semana], |r| Ok(Uso { t: r.get(0)?, mem: r.get(1)?, cpu: r.get(2)?, disco: r.get(3)? }))? {
            h.usos.push(u?);
        }
        let mut q = b.prepare_cached("SELECT json FROM registros WHERE pc = ?1 AND tipo = ?2 AND t >= ?3 ORDER BY t")?;
        let mut ler = |tipo: &str, desde: i64| -> rusqlite::Result<Vec<Registro>> {
            let v = q.query_map(params![pc, tipo, desde], |r| r.get::<_, String>(0))?.collect::<Result<Vec<_>, _>>()?;
            Ok(v.iter().filter_map(|j| serde_json::from_str(j).ok()).collect())
        };
        for r in ler("programas", semana)?.into_iter().chain(ler("evento", agora - 30 * 86400)?) {
            match r {
                Registro::Programas { t, lista } => h.programas.push((t, lista)),
                Registro::Evento(e) => h.eventos.push(e),
                _ => {}
            }
        }
        let saude = b.query_row("SELECT json FROM registros WHERE pc = ? AND tipo = 'saude' AND t <= ? ORDER BY t DESC LIMIT 1", [pc, agora + 3600], |r| r.get::<_, String>(0)).optional()?;
        if let Some(Ok(Registro::Saude(s))) = saude.map(|j| serde_json::from_str(&j)) {
            h.saude = Some(s);
        }
        h.arrumar(agora);
        Ok(h)
    }

    /// `fuso` em segundos: as horas do dia nos textos são as do técnico.
    pub fn diagnosticar(&self, pc: i64, agora: i64, fuso: i64) -> rusqlite::Result<Diagnostico> {
        Ok(diagnosticar_historico(&self.regras, self.historico(pc, agora)?, agora, fuso))
    }

    /// O que há de novo desde a última chamada. O mesmo problema só volta depois de 7 dias ou se a gravidade dobrar.
    pub fn avisos(&self, agora: i64, fuso: i64) -> rusqlite::Result<Vec<Aviso>> {
        let desligados = self.desligados()?;
        // PC sem contato há mais de 1 hora não tem nada de novo para contar.
        let pcs: Vec<(Pc, i64)> = {
            let b = self.banco();
            let mut q = b.prepare_cached("SELECT id, desde FROM pcs WHERE aprovado AND visto >= ?")?;
            let desde = q.query_map([agora - 3600], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<Result<std::collections::HashMap<i64, i64>, _>>()?;
            drop(q);
            drop(b);
            self.pcs()?.into_iter().filter_map(|p| { let d = *desde.get(&p.id)?; Some((p, d)) }).collect()
        };
        let mut novos = vec![];
        for (pc, desde) in pcs {
            let mut h = self.historico(pc.id, agora)?;
            // Falhas de antes do agente aparecem na tela, mas não são novidade.
            h.eventos.retain(|e| e.t >= desde);
            let mut b = self.banco();
            let x = b.transaction()?;
            for p in self.regras.problemas(&sinais::resumir(&h, agora, fuso, &self.regras.nomes)) {
                let Some((tipo, gravidade)) = p.aviso.filter(|a| !desligados.iter().any(|d| d == a.0)) else { continue };
                // O SELECT falha para PC removido agora mesmo: nada é gravado nem avisado.
                let novo = x.execute(
                    "INSERT INTO avisos SELECT ?1, ?2, ?3, ?4, ?5 WHERE EXISTS(SELECT 1 FROM pcs WHERE id = ?1)
                     ON CONFLICT DO UPDATE SET t = ?4, gravidade = ?5 WHERE t <= ?4 - ?6 OR ?5 >= 2 * gravidade",
                    params![pc.id, tipo, p.alvo, agora, gravidade, sinais::DIAS * 86400],
                )?;
                if novo > 0 {
                    novos.push(Aviso { pc: pc.id, nome: pc.nome.clone(), titulo: p.titulo, texto: p.simples });
                }
            }
            x.commit()?;
        }
        Ok(novos)
    }

    fn desligados(&self) -> rusqlite::Result<Vec<String>> {
        let b = self.banco();
        let mut q = b.prepare_cached("SELECT substr(nome, 12) FROM ajustes WHERE nome LIKE 'sem_aviso: %'")?;
        let v = q.query_map([], |r| r.get(0))?.collect();
        v
    }

    pub fn tipos_de_aviso(&self) -> rusqlite::Result<Vec<TipoDeAviso>> {
        let desligados = self.desligados()?;
        Ok(regras::AVISOS.iter().map(|&(tipo, nome)| TipoDeAviso { tipo, nome, ligado: !desligados.iter().any(|d| d == tipo) }).collect())
    }

    /// Desligar não marca nada como avisado: ao ligar de novo, o que ainda vale avisa.
    pub fn ligar_aviso(&self, tipo: &str, ligar: bool) -> rusqlite::Result<()> {
        let sql = if ligar { "DELETE FROM ajustes WHERE nome = 'sem_aviso: ' || ?" } else { "INSERT OR IGNORE INTO ajustes VALUES('sem_aviso: ' || ?, 1)" };
        self.banco().execute(sql, [tipo]).map(|_| ())
    }

    /// Atende os agentes até o programa fechar.
    pub fn escutar(self: Arc<Self>, porta: TcpListener) {
        let vagas = Arc::new(());
        for tcp in porta.incoming() {
            let Ok(tcp) = tcp else {
                thread::sleep(Duration::from_millis(100));
                continue;
            };
            if Arc::strong_count(&vagas) > CONEXOES {
                continue; // fecha; o agente tenta de novo
            }
            let (eu, vaga) = (self.clone(), vagas.clone());
            // Erro aqui é só uma conversa interrompida: o agente recomeça de onde o banco parou.
            let _ = thread::Builder::new().spawn(move || {
                let _ = eu.atender(tcp);
                drop(vaga);
            });
        }
    }

    fn atender(&self, tcp: TcpStream) -> io::Result<()> {
        let mut c = Canal::aceitar(tcp, &self.privada)?;
        let ola: Ola = c.receber_json()?;
        let nome: String = ola.nome.chars().filter(|c| !c.is_control()).take(63).collect();
        if nome.is_empty() || ola.dias.len() > 100 || !ola.dias.iter().all(|d| dia_valido(d)) {
            return Err(erro("apresentação inválida"));
        }
        let Some((pc, aprovado)) = self.contato(c.outro(), &nome).map_err(erro)? else {
            return Err(erro("PCs demais aguardando aprovação"));
        };
        if !aprovado {
            return c.enviar_json(&Resposta::Aguardando);
        }
        if ola.versao > VERSAO {
            return c.enviar_json(&Resposta::AppAntigo);
        }
        let posicoes = ola.dias.iter().map(|d| posicao(&self.banco(), pc, d)).collect::<Result<_, _>>().map_err(erro)?;
        c.enviar_json(&Resposta::Aprovado { posicoes })?;
        loop {
            let m = match c.receber() {
                Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => return Ok(()),
                r => r?,
            };
            let corte = m.iter().position(|b| *b == b'\n').ok_or_else(|| erro("lote sem cabeçalho"))?;
            let lote: Lote = serde_json::from_slice(&m[..corte])?;
            self.guardar(pc, &lote, &m[corte + 1..])?;
            c.enviar_json(&Resposta::Recebido)?;
        }
    }

    /// Registra o contato. `None` se for um PC novo e já houver gente demais esperando.
    fn contato(&self, chave: &[u8], nome: &str) -> rusqlite::Result<Option<(i64, bool)>> {
        let b = self.banco();
        b.execute(
            "INSERT INTO pcs(chave, nome, visto, desde) SELECT ?1, ?2, ?3, ?3
             WHERE EXISTS(SELECT 1 FROM pcs WHERE chave = ?1) OR (SELECT count(*) FROM pcs WHERE NOT aprovado) < ?4
             ON CONFLICT(chave) DO UPDATE SET nome = ?2, visto = ?3",
            params![chave, nome, agora(), AGUARDANDO],
        )?;
        b.query_row("SELECT id, aprovado FROM pcs WHERE chave = ?", [chave], |r| Ok((r.get(0)?, r.get(1)?))).optional()
    }

    /// Registros e posição entram juntos ou não entram: se a conexão cair, o reenvio não perde nem repete.
    fn guardar(&self, pc: i64, lote: &Lote, trecho: &[u8]) -> io::Result<()> {
        if !dia_valido(&lote.dia) {
            return Err(erro("dia inválido"));
        }
        let mut b = self.banco();
        let x = b.transaction().map_err(erro)?;
        // Confere de novo: o técnico pode ter removido o PC no meio do envio.
        let aprovado = x.query_row("SELECT aprovado FROM pcs WHERE id = ?", [pc], |r| r.get(0)).optional().map_err(erro)?;
        if aprovado != Some(true) || posicao(&x, pc, &lote.dia).map_err(erro)? != lote.de {
            return Err(erro("lote fora de ordem ou PC não aprovado"));
        }
        for linha in trecho.split(|b| *b == b'\n') {
            // Linha cortada por queda de energia é ignorada.
            if let Ok(r) = serde_json::from_slice::<Registro>(linha) {
                inserir(&x, pc, &r).map_err(erro)?;
            }
        }
        x.execute(
            "INSERT INTO posicoes VALUES(?1, ?2, ?3) ON CONFLICT DO UPDATE SET byte = ?3",
            params![pc, lote.dia, lote.de + trecho.len() as u64],
        ).map_err(erro)?;
        x.commit().map_err(erro)
    }
}

fn posicao(b: &Connection, pc: i64, dia: &str) -> rusqlite::Result<u64> {
    Ok(b.query_row("SELECT byte FROM posicoes WHERE pc = ? AND dia = ?", params![pc, dia], |r| r.get(0)).optional()?.unwrap_or(0))
}

fn inserir(b: &Connection, pc: i64, r: &Registro) -> rusqlite::Result<()> {
    let (t, tipo) = match r {
        Registro::Uso(u) => {
            b.prepare_cached("INSERT OR REPLACE INTO usos VALUES(?, ?, ?, ?, ?)")?.execute(params![pc, u.t, u.mem, u.cpu, u.disco])?;
            return Ok(());
        }
        Registro::Programas { t, .. } => (*t, "programas"),
        Registro::Evento(e) => (e.t, "evento"),
        Registro::Saude(s) => (s.t, "saude"),
    };
    let json = serde_json::to_string(r).map_err(|e| rusqlite::Error::ToSqlConversionFailure(e.into()))?;
    // O agente pode gravar o mesmo evento duas vezes se cair logo depois de ler.
    b.prepare_cached(
        "INSERT INTO registros SELECT ?1, ?2, ?3, ?4 WHERE NOT EXISTS(SELECT 1 FROM registros WHERE pc = ?1 AND tipo = ?3 AND t = ?2 AND json = ?4)",
    )?.execute(params![pc, t, tipo, json])?;
    Ok(())
}

#[cfg(test)]
mod testes {
    use super::*;

    fn central(n: &str) -> (Central, std::path::PathBuf) {
        let p = std::env::temp_dir().join(format!("lince-central-{n}-{}.db", std::process::id()));
        for s in ["", "-wal", "-shm"] {
            let _ = std::fs::remove_file(format!("{}{s}", p.display()));
        }
        (Central::abrir(&p).unwrap(), p)
    }
    fn lote(dia: &str, de: u64) -> Lote {
        Lote { dia: dia.into(), de }
    }

    #[test]
    fn chave_e_pcs_continuam_ao_reabrir() {
        let (c, p) = central("reabrir");
        c.contato(&[1; 32], "PC-1").unwrap();
        let chave = c.chave_publica();
        drop(c);
        let c = Central::abrir(&p).unwrap();
        assert_eq!((c.chave_publica(), c.pcs().unwrap().len()), (chave, 1));
    }

    #[test]
    fn lista_de_espera_tem_limite_e_nao_barra_quem_ja_esta_nela() {
        let (c, _) = central("limite");
        for i in 0..AGUARDANDO as u8 {
            assert!(c.contato(&[i; 32], "x").unwrap().is_some());
        }
        assert!(c.contato(&[200; 32], "novo").unwrap().is_none());
        assert!(c.contato(&[5; 32], "antigo").unwrap().is_some());
    }

    #[test]
    fn quem_sumiu_da_espera_libera_a_vaga() {
        let (c, _) = central("espera");
        for i in 0..AGUARDANDO as u8 { c.contato(&[i; 32], "x").unwrap(); }
        let id = c.pcs().unwrap()[0].id;
        c.aprovar(id).unwrap();
        c.limpar(agora() + 3600).unwrap();
        assert_eq!(c.pcs().unwrap().len(), AGUARDANDO as usize, "ainda é cedo");
        c.limpar(agora() + 2 * 86400).unwrap();
        assert_eq!(c.pcs().unwrap().iter().map(|p| p.id).collect::<Vec<_>>(), [id], "o aprovado fica");
        assert!(c.contato(&[200; 32], "novo").unwrap().is_some());
    }

    #[test]
    fn guarda_so_de_aprovado_e_na_ordem() {
        let (c, _) = central("ordem");
        let pc = c.contato(&[1; 32], "PC-1").unwrap().unwrap().0;
        let linha = b"\n{\"tipo\":\"uso\",\"t\":60,\"mem\":50,\"cpu\":null,\"disco\":3}\nlixo\n{\"tipo\":\"us";
        assert!(c.guardar(pc, &lote("2026-12-30", 0), linha).is_err());
        assert!(c.aprovar(pc).unwrap());
        assert!(c.guardar(pc, &lote("../../x", 0), linha).is_err());
        c.guardar(pc, &lote("2026-12-30", 0), linha).unwrap();
        assert!(c.guardar(pc, &lote("2026-12-30", 0), linha).is_err(), "reenvio repetido");
        assert_eq!(c.contagem().unwrap(), (1, 0, 1));
        assert!(c.remover(pc).unwrap());
        assert!(c.guardar(pc, &lote("2026-12-30", linha.len() as u64), linha).is_err());
        assert_eq!(c.contagem().unwrap(), (0, 0, 0));
    }

    #[test]
    fn diagnostica_o_que_chegou_e_so_desse_pc() {
        let (c, _) = central("diagnostico");
        let [a, b] = [1, 2].map(|k| c.contato(&[k; 32], "PC").unwrap().unwrap().0);
        c.aprovar(a).unwrap();
        let agora = 1_798_632_000;
        let mut l = String::new();
        for m in 0..100 {
            l += &format!("{{\"tipo\":\"uso\",\"t\":{},\"mem\":97,\"cpu\":1,\"disco\":null}}\n", agora - m * 60);
        }
        l += &format!("{{\"tipo\":\"evento\",\"t\":{},\"falha\":\"parou_de_responder\",\"programas\":[\"EXCEL.EXE\"],\"codigo\":null,\"modulo\":null,\"botao\":null}}\n", agora - 300);
        l += &format!("{{\"tipo\":\"saude\",\"t\":{agora},\"ligado_ha_s\":60,\"mem_mb\":7900,\"pentes\":[],\"encaixes\":null,\"discos\":[],\"volumes\":[],\"baterias\":[],\"inicia\":null}}\n");
        c.guardar(a, &lote("2026-12-30", 0), l.as_bytes()).unwrap();
        let d = c.diagnosticar(a, agora, 0).unwrap();
        assert_eq!((d.problemas[0].regra.as_str(), d.linha_do_tempo.len(), d.minutos_medidos), ("falta-memoria", 1, 100));
        assert_eq!(d.linha_do_tempo[0].explicacao.titulo, "Excel parou de responder");
        let d = c.diagnosticar(b, agora, 0).unwrap();
        assert!(d.problemas.is_empty() && d.linha_do_tempo.is_empty());
    }

    /// Um PC aprovado no horário dado, com um lote por chamada.
    struct Cena { c: Central, pc: i64, de: u64 }
    impl Cena {
        fn nova(n: &str, desde: i64) -> Self {
            let (c, _) = central(n);
            let pc = c.contato(&[1; 32], "PC-1").unwrap().unwrap().0;
            c.aprovar(pc).unwrap();
            c.banco().execute("UPDATE pcs SET desde = ?", [desde]).unwrap();
            let mut x = Self { c, pc, de: 0 };
            x.discos(desde, &["saudavel"], 50); // sem ficha de saúde o motor não conta falhas
            x
        }
        fn chega(&mut self, linhas: &str) {
            self.c.guardar(self.pc, &lote("2026-12-30", self.de), linhas.as_bytes()).unwrap();
            self.de += linhas.len() as u64;
        }
        fn falha(&mut self, t: i64, falha: &str, programa: &str) {
            self.chega(&format!("{{\"tipo\":\"evento\",\"t\":{t},\"falha\":\"{falha}\",\"programas\":[\"{programa}\"],\"codigo\":null,\"modulo\":null,\"botao\":null}}\n"));
        }
        fn discos(&mut self, t: i64, situacoes: &[&str], livre: u32) {
            let d: Vec<_> = situacoes.iter().map(|s| format!("{{\"nome\":\"X\",\"ssd\":true,\"situacao\":\"{s}\",\"desgaste\":null,\"temperatura\":null,\"windows\":null}}")).collect();
            self.chega(&format!("{{\"tipo\":\"saude\",\"t\":{t},\"ligado_ha_s\":60,\"mem_mb\":16000,\"pentes\":[],\"encaixes\":null,\"discos\":[{}],\"volumes\":[{{\"letra\":\"C\",\"total_gb\":100,\"livre_gb\":{livre}}}],\"baterias\":[],\"inicia\":null}}\n", d.join(",")));
        }
        fn avisos(&self, t: i64) -> Vec<String> {
            self.c.banco().execute("UPDATE pcs SET visto = ?", [t]).unwrap();
            self.c.avisos(t, 0).unwrap().into_iter().map(|a| a.titulo).collect()
        }
    }
    const HOJE: i64 = 1_798_632_000;
    const DIA: i64 = 86400;
    const NADA: [&str; 0] = [];

    #[test]
    fn falhas_antigas_nao_avisam_e_as_novas_so_quando_viram_padrao() {
        let mut x = Cena::nova("av-antigas", HOJE);
        for i in 1..20 {
            x.falha(HOJE - i * 3600, "parou_de_responder", "EXCEL.EXE");
            x.falha(HOJE - i * 3700, "queda", "");
            x.falha(HOJE - i * 5000, "tela_azul", "");
        }
        assert_eq!(x.avisos(HOJE + 60), NADA);
        for i in 1..=2 { x.falha(HOJE + i * 100, "parou_de_responder", "EXCEL.EXE"); }
        assert_eq!(x.avisos(HOJE + 1000), NADA);
        x.falha(HOJE + 300, "fechou_com_erro", "excel.exe");
        assert_eq!(x.avisos(HOJE + 1000), ["Excel trava muito"]);
        assert_eq!(x.avisos(HOJE + 2000), NADA);
        x.falha(HOJE + 3000, "queda", "");
        assert_eq!(x.avisos(HOJE + 4000), NADA);
        x.falha(HOJE + 5000, "queda", "");
        assert_eq!(x.avisos(HOJE + 6000), ["Apagou sem desligar"]);
    }

    #[test]
    fn repete_depois_de_7_dias_ou_se_dobrar() {
        let mut x = Cena::nova("av-repete", HOJE - DIA);
        x.falha(HOJE, "tela_azul", "");
        assert_eq!(x.avisos(HOJE + 60), ["Tela azul"]);
        assert_eq!(x.avisos(HOJE + DIA), NADA);
        x.falha(HOJE + DIA, "tela_azul", "");
        assert_eq!(x.avisos(HOJE + DIA + 60), ["Tela azul"], "dobrou");
        x.falha(HOJE + 2 * DIA, "tela_azul", "");
        assert_eq!(x.avisos(HOJE + 2 * DIA + 60), NADA, "de 2 para 3 não dobra");
        x.falha(HOJE + 8 * DIA, "tela_azul", "");
        assert_eq!(x.avisos(HOJE + 8 * DIA + 60), ["Tela azul"], "passaram 7 dias");
    }

    #[test]
    fn disco_piora_dois_iguais_e_pc_sumido() {
        let mut x = Cena::nova("av-disco", HOJE);
        x.discos(HOJE, &["alerta", "saudavel"], 8);
        assert_eq!(x.avisos(HOJE + 60), ["Disco com defeito", "Pouco espaço em C:"]);
        x.discos(HOJE + 100, &["alerta", "alerta"], 7);
        assert_eq!(x.avisos(HOJE + 200), ["Disco com defeito"], "o segundo disco é outro alvo");
        x.discos(HOJE + 300, &["falha", "alerta"], 2);
        assert_eq!(x.avisos(HOJE + 400), ["Disco com defeito", "Quase sem espaço em C:"]);
        // Desligado há semanas: o disco continua ruim na tela, mas não vira aviso semanal.
        assert!(x.c.avisos(HOJE + 30 * DIA, 0).unwrap().is_empty());
    }

    #[test]
    fn memoria_espera_8_horas_e_tipo_desligado_avisa_ao_ligar() {
        let mut x = Cena::nova("av-memoria", HOJE);
        x.discos(HOJE, &["saudavel"], 50);
        let usos = |a: i64, b: i64| (a..b).map(|m| format!("{{\"tipo\":\"uso\",\"t\":{},\"mem\":97,\"cpu\":1,\"disco\":1}}\n", HOJE + m * 60)).collect::<String>();
        x.chega(&usos(0, 479));
        assert_eq!(x.avisos(HOJE + 479 * 60), NADA);
        x.chega(&usos(479, 481));
        x.c.ligar_aviso("memoria", false).unwrap();
        assert_eq!(x.avisos(HOJE + 481 * 60), NADA);
        assert_eq!(x.c.tipos_de_aviso().unwrap().iter().filter(|t| !t.ligado).map(|t| t.tipo).collect::<Vec<_>>(), ["memoria"]);
        x.c.ligar_aviso("memoria", true).unwrap();
        assert_eq!(x.avisos(HOJE + 481 * 60), ["Memória no limite"]);
    }

    #[test]
    fn banco_antigo_ganha_a_coluna_nova() {
        let (c, p) = central("migra");
        c.contato(&[1; 32], "PC-1").unwrap();
        c.banco().execute_batch("ALTER TABLE pcs DROP COLUMN desde").unwrap();
        drop(c);
        let c = Central::abrir(&p).unwrap();
        c.contato(&[2; 32], "PC-2").unwrap();
        assert_eq!(c.pcs().unwrap().len(), 2);
    }

    #[test]
    fn apaga_depois_de_90_dias() {
        let (c, _) = central("90dias");
        let pc = c.contato(&[1; 32], "PC-1").unwrap().unwrap().0;
        c.aprovar(pc).unwrap();
        let hoje = 1_798_588_800; // 2026-12-30
        for t in [hoje - 91 * 86400, hoje - 89 * 86400] {
            let l = format!("{{\"tipo\":\"uso\",\"t\":{t},\"mem\":1,\"cpu\":1,\"disco\":1}}\n{{\"tipo\":\"programas\",\"t\":{t},\"lista\":[]}}");
            c.guardar(pc, &lote(if t < hoje - 90 * 86400 { "2026-09-30" } else { "2026-10-02" }, 0), l.as_bytes()).unwrap();
        }
        c.limpar(hoje).unwrap();
        assert_eq!(c.contagem().unwrap(), (1, 1, 1));
    }
}
