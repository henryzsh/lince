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
        [b, "remover", id] => println!("{}", abrir(b)?.remover(id.parse()?)?),
        _ => println!("central BANCO escutar ENDERECO | pcs | aprovar ID | remover ID"),
    }
    Ok(())
}
