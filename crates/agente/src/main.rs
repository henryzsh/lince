mod ciclo;
mod eventos;
mod fila;
mod saude;
mod servico;
mod sistema;

use std::{error::Error, path::PathBuf, process::ExitCode, sync::mpsc, time::Duration};

const AJUDA: &str = "Destoa: agente que mede a saúde deste PC.

  destoa-agente testar PASTA [SEGUNDOS]  mede e grava em PASTA, sem instalar (Ctrl+C para parar)
  destoa-agente instalar                 instala o serviço (administrador)
  destoa-agente remover                  remove o serviço e as medições (administrador)";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let r: Result<(), Box<dyn Error>> = match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["testar", pasta] => testar(pasta, "60"),
        ["testar", pasta, segundos] => testar(pasta, segundos),
        ["instalar"] => servico::instalar(),
        ["remover"] => servico::remover(),
        ["servico"] => servico::rodar(),
        _ => {
            println!("{AJUDA}");
            return ExitCode::from(2);
        }
    };
    match r {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("Erro: {e}");
            ExitCode::FAILURE
        }
    }
}

fn testar(pasta: &str, segundos: &str) -> Result<(), Box<dyn Error>> {
    let segundos: u64 = segundos.parse().ok().filter(|s| *s > 0).ok_or("SEGUNDOS precisa ser um número maior que zero")?;
    let (_avisa, parar) = mpsc::channel();
    ciclo::Agente::novo(&PathBuf::from(pasta))?.rodar(parar, Duration::from_secs(segundos));
    Ok(())
}
