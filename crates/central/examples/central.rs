//! Central sem telas, para testar: `cargo run -p destoa-central --example central -- BANCO escutar 0.0.0.0:4780`
use destoa_central::Central;
use std::{error::Error, net::TcpListener, path::Path, sync::Arc};

fn main() -> Result<(), Box<dyn Error>> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let abrir = |b: &str| Central::abrir(Path::new(b));
    match a.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        [b, "escutar", endereco] => {
            let c = Arc::new(abrir(b)?);
            println!("chave {}", c.chave_publica());
            c.limpar(destoa_central::agora())?;
            c.escutar(TcpListener::bind(endereco)?);
        }
        [b, "pcs"] => {
            for p in abrir(b)?.pcs()? {
                println!("{p:?}");
            }
            println!("usos, outros registros, dias: {:?}", abrir(b)?.contagem()?);
        }
        [b, "aprovar", id] => println!("{}", abrir(b)?.aprovar(id.parse()?)?),
        [b, "diagnostico", id] => {
            let fuso = time::UtcOffset::current_local_offset()?.whole_seconds().into();
            let d = abrir(b)?.diagnosticar(id.parse()?, destoa_central::agora(), fuso)?;
            println!("{} minutos medidos", d.minutos_medidos);
            for p in &d.problemas {
                println!("\n[{:?}, {:?}] {}\n  {}\n  O que fazer: {}\n  Técnico: {}", p.nivel, p.confianca, p.titulo, p.simples, p.faca.as_deref().unwrap_or("-"), p.porque);
            }
            println!("\nLinha do tempo:");
            for o in &d.linha_do_tempo {
                let t = time::OffsetDateTime::from_unix_timestamp(o.t + fuso)?;
                println!("{:02}/{:02} {:02}:{:02}{} [{:?}] {}: {} ({})", t.day(), u8::from(t.month()), t.hour(), t.minute(), if o.aproximado { " (aprox.)" } else { "" },
                    o.explicacao.confianca, o.explicacao.titulo, o.explicacao.simples, o.explicacao.porque);
            }
        }
        [b, "remover", id] => println!("{}", abrir(b)?.remover(id.parse()?)?),
        _ => println!("central BANCO escutar ENDERECO | pcs | aprovar ID | diagnostico ID | remover ID"),
    }
    Ok(())
}
