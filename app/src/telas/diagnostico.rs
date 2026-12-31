//! O que as telas usam de um diagnóstico: a certeza da causa, os números e o trecho técnico.
use super::{pecas::*, Tela};
use gpui_kit::{component::{h_flex, v_flex, Sizable}, prelude::FluentBuilder as _, *};
use lince_central::regras::{Confianca, Sinais, Valor};

pub fn confianca(x: Confianca) -> &'static str {
    match x { Confianca::Confirmado => "Confirmado pelo Windows. ", Confianca::Provavel => "Causa provável. ", Confianca::SemCausaClara => "Sem causa clara. " }
}
pub fn num(s: &Sinais, nome: &str) -> Option<i64> {
    match s.get(nome) { Some(Valor::Numero(x)) => Some(*x), _ => None }
}

impl Tela {
    /// Um trecho que abre e fecha, pelo mouse ou pelo teclado.
    pub fn detalhes(&self, chave: String, de: &str, corpo: impl FnOnce() -> Div, cx: &mut Context<Self>) -> Div {
        let c = self.cores;
        let aberto = self.abertos.contains(&chave);
        v_flex()
            .child(h_flex().id(SharedString::from(chave.clone())).role(Role::Button).aria_label(format!("Detalhes técnicos de {de}")).aria_expanded(aberto).tab_index(0)
                .gap_1().py(px(4.)).items_center().text_size(px(13.)).text_color(c.suave).hover(|s| s.text_color(c.tinta)).focus_visible(|s| s.text_color(c.tinta).underline())
                .child(icone(if aberto { "chevron-down" } else { "chevron-right" }).small()).child("Detalhes técnicos")
                .on_click(cx.listener(move |t, _, _, cx| {
                    if !t.abertos.remove(&chave) { t.abertos.insert(chave.clone()); }
                    cx.notify();
                })))
            .when(aberto, |d| d.child(corpo()))
    }
}
