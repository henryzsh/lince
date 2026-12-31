//! O uso deste PC por minuto, em 7 dias, para a tela Histórico, e os avisos de limite. Fica num arquivo da pessoa e nunca é enviado.
use crate::{leitura::Gpu, windows_api::{ajuste, mudar_ajuste, notificar, rede}};
use lince_agente::{eventos, sistema::{agora, Medidor}};
use lince_central::{regras::Regras, Evento, Falha, Uso};
use std::{collections::{BTreeMap, VecDeque}, fs, io::Write as _, path::Path, sync::{Arc, Mutex}, thread, time::{Duration, Instant}};

const DIAS: i64 = 7;
/// Meia hora no limite: um programa abrindo não conta.
const TEMPO_NO_LIMITE: usize = 30;

/// CPU, memória, disco, rede (MB por segundo) e GPU. `None` é "não medido", nunca zero.
#[derive(Clone, Debug, PartialEq)]
pub struct Ponto { pub t: i64, pub v: [Option<f32>; 5] }

impl Ponto {
    pub fn de(u: &Uso, rede: Option<f32>, gpu: Option<f32>) -> Self {
        let p = |x: Option<u8>| x.map(f32::from);
        Self { t: u.t, v: [p(u.cpu), p(u.mem), p(u.disco), rede, gpu] }
    }
    pub fn uso(&self) -> Uso {
        let p = |x: Option<f32>| x.map(|v| v.round() as u8);
        Uso { t: self.t, cpu: p(self.v[0]), mem: p(self.v[1]), disco: p(self.v[2]) }
    }
    fn linha(&self) -> String {
        self.v.iter().fold(self.t.to_string(), |a, v| a + ";" + &v.map_or(String::new(), |v| format!("{v:.2}"))) + "\n"
    }
    fn ler(l: &str) -> Option<Self> {
        let mut p = l.split(';');
        let t = p.next()?.parse().ok()?;
        let mut v = [None; 5];
        for x in &mut v { let c = p.next()?; *x = if c.is_empty() { None } else { Some(c.parse().ok().filter(|n: &f32| n.is_finite())?) }; }
        p.next().is_none().then_some(Self { t, v })
    }
}

/// Uma parte estragada do arquivo só perde as linhas dela.
fn ler_arquivo(arquivo: &Path) -> std::io::Result<Vec<Ponto>> {
    match fs::read(arquivo) {
        Ok(b) => Ok(String::from_utf8_lossy(&b).lines().filter_map(Ponto::ler).collect()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(vec![]),
        Err(e) => Err(e),
    }
}

/// Junta as medidas em `quantos` trechos iguais até agora. Trecho sem medida é um buraco, nunca zero.
pub fn trechos(pontos: impl Iterator<Item = (i64, Option<f32>)>, agora: i64, segundos: i64, quantos: usize) -> Vec<Option<f64>> {
    let (inicio, cada) = (agora - segundos, segundos / quantos as i64);
    let mut soma = vec![(0f64, 0u32); quantos];
    for (t, v) in pontos {
        let (Some(v), true) = (v, t > inicio && t <= agora) else { continue };
        let s = &mut soma[(((t - inicio) / cada) as usize).min(quantos - 1)];
        *s = (s.0 + v as f64, s.1 + 1);
    }
    soma.into_iter().map(|(s, n)| (n > 0).then(|| s / n as f64)).collect()
}

/// Os três limites que a pessoa liga ou desliga em Componentes: o nome do ajuste, o título e a explicação.
pub const LIMITES: [(&str, &str, &str); 3] = [
    ("AvisarMemoria", "Avisar quando faltar memória", "Acima de 90% por meia hora seguida."),
    ("AvisarDisco", "Avisar quando o disco não der conta", "Acima de 90% por meia hora seguida."),
    ("AvisarFalhas", "Avisar quando um programa travar muito", "3 vezes ou mais em 7 dias."),
];

/// Todos os últimos minutos acima de 90%, sem falha na medição.
fn no_limite(pontos: &VecDeque<Ponto>, qual: usize, agora: i64) -> bool {
    pontos.len() >= TEMPO_NO_LIMITE && pontos.iter().rev().take(TEMPO_NO_LIMITE).all(|p| p.v[qual].is_some_and(|v| v > 90.)) && agora - pontos[pontos.len() - TEMPO_NO_LIMITE].t < (TEMPO_NO_LIMITE as i64 + 5) * 60
}

/// O programa que mais travou em 7 dias, se passou de 3 vezes.
fn trava_muito(eventos: &[Evento], agora: i64) -> Option<(String, usize)> {
    let mut m = BTreeMap::new();
    for e in eventos.iter().filter(|e| e.t >= agora - DIAS * 86400 && matches!(e.falha, Falha::ParouDeResponder | Falha::FechouComErro)) {
        if let Some(p) = e.programas.first().filter(|p| !p.is_empty()) { m.entry(p.to_lowercase()).or_insert((p.clone(), 0)).1 += 1; }
    }
    m.into_values().max_by_key(|x| x.1).filter(|x| x.1 >= 3)
}

#[derive(Default)]
pub struct Historico(Mutex<VecDeque<Ponto>>);

impl Historico {
    pub fn com(pontos: impl IntoIterator<Item = Ponto>) -> Self {
        Self(Mutex::new(pontos.into_iter().collect()))
    }
    pub fn ver<R>(&self, f: impl FnOnce(&VecDeque<Ponto>) -> R) -> R {
        f(&self.0.lock().unwrap_or_else(|e| e.into_inner()))
    }

    /// Mede uma vez por minuto enquanto o Lince estiver aberto, com ou sem janela.
    pub fn guardar(self: Arc<Self>, pasta: &Path) {
        let arquivo = pasta.join("uso.txt");
        let velho = |t: i64| t < agora() - DIAS * 86400;
        let lidos = ler_arquivo(&arquivo);
        {
            *self.0.lock().unwrap_or_else(|e| e.into_inner()) = lidos.iter().flatten().filter(|p| !velho(p.t)).cloned().collect();
        }
        // Sem conseguir ler, regravar apagaria o que está lá.
        let leu = lidos.inspect_err(|e| eprintln!("não li o histórico: {e}")).is_ok();
        thread::spawn(move || {
            let (mut m, gpu, mut bytes, mut quando) = (Medidor::novo(), Gpu::nova(), rede().0, Instant::now());
            for minuto in 0u64.. {
                if leu && minuto % 1440 == 0 {
                    let tudo: String = self.ver(|p| p.iter().map(Ponto::linha).collect());
                    // Troca de uma vez: se o PC cair no meio, sobra o arquivo antigo.
                    let novo = arquivo.with_extension("tmp");
                    if let Err(e) = fs::write(&novo, tudo).and_then(|_| fs::rename(&novo, &arquivo)) { eprintln!("não arrumei o histórico: {e}"); }
                }
                if minuto % 60 == 10 { avisar_travamentos(); }
                thread::sleep(Duration::from_secs(60));
                let (b, s) = (rede().0, quando.elapsed().as_secs_f64());
                quando = Instant::now();
                // Depois de uma suspensão, a média não vale para um minuto só.
                let atrasou = s > 180.;
                let r = (b.saturating_sub(bytes) as f64 / s / 1048576.) as f32;
                bytes = b;
                let p = Ponto::de(&m.uso(), Some(r), gpu.as_ref().and_then(Gpu::total).map(|v| v as f32));
                if atrasou { continue; }
                let gravou = fs::OpenOptions::new().create(true).append(true).open(&arquivo).and_then(|mut f| f.write_all(p.linha().as_bytes()));
                if let Err(e) = gravou { eprintln!("não gravei o histórico: {e}"); }
                let (memoria, disco) = {
                    let mut l = self.0.lock().unwrap_or_else(|e| e.into_inner());
                    l.push_back(p);
                    while l.front().is_some_and(|p| velho(p.t)) { l.pop_front(); }
                    (no_limite(&l, 1, agora()), no_limite(&l, 2, agora()))
                };
                if memoria { avisar(0, "Falta memória neste PC", "Ela está acima de 90% há meia hora. Clique para ver o que fechar."); }
                if disco { avisar(1, "O disco não está dando conta", "Ele trabalha acima de 90% há meia hora. Clique para ver qual programa mais usa."); }
            }
        });
    }
}

/// O mesmo aviso não volta por 7 dias.
fn avisar(qual: usize, titulo: &str, texto: &str) {
    let nome = LIMITES[qual].0;
    let (dia, visto) = ((agora() / 86400) as u32, format!("{nome}Dia"));
    if ajuste(nome, 1) == 0 || dia < ajuste(&visto, 0) + DIAS as u32 { return; }
    match notificar(titulo, texto, "este") {
        Ok(()) => { let _ = mudar_ajuste(&visto, dia); }
        Err(e) => eprintln!("não mostrei o aviso: {e}"),
    }
}

fn avisar_travamentos() {
    if ajuste(LIMITES[2].0, 1) == 0 { return; }
    let eventos = eventos::ler_novos(&mut Default::default());
    if let (Some((p, q)), Ok(r)) = (trava_muito(&eventos, agora()), Regras::embutidas()) {
        avisar(2, &format!("{} travou {q} vezes em 7 dias", r.nomes.programa(&p)), "Clique para ver a causa e o que fazer.");
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn guarda_e_le_a_mesma_medida() {
        let p = Ponto { t: 1_800_000_000, v: [Some(12.), Some(61.5), None, Some(0.25), None] };
        assert_eq!(Ponto::ler(p.linha().trim_end()), Some(p));
        assert_eq!([Ponto::ler(""), Ponto::ler("12;3"), Ponto::ler("1;2;3;4;5;6;7"), Ponto::ler("1;x;;;;")], [None, None, None, None]);
    }

    #[test]
    fn arquivo_estragado_nao_perde_o_resto() {
        let d = std::env::temp_dir().join(format!("lince-uso-{}", std::process::id()));
        fs::create_dir_all(&d).unwrap();
        let (p, a) = (Ponto { t: 1_800_000_000, v: [Some(1.); 5] }, d.join("uso.txt"));
        assert_eq!(ler_arquivo(&a).unwrap(), []);
        fs::write(&a, [p.linha().as_bytes(), &[0xFF, 0xFE, b'\n'], p.linha().as_bytes()].concat()).unwrap();
        assert_eq!(ler_arquivo(&a).unwrap(), [p.clone(), p]);
        // Uma pasta no lugar do arquivo: existe, mas não dá para ler.
        assert!(ler_arquivo(&d).is_err());
        fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn sem_medida_e_um_buraco() {
        let l = [(100, Some(10.)), (110, Some(20.)), (330, Some(50.)), (400, None), (5, Some(99.))];
        assert_eq!(trechos(l.into_iter(), 400, 300, 3), [Some(20.), None, Some(50.)]);
    }

    #[test]
    fn so_avisa_depois_de_meia_hora_seguida() {
        let mut l: VecDeque<Ponto> = (0..30).map(|i| Ponto { t: i * 60, v: [None, Some(95.), Some(10.), None, None] }).collect();
        assert!(no_limite(&l, 1, 29 * 60) && !no_limite(&l, 2, 29 * 60) && !no_limite(&l, 0, 29 * 60));
        // As mesmas medidas, espalhadas por horas, não são meia hora seguida.
        assert!(!no_limite(&l, 1, 9000));
        l[20].v[1] = Some(80.);
        assert!(!no_limite(&l, 1, 29 * 60));
    }

    #[test]
    fn conta_travamentos_por_programa() {
        let e = |t, p: &str| Evento { t, falha: Falha::ParouDeResponder, programas: vec![p.into()], codigo: None, modulo: None, botao: None };
        let t = 10 * 86400;
        let l = [e(t, "a.exe"), e(t, "b.exe"), e(t, "A.EXE"), e(t - 8 * 86400, "b.exe"), e(t - 86400, "a.exe"), e(t, "b.exe")];
        assert_eq!(trava_muito(&l, t), Some(("a.exe".into(), 3)));
        assert_eq!(trava_muito(&l[..3], t), None);
    }
}
