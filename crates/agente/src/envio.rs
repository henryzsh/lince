//! Entrega ao app o que está na fila. Só conexões de saída; a única coisa que o app responde é o que já recebeu.
use crate::fila::Fila;
use destoa_comum::{canal::{self, Canal}, Lote, Ola, Resposta, PORTA, VERSAO};
use serde::{Deserialize, Serialize};
use std::{fs, io, net::{TcpStream, ToSocketAddrs}, path::{Path, PathBuf}, thread, time::Duration};

const ARQUIVO: &str = "destino.json";

/// Com quem falar e a identidade deste PC.
#[derive(Serialize, Deserialize, Clone)]
pub struct Destino {
    pub endereco: String,
    app: String,
    privada: String,
    publica: String,
}

#[derive(Debug, PartialEq)]
pub enum Situacao {
    Aguardando,
    AppAntigo,
    EmDia,
}

fn erro(e: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, e)
}

/// Confere o que o técnico digitou e completa a porta.
pub fn conferir(endereco: &str, chave: &str) -> Result<(String, String), String> {
    let app = canal::de_hex(chave).ok_or("a chave do app precisa ter 64 letras e números, como aparece no app")?;
    let (nome, porta) = endereco.split_once(':').unwrap_or((endereco, ""));
    let porta = if porta.is_empty() { Some(PORTA) } else { porta.parse().ok() };
    match porta {
        Some(p) if !nome.is_empty() => Ok((format!("{nome}:{p}"), canal::hex(&app))),
        _ => Err("o endereço precisa ser o nome do PC do técnico, com ou sem :porta".into()),
    }
}

impl Destino {
    /// Troca o app e mantém a identidade do PC, se já houver uma.
    pub fn gravar(dados: &Path, endereco: String, app: String) -> io::Result<Self> {
        let (privada, publica) = match Self::ler(dados) {
            Ok(Some(d)) => (d.privada, d.publica),
            // Arquivo estragado não tem conserto: nova identidade, nova aprovação.
            _ => {
                let p = canal::gerar()?;
                (canal::hex(&p.privada), canal::hex(&p.publica))
            }
        };
        let d = Self { endereco, app, privada, publica };
        let tmp = dados.join("destino.tmp");
        fs::write(&tmp, serde_json::to_vec(&d)?)?;
        fs::rename(tmp, dados.join(ARQUIVO))?;
        Ok(d)
    }

    pub fn ler(dados: &Path) -> io::Result<Option<Self>> {
        match fs::read(dados.join(ARQUIVO)) {
            Ok(b) => Ok(Some(serde_json::from_slice(&b)?)),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e),
        }
    }

    pub fn codigo(&self) -> String {
        canal::de_hex(&self.publica).map_or("?".into(), |p| canal::codigo(&p))
    }
}

/// Em linha de execução própria: rede lenta não pode atrasar as medições.
pub fn iniciar(dados: PathBuf, intervalo: Duration) {
    thread::spawn(move || {
        thread::sleep(intervalo.min(Duration::from_secs(10))); // depois da primeira medição
        loop {
            let r = Destino::ler(&dados).and_then(|d| d.map(|d| enviar(&dados, &d)).transpose());
            if let Err(e) = &r {
                eprintln!("não enviei: {e}");
            }
            // Fora do escritório o app não responde: insistir todo minuto só gastaria bateria.
            thread::sleep(if r.is_ok() { intervalo } else { intervalo * 5 });
        }
    });
}

/// Uma conversa: manda tudo o que o app ainda não tem.
pub fn enviar(dados: &Path, d: &Destino) -> io::Result<Situacao> {
    let (privada, app) = canal::de_hex(&d.privada).zip(canal::de_hex(&d.app)).ok_or_else(|| erro("destino.json ilegível: instale de novo"))?;
    let fila = Fila::nova(dados.join("medicoes"))?;
    let dias: Vec<String> = fila.dias()?.iter().filter_map(|p| Some(p.file_stem()?.to_str()?.to_owned())).collect();
    let mut c = Canal::iniciar(conectar(&d.endereco)?, &privada, &app)?;
    c.enviar_json(&Ola { versao: VERSAO, nome: std::env::var("COMPUTERNAME").unwrap_or_else(|_| "sem nome".into()), dias: dias.clone() })?;
    let posicoes = match c.receber_json()? {
        Resposta::Aguardando => return Ok(Situacao::Aguardando),
        Resposta::AppAntigo => return Ok(Situacao::AppAntigo),
        Resposta::Aprovado { posicoes } if posicoes.len() == dias.len() => posicoes,
        _ => return Err(erro("resposta inesperada do app")),
    };
    for (dia, mut de) in dias.into_iter().zip(posicoes) {
        loop {
            let trecho = match fila.trecho(&dia, de) {
                Err(e) if e.kind() == io::ErrorKind::NotFound => break, // a limpeza apagou este dia agora
                r => r?,
            };
            if trecho.is_empty() {
                break;
            }
            let mut m = serde_json::to_vec(&Lote { dia: dia.clone(), de })?;
            m.push(b'\n');
            m.extend_from_slice(&trecho);
            c.enviar(&m)?;
            if c.receber_json::<Resposta>()? != Resposta::Recebido {
                return Err(erro("o app não confirmou o lote"));
            }
            de += trecho.len() as u64;
        }
    }
    Ok(Situacao::EmDia)
}

fn conectar(endereco: &str) -> io::Result<TcpStream> {
    let mut lista: Vec<_> = endereco.to_socket_addrs()?.collect();
    lista.sort_by_key(|a| a.is_ipv6()); // o app escuta em IPv4
    let mut ultimo = erro("nome do PC do técnico não encontrado");
    for a in lista {
        match TcpStream::connect_timeout(&a, Duration::from_secs(5)) {
            Ok(t) => return Ok(t),
            Err(e) => ultimo = e,
        }
    }
    Err(ultimo)
}

#[cfg(test)]
mod testes {
    use super::*;
    use destoa_central::Central;
    use destoa_comum::{Registro, Uso};
    use std::{io::{Read, Write}, net::{Shutdown, TcpListener}, sync::Arc};

    struct Cena {
        pasta: PathBuf,
        central: Arc<Central>,
        destino: Destino,
        porta: String,
    }

    fn cena(n: &str) -> Cena {
        let pasta = std::env::temp_dir().join(format!("destoa-envio-{n}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&pasta);
        fs::create_dir_all(pasta.join("medicoes")).unwrap();
        let central = Arc::new(Central::abrir(&pasta.join("central.db")).unwrap());
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let porta = l.local_addr().unwrap().to_string();
        thread::spawn({ let c = central.clone(); move || c.escutar(l) });
        let (e, k) = conferir(&porta, &central.chave_publica()).unwrap();
        let destino = Destino::gravar(&pasta, e, k).unwrap();
        Cena { pasta, central, destino, porta }
    }

    impl Cena {
        fn grava(&self, dia: &str, ts: std::ops::Range<i64>) {
            let mut b = vec![];
            for t in ts {
                b.push(b'\n');
                serde_json::to_writer(&mut b, &Registro::Uso(Uso { t, mem: Some(50), cpu: Some(1), disco: None })).unwrap();
                b.push(b'\n');
                serde_json::to_writer(&mut b, &Registro::Programas { t, lista: vec![] }).unwrap();
                b.push(b'\n');
            }
            fs::OpenOptions::new().create(true).append(true).open(self.pasta.join("medicoes").join(format!("{dia}.jsonl"))).unwrap().write_all(&b).unwrap();
        }
        fn aprova(&self) {
            assert_eq!(self.envia().unwrap(), Situacao::Aguardando);
            self.central.aprovar(self.central.pcs().unwrap()[0].id).unwrap();
        }
        fn envia(&self) -> io::Result<Situacao> {
            enviar(&self.pasta, &self.destino)
        }
        /// (usos, programas, posições)
        fn guardados(&self) -> (i64, i64, i64) {
            self.central.contagem().unwrap()
        }
    }

    #[test]
    fn so_envia_depois_de_aprovado_e_nao_repete() {
        let c = cena("aprova");
        c.grava("2026-12-29", 0..3000); // vários lotes
        c.aprova();
        assert_eq!(c.guardados(), (0, 0, 0));
        let pc = c.central.pcs().unwrap().remove(0);
        assert_eq!(pc.codigo, c.destino.codigo());
        assert_eq!(c.envia().unwrap(), Situacao::EmDia);
        assert_eq!(c.envia().unwrap(), Situacao::EmDia);
        assert_eq!(c.guardados(), (3000, 3000, 1));
        c.grava("2026-12-29", 3000..3010);
        c.grava("2026-12-30", 3010..3020);
        c.envia().unwrap();
        assert_eq!(c.guardados(), (3020, 3020, 2));
    }

    #[test]
    fn dia_com_relogio_adiantado_nao_trava_os_seguintes() {
        let c = cena("futuro");
        c.aprova();
        c.grava("2031-01-01", 0..5);
        c.envia().unwrap();
        c.grava("2026-12-30", 5..10);
        c.envia().unwrap();
        assert_eq!(c.guardados(), (10, 10, 2));
    }

    /// Passa os bytes adiante e corta a conexão depois de `limite`, contando os dois sentidos.
    fn rede_ruim(destino: &str, limite: usize) -> String {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let aqui = l.local_addr().unwrap().to_string();
        let destino = destino.to_owned();
        thread::spawn(move || {
            let a = l.accept().unwrap().0;
            let b = TcpStream::connect(destino).unwrap();
            let total = Arc::new(std::sync::atomic::AtomicUsize::new(0));
            for (mut de, mut para) in [(a.try_clone().unwrap(), b.try_clone().unwrap()), (b, a)] {
                let total = total.clone();
                thread::spawn(move || {
                    let mut buf = [0; 512];
                    while let Ok(n) = de.read(&mut buf) {
                        let antes = total.fetch_add(n, std::sync::atomic::Ordering::SeqCst);
                        let passa = n.min(limite.saturating_sub(antes));
                        if n == 0 || para.write_all(&buf[..passa]).is_err() || passa < n {
                            break;
                        }
                    }
                    let _ = (de.shutdown(Shutdown::Both), para.shutdown(Shutdown::Both));
                });
            }
        });
        aqui
    }

    #[test]
    fn rede_caindo_nao_perde_nem_repete() {
        let c = cena("rede");
        c.aprova();
        c.grava("2026-12-30", 0..2500);
        let mut quedas = 0;
        // Do aperto de mãos até depois da confirmação de um lote, em pontos variados.
        for limite in (1..75_000).step_by(1777) {
            let d = Destino { endereco: rede_ruim(&c.porta, limite), ..c.destino.clone() };
            quedas += enviar(&c.pasta, &d).is_err() as u32;
        }
        assert!(quedas > 30, "a rede ruim quase não caiu: {quedas}");
        c.envia().unwrap();
        assert_eq!(c.guardados(), (2500, 2500, 1));
    }

    #[test]
    fn queda_entre_gravar_e_confirmar_nao_repete() {
        let c = cena("confirma");
        c.aprova();
        let (mut gravou_sem_confirmar, mut t) = (0, 0);
        // A confirmação ocupa 28 bytes: de 9 em 9, alguns cortes caem dentro dela.
        for limite in (300..1500).step_by(9) {
            c.envia().unwrap(); // sem pendência, o tamanho da conversa é sempre o mesmo
            c.grava("2026-12-30", t..t + 1);
            t += 1;
            let d = Destino { endereco: rede_ruim(&c.porta, limite), ..c.destino.clone() };
            if enviar(&c.pasta, &d).is_err() {
                thread::sleep(Duration::from_millis(5));
                gravou_sem_confirmar += (c.guardados().0 == t) as u32;
            }
        }
        assert!(gravou_sem_confirmar > 0);
        c.envia().unwrap();
        assert_eq!(c.guardados(), (t, t, 1));
    }

    #[test]
    fn app_impostor_nao_recebe_nada() {
        let (c, falso) = (cena("certo"), cena("falso"));
        c.grava("2026-12-30", 0..5);
        let d = Destino { endereco: falso.porta.clone(), ..c.destino.clone() };
        assert!(enviar(&c.pasta, &d).is_err());
        assert!(falso.central.pcs().unwrap().is_empty());
    }

    #[test]
    fn lixo_nao_derruba_o_app_e_pc_removido_volta_a_pedir() {
        let c = cena("lixo");
        for lixo in [&b"GET / HTTP/1.1\r\n\r\n"[..], &[0, 0], &[0xff; 5000], &[]] {
            TcpStream::connect(&c.porta).unwrap().write_all(lixo).unwrap();
        }
        c.aprova();
        c.grava("2026-12-30", 0..5);
        c.envia().unwrap();
        c.central.remover(c.central.pcs().unwrap()[0].id).unwrap();
        assert_eq!(c.envia().unwrap(), Situacao::Aguardando);
        assert_eq!(c.guardados(), (0, 0, 0));
    }

    #[test]
    fn destino() {
        let k = "ab".repeat(32);
        assert_eq!(conferir("PC-TI", &k).unwrap().0, "PC-TI:4780");
        assert_eq!(conferir("PC-TI:99", &k).unwrap().0, "PC-TI:99");
        assert!(conferir("", &k).is_err() && conferir("PC:porta", &k).is_err() && conferir("PC-TI", "abc").is_err());
        let c = cena("destino");
        let outro = Destino::gravar(&c.pasta, "novo:1".into(), k).unwrap();
        assert_eq!(outro.codigo(), c.destino.codigo());
    }
}
