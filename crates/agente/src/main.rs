mod ciclo;
mod envio;
mod fila;
mod servico;

use lince_agente::{eventos, saude, sistema};
use std::{error::Error, path::PathBuf, process::ExitCode, sync::mpsc, time::Duration};

const AJUDA: &str = "Lince: agente que mede a saúde deste PC.

  lince-agente testar PASTA [SEGUNDOS]  mede e grava em PASTA, sem instalar (Ctrl+C para parar)
  lince-agente testar PASTA SEGUNDOS ENDERECO CHAVE  mede e envia ao app, sem instalar
  lince-agente instalar [ENDERECO CHAVE]  instala ou atualiza o serviço (administrador)
  lince-agente remover                  remove o serviço e as medições (administrador)";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let r: Result<(), Box<dyn Error>> = match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["testar", pasta] => testar(pasta, "60", None),
        ["testar", pasta, segundos] => testar(pasta, segundos, None),
        ["testar", pasta, segundos, endereco, chave] => testar(pasta, segundos, Some((endereco, chave))),
        ["instalar"] => servico::instalar(None),
        ["instalar", endereco, chave] => servico::instalar(Some((endereco, chave))),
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

fn testar(pasta: &str, segundos: &str, app: Option<(&str, &str)>) -> Result<(), Box<dyn Error>> {
    let intervalo = Duration::from_secs(segundos.parse().ok().filter(|s| *s > 0).ok_or("SEGUNDOS precisa ser um número maior que zero")?);
    let pasta = PathBuf::from(pasta);
    let mut agente = ciclo::Agente::novo(&pasta)?;
    if let Some((endereco, chave)) = app {
        let (endereco, chave) = envio::conferir(endereco, chave)?;
        println!("Código deste PC: {}", envio::Destino::gravar(&pasta, endereco, chave)?.codigo());
    }
    envio::iniciar(pasta, intervalo);
    let (_avisa, parar) = mpsc::channel();
    agente.rodar(parar, intervalo);
    Ok(())
}
