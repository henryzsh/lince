//! Conversa cifrada entre agente e app (Noise IK): o agente já conhece a chave do app, e o app descobre a do agente.
use serde::{de::DeserializeOwned, Serialize};
use snow::{Builder, HandshakeState, TransportState};
use std::{io::{self, Read, Write}, net::TcpStream, time::{Duration, Instant}};

const PADRAO: &str = "Noise_IK_25519_ChaChaPoly_BLAKE2s";
const PROLOGO: &[u8] = b"destoa";
const QUADRO: usize = 65535;
/// Maior mensagem que cabe em um quadro, descontada a assinatura de 16 bytes.
pub const MAXIMO: usize = QUADRO - 16;
const PRAZO_DO_APERTO: Duration = Duration::from_secs(10);
const PRAZO: Duration = Duration::from_secs(120);

pub struct Par {
    pub privada: Vec<u8>,
    pub publica: Vec<u8>,
}

fn erro(e: impl std::fmt::Display) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, e.to_string())
}

fn noise<'a>() -> Builder<'a> {
    Builder::new(PADRAO.parse().expect("padrão Noise válido"))
}

pub fn gerar() -> io::Result<Par> {
    let k = noise().generate_keypair().map_err(erro)?;
    Ok(Par { privada: k.private, publica: k.public })
}

pub fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// Só aceita uma chave de 32 bytes.
pub fn de_hex(s: &str) -> Option<Vec<u8>> {
    let s = s.trim();
    if s.len() != 64 || !s.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    (0..64).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).ok()).collect()
}

/// Código curto para conferir, na instalação e no app, que é o mesmo PC.
pub fn codigo(publica: &[u8]) -> String {
    let h = hex(publica);
    format!("{}-{}", &h[..4], &h[4..8])
}

/// O prazo vale para a conversa inteira: mandar um byte por vez não segura a conexão.
struct Conexao {
    tcp: TcpStream,
    fim: Instant,
}

impl Conexao {
    fn resta(&self) -> io::Result<Option<Duration>> {
        match self.fim.saturating_duration_since(Instant::now()) {
            Duration::ZERO => Err(io::ErrorKind::TimedOut.into()),
            d => Ok(Some(d)),
        }
    }

    fn ler(&mut self) -> io::Result<Vec<u8>> {
        let mut n = [0; 2];
        self.encher(&mut n)?;
        let mut b = vec![0; u16::from_be_bytes(n) as usize];
        self.encher(&mut b)?;
        Ok(b)
    }

    fn encher(&mut self, mut b: &mut [u8]) -> io::Result<()> {
        while !b.is_empty() {
            self.tcp.set_read_timeout(self.resta()?)?;
            match self.tcp.read(b)? {
                0 => return Err(io::ErrorKind::UnexpectedEof.into()),
                n => b = &mut b[n..],
            }
        }
        Ok(())
    }

    fn escrever(&mut self, b: &[u8]) -> io::Result<()> {
        let mut m = (b.len() as u16).to_be_bytes().to_vec();
        m.extend_from_slice(b);
        self.tcp.set_write_timeout(self.resta()?)?;
        self.tcp.write_all(&m)
    }
}

pub struct Canal {
    conexao: Conexao,
    cifra: TransportState,
    buf: Vec<u8>,
}

impl Canal {
    /// Lado do agente. Falha se quem responde não tiver a chave privada do app.
    pub fn iniciar(tcp: TcpStream, privada: &[u8], app: &[u8]) -> io::Result<Self> {
        let mut h = noise().prologue(PROLOGO).and_then(|b| b.local_private_key(privada)).and_then(|b| b.remote_public_key(app))
            .and_then(|b| b.build_initiator()).map_err(erro)?;
        let (mut c, mut buf) = abrir(tcp)?;
        let n = h.write_message(&[], &mut buf).map_err(erro)?;
        c.escrever(&buf[..n])?;
        h.read_message(&c.ler()?, &mut buf).map_err(erro)?;
        Self::pronto(c, h, buf)
    }

    /// Lado do app.
    pub fn aceitar(tcp: TcpStream, privada: &[u8]) -> io::Result<Self> {
        let mut h = noise().prologue(PROLOGO).and_then(|b| b.local_private_key(privada)).and_then(|b| b.build_responder()).map_err(erro)?;
        let (mut c, mut buf) = abrir(tcp)?;
        h.read_message(&c.ler()?, &mut buf).map_err(erro)?;
        let n = h.write_message(&[], &mut buf).map_err(erro)?;
        c.escrever(&buf[..n])?;
        Self::pronto(c, h, buf)
    }

    fn pronto(mut conexao: Conexao, h: HandshakeState, buf: Vec<u8>) -> io::Result<Self> {
        conexao.fim = Instant::now() + PRAZO;
        Ok(Self { conexao, cifra: h.into_transport_mode().map_err(erro)?, buf })
    }

    /// Chave pública do outro lado. No app, só está provada depois da primeira mensagem recebida.
    pub fn outro(&self) -> &[u8] {
        self.cifra.get_remote_static().unwrap_or_default()
    }

    pub fn enviar(&mut self, m: &[u8]) -> io::Result<()> {
        let n = self.cifra.write_message(m, &mut self.buf).map_err(erro)?;
        self.conexao.escrever(&self.buf[..n])
    }

    pub fn receber(&mut self) -> io::Result<Vec<u8>> {
        let n = self.cifra.read_message(&self.conexao.ler()?, &mut self.buf).map_err(erro)?;
        Ok(self.buf[..n].to_vec())
    }

    pub fn enviar_json(&mut self, m: &impl Serialize) -> io::Result<()> {
        self.enviar(&serde_json::to_vec(m)?)
    }

    pub fn receber_json<T: DeserializeOwned>(&mut self) -> io::Result<T> {
        Ok(serde_json::from_slice(&self.receber()?)?)
    }
}

fn abrir(tcp: TcpStream) -> io::Result<(Conexao, Vec<u8>)> {
    tcp.set_nodelay(true)?;
    Ok((Conexao { tcp, fim: Instant::now() + PRAZO_DO_APERTO }, vec![0; QUADRO]))
}

#[cfg(test)]
mod testes {
    use super::*;
    use std::{net::TcpListener, thread};

    fn par_tcp() -> (TcpStream, TcpStream) {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let a = TcpStream::connect(l.local_addr().unwrap()).unwrap();
        (a, l.accept().unwrap().0)
    }

    #[test]
    fn ida_e_volta_no_tamanho_maximo() {
        let (a, b) = par_tcp();
        let (agente, app) = (gerar().unwrap(), gerar().unwrap());
        let t = thread::spawn(move || {
            let mut c = Canal::aceitar(b, &app.privada).unwrap();
            let m = c.receber().unwrap();
            c.enviar(&m).unwrap();
            c.outro().to_vec()
        });
        let mut c = Canal::iniciar(a, &agente.privada, &app.publica).unwrap();
        let grande = vec![7; MAXIMO];
        c.enviar(&grande).unwrap();
        assert_eq!(c.receber().unwrap(), grande);
        assert_eq!(t.join().unwrap(), agente.publica);
        assert!(c.enviar(&vec![7; MAXIMO + 1]).is_err());
    }

    #[test]
    fn quem_nao_tem_a_chave_do_app_nao_conversa() {
        let (a, b) = par_tcp();
        let (agente, app, falso) = (gerar().unwrap(), gerar().unwrap(), gerar().unwrap());
        let t = thread::spawn(move || Canal::aceitar(b, &falso.privada).is_err());
        assert!(Canal::iniciar(a, &agente.privada, &app.publica).is_err());
        assert!(t.join().unwrap());
    }

    #[test]
    fn prazo_vale_mesmo_recebendo_aos_poucos() {
        let (mut a, b) = par_tcp();
        let t = thread::spawn(move || {
            while a.write_all(&[1]).is_ok() {
                thread::sleep(Duration::from_millis(50));
            }
        });
        let mut c = Conexao { tcp: b, fim: Instant::now() + Duration::from_millis(400) };
        assert_eq!(c.ler().unwrap_err().kind(), io::ErrorKind::TimedOut);
        drop(c);
        t.join().unwrap();
    }

    #[test]
    fn chave_em_texto() {
        let p = gerar().unwrap().publica;
        assert_eq!(de_hex(&hex(&p)).unwrap(), p);
        assert!(de_hex("abc").is_none() && de_hex(&"é".repeat(32)).is_none());
        assert_eq!(codigo(&[0xab, 0x12, 0xcd, 0x34, 0]), "ab12-cd34");
    }
}
