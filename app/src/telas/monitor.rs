//! As janelinhas com as medidas de agora: uma solta na área de trabalho e outra em cima da barra de tarefas.
use super::pecas::*;
use crate::{dados::{Agora, Nucleo, Pedido}, windows_api::Rota};
use gpui_kit::{component::{h_flex, v_flex}, *};
use std::sync::Arc;

pub const MESA: Size<Pixels> = Size { width: px(214.), height: px(110.) };
pub const BARRA: Size<Pixels> = Size { width: px(226.), height: px(32.) };

pub struct Janelinha { pub nucleo: Arc<Nucleo>, pub barra: bool }

fn pct(v: Option<f64>) -> String {
    v.map_or("–".into(), |v| format!("{v:.0}%"))
}

/// CPU, memória e GPU, uma por linha.
pub fn na_mesa(c: &Cores, a: &Agora) -> Div {
    v_flex().size_full().p(px(8.)).justify_between().rounded(px(8.)).bg(c.papel).border_1().border_color(c.linha).text_color(c.tinta).children([("CPU", a.cpu, c.cpu), ("Memória", a.mem, c.mem), ("GPU", a.gpu, c.gpu)].map(|(nome, v, cor)| {
        h_flex().h(px(28.)).px(px(6.)).gap(px(8.)).items_center().text_size(px(12.)).child(div().w(px(56.)).flex_shrink_0().child(nome))
            .child(div().flex_1().h(px(5.)).rounded_full().bg(c.calmo).child(div().h_full().rounded_full().bg(cor).w(relative((v.unwrap_or(0.) / 100.).clamp(0., 1.) as f32))))
            .child(div().w(px(38.)).flex_shrink_0().text_size(px(14.)).text_right().child(pct(v)))
    }))
}

/// Uma linha só, para caber na altura da barra.
pub fn na_barra(c: &Cores, a: &Agora) -> Div {
    h_flex().size_full().px(px(12.)).justify_between().items_center().rounded(px(6.)).bg(c.papel).border_1().border_color(c.linha).text_color(c.tinta).text_size(px(12.)).whitespace_nowrap()
        .children([("CPU", a.cpu, c.cpu), ("Memória", a.mem, c.mem)].map(|(nome, v, cor)| h_flex().gap(px(6.)).items_center().child(div().size(px(7.)).rounded_full().bg(cor)).child(nome).child(div().text_size(px(14.)).child(pct(v)))))
}

impl Render for Janelinha {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let (c, a) = (cores(), self.nucleo.vivo.ler());
        let folha = div().id("monitor").role(Role::Group).aria_label(a.frase()).size_full().font_family("Segoe UI");
        if !self.barra { return folha.window_control_area(WindowControlArea::Drag).child(na_mesa(&c, &a)); }
        let n = self.nucleo.clone();
        folha.cursor_pointer().child(na_barra(&c, &a)).on_click(move |_, _, _| if let Some(p) = &n.pede { let _ = p.unbounded_send(Pedido::Mostrar(Rota::EstePc)); })
    }
}
