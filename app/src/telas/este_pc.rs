//! "Este PC": ao vivo, só da máquina em que o app está aberto.
use super::{pecas::*, Tela};
use crate::dados::Local;
use gpui_kit::{component::{h_flex, scroll::ScrollableElement as _, v_flex}, prelude::FluentBuilder as _, *};
use lince_central::{Diagnostico, Programa};
use std::collections::VecDeque;

const PONTOS: usize = 60;

#[derive(Default)]
pub struct EstePc {
    /// Processador, memória, disco e rede. `None` é "não medido".
    curvas: [VecDeque<Option<f64>>; 4],
    programas: Vec<Programa>,
    diagnostico: Option<Box<Diagnostico>>,
}

impl EstePc {
    pub fn chegou(&mut self, l: Local) {
        match l {
            Local::Diagnostico(d) => self.diagnostico = Some(d),
            Local::Medida { uso, rede, programas } => {
                let p = |x: Option<u8>| x.map(f64::from);
                for (curva, v) in self.curvas.iter_mut().zip([p(uso.cpu), p(uso.mem), p(uso.disco), Some(rede)]) {
                    if curva.len() == PONTOS { curva.pop_front(); }
                    curva.push_back(v);
                }
                if let Some(mut p) = programas {
                    p.sort_by_key(|x| std::cmp::Reverse(x.mem_mb));
                    self.programas = p;
                }
            }
        }
    }
}

impl Tela {
    pub fn este_pc(&self, cx: &mut Context<Self>) -> AnyElement {
        let c = self.cores;
        let e = &self.local;
        let mem_mb = e.diagnostico.as_ref().and_then(|d| d.saude.as_ref()?.mem_mb);
        let nucleos = std::thread::available_parallelism().map_or(0, |n| n.get());
        let uso_mem = e.curvas[1].back().copied().flatten();
        let notas = [
            if self.nucleo.exemplo { "8 núcleos lógicos".into() } else { format!("{nucleos} núcleos lógicos") },
            mem_mb.zip(uso_mem).map_or(String::new(), |(m, p)| format!("{} de {}", tamanho((m as f64 * p / 100.) as u32), tamanho(m))),
            "tempo ocupado".into(),
            "entrada e saída".into(),
        ];
        let medidores = [("Processador", c.cpu), ("Memória", c.mem), ("Disco", c.disco), ("Rede", c.rede)].into_iter().zip(notas).enumerate().map(|(i, ((nome, cor), nota))| {
            let curva_i = &e.curvas[i];
            let agora = curva_i.back().copied().flatten();
            let teto = if i == 3 { curva_i.iter().flatten().fold(1., |a: f64, b| a.max(*b)) } else { 100. };
            let valor = agora.map_or("–".into(), |v| if i == 3 { format!("{v:.1}").replace('.', ",") } else { format!("{v:.0}") });
            let cheio = i < 3 && agora.is_some_and(|v| v > 90.);
            medidor(&c, Medidor { nome, cor, canto: "1 minuto", valor, cor_valor: if cheio { c.medio_texto } else { c.tinta }, unidade: if i == 3 { "MB/s".into() } else { "%".into() }, nota },
                (curva_i.len() > 1).then(|| curva(nome, curva_i.iter().map(|v| v.unwrap_or(0.)), teto, PONTOS, cor)))
        });
        let espera = || cartao(&c).p(px(14.)).child(calmo(&c, "Lendo os registros e as peças deste PC…"));
        let nome = if self.nucleo.exemplo { "RH".into() } else { std::env::var("COMPUTERNAME").unwrap_or_else(|_| "Este PC".into()) };
        div().id("este-pc").flex_1().min_h(px(0.)).child(v_flex().size_full().overflow_y_scrollbar().p(px(14.)).pt(px(4.)).gap(px(12.))
            .child(h_flex().gap(px(12.)).items_center().child(titulo(nome, 20.)).children(e.diagnostico.as_ref().map(|d| self.estado_do_pc(d, true))))
            .child(h_flex().gap(px(12.)).children(medidores))
            .child(h_flex().gap(px(16.)).items_start()
                .child(v_flex().flex_1().min_w(px(0.)).gap(px(12.))
                    .map(|v| match &e.diagnostico {
                        Some(d) => v.child(self.problemas(d, "Nenhum problema encontrado.", cx)),
                        None => v.child(espera()),
                    })
                    .child(self.programas(&e.programas))
                    .children(e.diagnostico.as_ref().map(|d| self.falhas(&d.linha_do_tempo, cx))))
                .child(v_flex().w(relative(0.42)).flex_shrink_0().children(e.diagnostico.as_ref().map(|d| self.componentes(d, true))))))
            .into_any_element()
    }

    fn programas(&self, lista: &[Programa]) -> Div {
        let c = self.cores;
        let maior = lista.first().map_or(1, |p| p.mem_mb.max(1)) as f32;
        let col = |w: f32| div().w(px(w)).flex_shrink_0().text_right();
        v_flex().gap(px(8.)).child(titulo("Programas agora", 15.).pt(px(6.)))
            .child(cartao(&c).text_size(px(13.))
                .child(h_flex().px(px(12.)).py(px(6.)).text_size(px(12.)).text_color(c.suave).child(div().flex_1().child("Programa")).child(div().w(px(110.))).child(col(74.).child("Memória")).child(col(86.).child("Processador")))
                .children(lista.iter().map(|p| {
                    let nome = p.nome.strip_suffix(".exe").or(p.nome.strip_suffix(".EXE")).unwrap_or(&p.nome).to_string();
                    h_flex().px(px(12.)).h(px(32.)).items_center().border_t_1().border_color(c.linha)
                        .child(div().flex_1().min_w(px(0.)).truncate().child(nome))
                        .child(div().w(px(110.)).h(px(6.)).rounded(px(3.)).bg(c.calmo).child(div().h_full().rounded(px(3.)).bg(c.mem).w(relative(p.mem_mb as f32 / maior))))
                        .child(col(74.).child(tamanho(p.mem_mb)))
                        .child(col(86.).child(p.cpu.map_or("–".into(), |x| format!("{x}%"))))
                })))
    }
}
