//! Medições em disco: um arquivo por dia, uma linha JSON por registro.
use destoa_comum::Registro;
use std::{fs, io::{self, Write}, path::PathBuf};
use time::{Date, Duration, OffsetDateTime};

const DIAS: i64 = 14;
const LIMITE: u64 = 20 * 1024 * 1024;

pub struct Fila {
    pasta: PathBuf,
    limite: u64,
}

fn nome(d: Date) -> String {
    format!("{:04}-{:02}-{:02}.jsonl", d.year(), u8::from(d.month()), d.day())
}

impl Fila {
    pub fn nova(pasta: PathBuf) -> io::Result<Self> {
        fs::create_dir_all(&pasta)?;
        Ok(Self { pasta, limite: LIMITE })
    }

    pub fn gravar(&self, registros: &[Registro]) -> io::Result<()> {
        if registros.is_empty() {
            return Ok(());
        }
        // Começa com quebra de linha: se o PC caiu no meio da última gravação, a linha cortada não estraga esta.
        let mut texto = vec![b'\n'];
        for r in registros {
            serde_json::to_writer(&mut texto, r)?;
            texto.push(b'\n');
        }
        let hoje = OffsetDateTime::now_utc().date();
        let mut f = fs::OpenOptions::new().create(true).append(true).open(self.pasta.join(nome(hoje)))?;
        f.write_all(&texto)?;
        f.sync_data() // o minuto antes de um congelamento é o que mais interessa
    }

    /// Dias guardados, do mais antigo ao mais novo.
    pub fn dias(&self) -> io::Result<Vec<PathBuf>> {
        let mut v: Vec<_> = fs::read_dir(&self.pasta)?
            .filter_map(|e| Some(e.ok()?.path()))
            .filter(|p| p.extension().is_some_and(|x| x == "jsonl"))
            .collect();
        v.sort();
        Ok(v)
    }

    /// Apaga dias com mais de 14 dias e, se passar de 20 MB, os mais antigos. O dia atual sempre fica.
    pub fn limpar(&self, hoje: Date) -> io::Result<()> {
        let corte = nome(hoje - Duration::days(DIAS));
        let atual = nome(hoje);
        let mut dias = self.dias()?;
        let mut total: u64 = dias.iter().filter_map(|p| Some(fs::metadata(p).ok()?.len())).sum();
        dias.retain(|p| p.file_name().is_some_and(|n| n != atual.as_str()));
        for p in dias {
            let velho = p.file_name().is_some_and(|n| *n.to_string_lossy() < *corte);
            if velho || total > self.limite {
                total -= fs::metadata(&p)?.len();
                fs::remove_file(&p)?;
            }
        }
        Ok(())
    }
}

#[cfg(test)] // o envio ao app (etapa 2) vai usar
/// Lê um dia, pulando linhas cortadas ou ilegíveis.
pub fn ler_dia(arquivo: &std::path::Path) -> io::Result<Vec<Registro>> {
    let bytes = fs::read(arquivo)?;
    Ok(bytes.split(|b| *b == b'\n').filter_map(|l| serde_json::from_slice(l).ok()).collect())
}

#[cfg(test)]
mod testes {
    use super::*;
    use destoa_comum::Uso;
    use time::Month;

    fn fila(n: &str) -> Fila {
        let p = std::env::temp_dir().join(format!("destoa-fila-{n}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&p);
        Fila::nova(p).unwrap()
    }
    fn uso(t: i64) -> Registro {
        Registro::Uso(Uso { t, mem: Some(50), cpu: None, disco: Some(0) })
    }
    fn dia(d: u8) -> Date {
        Date::from_calendar_date(2026, Month::December, d).unwrap()
    }

    #[test]
    fn linha_cortada_nao_perde_o_resto() {
        let f = fila("cortada");
        f.gravar(&[uso(1), uso(2)]).unwrap();
        let arq = f.dias().unwrap().remove(0);
        fs::OpenOptions::new().append(true).open(&arq).unwrap().write_all(b"{\"tipo\":\"uso\",\"t\":3,\"me").unwrap();
        f.gravar(&[uso(4)]).unwrap();
        assert_eq!(ler_dia(&arq).unwrap(), vec![uso(1), uso(2), uso(4)]);
    }

    #[test]
    fn apaga_por_idade() {
        let f = fila("idade");
        for d in [10, 16, 17, 30] {
            fs::write(f.pasta.join(nome(dia(d))), "x").unwrap();
        }
        f.limpar(dia(30)).unwrap();
        let v: Vec<_> = f.dias().unwrap().iter().map(|p| p.file_name().unwrap().to_owned()).collect();
        assert_eq!(v, ["2026-12-16.jsonl", "2026-12-17.jsonl", "2026-12-30.jsonl"]);
    }

    #[test]
    fn apaga_por_tamanho_mas_nunca_o_dia_atual() {
        let mut f = fila("tamanho");
        f.limite = 25;
        for d in [28, 29, 30] {
            fs::write(f.pasta.join(nome(dia(d))), [b'x'; 10]).unwrap();
        }
        f.limpar(dia(30)).unwrap();
        assert_eq!(f.dias().unwrap().len(), 2);
        f.limite = 1;
        f.limpar(dia(30)).unwrap();
        assert!(f.dias().unwrap()[0].ends_with("2026-12-30.jsonl"));
    }
}
