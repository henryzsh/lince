//! "Este PC": só da máquina em que o app está aberto. Abre no resumo, em palavras simples; o resto fica a um clique.
use super::{pecas::*, Tela};
use crate::dados::{situacao, Local, Situacao, MINIMO};
use gpui_kit::{component::{h_flex, scroll::ScrollableElement as _, v_flex, Sizable}, prelude::FluentBuilder as _, *};
use lince_central::{Diagnostico, Programa};
use std::collections::VecDeque;

const PONTOS: usize = 60;

#[derive(Clone, Copy, PartialEq, Default)]
pub enum Parte { #[default] Resumo, Uso, Pecas, Falhas }

#[derive(Default)]
pub struct EstePc {
    parte: Parte,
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
        let nome = if self.nucleo.exemplo { "RH".into() } else { std::env::var("COMPUTERNAME").unwrap_or_else(|_| "Este PC".into()) };
        let partes = [(Parte::Resumo, "Resumo"), (Parte::Uso, "Uso agora"), (Parte::Pecas, "Peças"), (Parte::Falhas, "Falhas")];
        let topo = h_flex().px(px(14.)).pt(px(4.)).pb(px(10.)).gap(px(18.)).items_center().flex_shrink_0().child(titulo(nome, 20.).min_w(px(0.)).truncate())
            .child(h_flex().gap_1().flex_shrink_0().children(partes.map(|(p, nome)| aba(&c, nome, e.parte == p).on_click(cx.listener(move |t, _, _, cx| t.ver_parte(p, cx))))));
        let corpo = match (e.parte, &e.diagnostico) {
            (Parte::Uso, _) => self.uso_agora(),
            (_, None) => v_flex().child(calmo(&c, "Lendo os registros e as peças deste PC…")),
            (Parte::Resumo, Some(d)) => self.resumo(d, cx),
            (Parte::Pecas, Some(d)) => self.componentes(d, true).max_w(px(760.)),
            (Parte::Falhas, Some(d)) => self.falhas(&d.linha_do_tempo, cx).max_w(px(760.)),
        };
        v_flex().flex_1().min_h(px(0.)).child(topo)
            // A chave por parte faz cada uma começar do topo.
            .child(div().id(("parte", e.parte as usize)).flex_1().min_h(px(0.)).child(v_flex().size_full().overflow_y_scrollbar().px(px(14.)).pb(px(14.)).child(corpo)))
            .into_any_element()
    }

    fn ver_parte(&mut self, p: Parte, cx: &mut Context<Self>) {
        self.local.parte = p;
        self.todas_as_falhas = false;
        cx.notify();
    }

    /// Sem porcentagem nem nome de peça: como está, o que fazer e nada mais.
    fn resumo(&self, d: &Diagnostico, cx: &mut Context<Self>) -> Div {
        let c = self.cores;
        let s = situacao(&d.problemas, MINIMO);
        let (frase, ajuda) = match s {
            Situacao::Problema => ("Seu PC está com problema", "Veja abaixo o que fazer."),
            Situacao::Atencao => ("Seu PC pede atenção", "Dá para continuar usando. Veja abaixo o que fazer."),
            _ => ("Seu PC está bem", "Não encontrei nenhum problema."),
        };
        // Média de 10 segundos, para a palavra não ficar trocando.
        let agora = |i: usize| media(self.local.curvas[i].iter().rev().take(10).flatten().map(|v| *v as u8));
        let livre = d.saude.as_ref().and_then(|s| s.volumes.iter().find(|v| v.letra == 'C')).map_or("Não medido".into(), |v| format!("{} GB livres", v.livre_gb));
        let itens: [(&str, &str, String, Parte); 4] = [
            ("cpu", "Processador", em_palavras(agora(0)).into(), Parte::Uso), ("memory-stick", "Memória", em_palavras(agora(1)).into(), Parte::Uso),
            ("activity", "Disco", em_palavras(agora(2)).into(), Parte::Uso), ("folder", "Espaço para arquivos", livre, Parte::Pecas),
        ];
        v_flex().max_w(px(760.)).gap(px(16.))
            .child(cartao(&c).p(px(20.)).child(h_flex().items_start().gap(px(8.)).child(sinal(&c, s).pt(px(9.))).child(v_flex().flex_1().min_w(px(0.)).child(titulo(frase, 24.)).child(div().text_color(c.suave).child(ajuda)))))
            .when(!d.problemas.is_empty(), |v| v.child(self.problemas(d, "", cx)))
            .child(v_flex().gap(px(8.)).child(titulo("Agora", 15.)).child(cartao(&c).children(itens.into_iter().enumerate().map(|(i, (desenho, nome, valor, parte))| {
                h_flex().id(nome).role(Role::Button).aria_label(format!("{nome}: {valor}. Ver mais")).tab_index(0).h(px(44.)).px(px(14.)).gap(px(10.)).items_center().when(i > 0, |d| d.border_t_1().border_color(c.linha))
                    .hover(|s| s.bg(c.calmo.opacity(0.45))).focus_visible(|s| s.border_1().border_color(c.tinta))
                    .on_click(cx.listener(move |t, _, _, cx| t.ver_parte(parte, cx)))
                    .child(icone(desenho).small().text_color(c.suave)).child(div().flex_1().child(nome))
                    .child(div().font_weight(FontWeight::SEMIBOLD).when(valor == "No limite", |d| d.text_color(c.medio_texto)).child(valor)).child(icone("chevron-right").small().text_color(c.suave))
            }))))
    }

    fn uso_agora(&self) -> Div {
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
        v_flex().gap(px(12.)).child(h_flex().gap(px(12.)).children(medidores)).child(self.programas(&e.programas))
    }

    fn programas(&self, lista: &[Programa]) -> Div {
        let c = self.cores;
        let maior = lista.first().map_or(1, |p| p.mem_mb.max(1)) as f32;
        let col = |w: f32| div().w(px(w)).flex_shrink_0().text_right();
        v_flex().gap(px(8.)).child(titulo("Programas agora", 15.).pt(px(6.)))
            .child(cartao(&c).text_size(px(13.))
                .child(h_flex().px(px(12.)).py(px(6.)).text_size(px(12.)).text_color(c.suave).child(div().flex_1().child("Programa")).child(div().w(px(110.))).child(col(74.).child("Memória")).child(col(86.).child("Processador")))
                .children(lista.iter().map(|p| {
                    h_flex().px(px(12.)).h(px(32.)).items_center().border_t_1().border_color(c.linha)
                        .child(div().flex_1().min_w(px(0.)).truncate().child(p.nome.clone()))
                        .child(div().w(px(110.)).h(px(6.)).rounded(px(3.)).bg(c.calmo).child(div().h_full().rounded(px(3.)).bg(c.mem).w(relative(p.mem_mb as f32 / maior))))
                        .child(col(74.).child(tamanho(p.mem_mb)))
                        .child(col(86.).child(p.cpu.map_or("–".into(), |x| format!("{x}%"))))
                })))
    }
}
