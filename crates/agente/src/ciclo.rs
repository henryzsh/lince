//! Decide o que ler a cada minuto.
use crate::{eventos::{self, Posicao}, fila::Fila, saude, sistema::Medidor};
use lince_comum::Registro;
use std::{fs, io, path::{Path, PathBuf}, sync::mpsc::{Receiver, RecvTimeoutError}, time::Duration};
use time::OffsetDateTime;

pub struct Agente {
    medidor: Medidor,
    fila: Fila,
    arquivo_posicao: PathBuf,
    posicao: Posicao,
    minuto: u64,
}

/// (programas e eventos, saúde)
fn tarefas(minuto: u64) -> (bool, bool) {
    (minuto % 5 == 0, minuto % 360 == 0)
}

impl Agente {
    pub fn novo(pasta: &Path) -> io::Result<Self> {
        let arquivo_posicao = pasta.join("posicao.json");
        let posicao = fs::read(&arquivo_posicao).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        Ok(Self { medidor: Medidor::novo(), fila: Fila::nova(pasta.join("medicoes"))?, arquivo_posicao, posicao, minuto: 0 })
    }

    pub fn passo(&mut self) -> io::Result<()> {
        let (cinco, seis_horas) = tarefas(self.minuto);
        self.minuto += 1;
        let uso = self.medidor.uso();
        let mut lote = vec![];
        let mut nova = self.posicao.clone();
        if cinco {
            lote.push(Registro::Programas { t: uso.t, lista: self.medidor.programas() });
            lote.extend(eventos::ler_novos(&mut nova).into_iter().map(Registro::Evento));
        }
        lote.push(Registro::Uso(uso));
        if seis_horas {
            lote.push(Registro::Saude(saude::ler()));
        }
        self.fila.gravar(&lote)?;
        // Só depois de gravar: se cair no meio, repete um evento em vez de perder.
        if nova != self.posicao {
            let tmp = self.arquivo_posicao.with_extension("tmp");
            fs::write(&tmp, serde_json::to_vec(&nova)?)?;
            fs::rename(&tmp, &self.arquivo_posicao)?;
            self.posicao = nova;
        }
        if seis_horas {
            self.fila.limpar(OffsetDateTime::now_utc().date())?;
        }
        Ok(())
    }

    /// Roda até receber o aviso de parar. Depois de uma suspensão faz uma leitura só, sem acumular atrasadas.
    pub fn rodar(&mut self, parar: Receiver<()>, intervalo: Duration) {
        // A primeira medição precisa de alguns segundos de janela, senão a porcentagem sai exagerada.
        if parar.recv_timeout(intervalo.min(Duration::from_secs(5))) != Err(RecvTimeoutError::Timeout) {
            return;
        }
        loop {
            // Disco cheio ou arquivo preso não pode derrubar o agente: tenta de novo no próximo minuto.
            if let Err(e) = self.passo() {
                eprintln!("não gravei esta medição: {e}");
            }
            if parar.recv_timeout(intervalo) != Err(RecvTimeoutError::Timeout) {
                return;
            }
        }
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::fila::ler_dia;

    #[test]
    fn agenda() {
        assert_eq!(tarefas(0), (true, true));
        assert_eq!(tarefas(1), (false, false));
        assert_eq!(tarefas(5), (true, false));
        assert_eq!(tarefas(360), (true, true));
    }

    #[test]
    fn limpeza_que_falha_nao_perde_a_medicao() {
        let p = std::env::temp_dir().join(format!("lince-ciclo-limpeza-{}", std::process::id()));
        let _ = fs::remove_dir_all(&p);
        // Uma pasta com nome de dia antigo não sai com remove_file.
        fs::create_dir_all(p.join("medicoes").join("2020-01-01.jsonl")).unwrap();
        fs::write(p.join("medicoes").join("2020-01-02.jsonl"), "x").unwrap();
        let _ = Agente::novo(&p).unwrap().passo();
        let dias = Fila::nova(p.join("medicoes")).unwrap().dias().unwrap();
        assert_eq!(dias.len(), 2, "o outro dia antigo sai: {dias:?}");
        assert!(ler_dia(&dias[1]).unwrap().iter().any(|r| matches!(r, Registro::Saude(_))));
        fs::remove_dir_all(p).unwrap();
    }

    #[test]
    fn grava_e_nao_repete_eventos_ao_reiniciar() {
        let p = std::env::temp_dir().join(format!("lince-ciclo-{}", std::process::id()));
        let _ = fs::remove_dir_all(&p);
        Agente::novo(&p).unwrap().passo().unwrap();
        let conta = || {
            let d = Fila::nova(p.join("medicoes")).unwrap().dias().unwrap();
            let r: Vec<_> = d.iter().flat_map(|a| ler_dia(a).unwrap()).collect();
            (r.iter().filter(|r| matches!(r, Registro::Evento(_))).count(), r.iter().filter(|r| matches!(r, Registro::Saude(_))).count())
        };
        let (eventos, _) = conta();
        Agente::novo(&p).unwrap().passo().unwrap();
        assert_eq!(conta(), (eventos, 2));
    }
}
