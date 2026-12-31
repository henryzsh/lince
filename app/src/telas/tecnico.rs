//! Adicionar PC. É também o que "Todos os PCs" mostra enquanto não há nenhum.
use super::{pecas::*, Tela};
use crate::dados::Situacao;
use gpui_kit::{component::{button::{Button, ButtonVariants as _}, h_flex, scroll::ScrollableElement as _, v_flex}, prelude::FluentBuilder as _, *};

fn folha(id: &'static str, conteudo: Div) -> AnyElement {
    div().id(id).flex_1().min_h(px(0.)).child(v_flex().size_full().overflow_y_scrollbar().px(px(24.)).py(px(10.)).child(conteudo.w_full().max_w(px(780.)).mx_auto().gap(px(10.)))).into_any_element()
}

impl Tela {
    /// O que o instalador pede no outro PC: o nome deste e a chave que identifica o app.
    fn convite(&self) -> String {
        let nome = if self.nucleo.exemplo { "PC-DO-TECNICO".into() } else { std::env::var("COMPUTERNAME").unwrap_or_default() };
        format!("{nome} {}", self.nucleo.central.as_ref().map_or(String::new(), |c| c.chave_publica()))
    }

    pub fn adicionar(&self, cx: &mut Context<Self>) -> AnyElement {
        let c = self.cores;
        let convite = self.convite();
        let passo = |i: u8, corpo: Div| h_flex().items_start().gap(px(12.)).p(px(14.)).when(i > 1, |d| d.border_t_1().border_color(c.linha)).child(titulo(format!("{i}"), 18.).w(px(12.)).flex_shrink_0().text_color(c.suave)).child(corpo.flex_1().min_w(px(0.)));
        let nenhum = self.estado.as_ref().is_some_and(|e| e.pcs.is_empty());
        let espera = self.estado.as_ref().map_or(0, |e| e.aguardando.len());
        let aprove = "Aprove só se o código for o mesmo que apareceu na instalação. Antes disso, nenhuma medição é enviada.";
        let mut v = v_flex().child(if nenhum {
            let (t, x) = match espera {
                0 => ("Nenhum PC por aqui ainda", "Siga estes passos no PC que você quer acompanhar. Ele aparece aqui para você aprovar."),
                1 => ("Um PC quer entrar", aprove),
                _ => ("Há PCs querendo entrar", aprove),
            };
            h_flex().gap(px(20.)).pb(px(8.)).items_center().child(lince(&c, Situacao::Atencao, 0, 72.)).child(v_flex().flex_1().min_w(px(0.)).gap(px(4.)).child(titulo(t, 24.)).child(div().text_color(c.suave).child(x)))
        } else { titulo("Adicionar um PC", 22.) });
        if let Some(e) = self.estado.as_ref().filter(|e| !e.aguardando.is_empty()) {
            v = v.when(!nenhum, |v| v.child(titulo("Esperando sua aprovação", 16.))).child(cartao(&c).children(e.aguardando.iter().enumerate().map(|(i, p)| {
                let (id, nome, outro) = (p.id, p.nome.clone(), p.nome.clone());
                h_flex().gap(px(8.)).p(px(12.)).items_center().when(i > 0, |d| d.border_t_1().border_color(c.linha))
                    .child(v_flex().flex_1().min_w(px(0.)).child(div().font_weight(FontWeight::SEMIBOLD).truncate().child(p.nome.clone()))
                        .child(h_flex().gap_1().text_size(px(13.)).text_color(c.suave).child("Código").child(div().font_family("Consolas").text_size(px(15.)).text_color(c.tinta).child(p.codigo.clone())).child(format!("· último contato {}", ha(e.agora - p.visto)))))
                    .child(Button::new(("aprovar", id as usize)).primary().label("Aprovar").accessibility_label(format!("Aprovar {nome}")).on_click(cx.listener(move |t, _, _, cx| t.mudar_pc(format!("{nome} aprovado. As medições chegam em até 1 minuto."), cx, move |k| k.aprovar(id)))))
                    .child(Button::new(("recusar", id as usize)).outline().label("Tirar da lista").accessibility_label(format!("Tirar {outro} da lista")).on_click(cx.listener(move |t, _, _, cx| t.mudar_pc(format!("{outro} saiu da lista."), cx, move |k| k.remover(id)))))
            }))).when(!nenhum, |v| v.child(calmo(&c, aprove)));
        }
        let copiado = self.copiado;
        v = v.when(!nenhum || espera > 0, |v| v.child(titulo(if nenhum { "Para adicionar outro PC" } else { "No PC que você quer acompanhar" }, 16.))).child(cartao(&c)
            .child(passo(1, v_flex().child("Rode o mesmo instalador do Lince que você usou aqui e deixe “Este é o PC do técnico” desmarcado.")))
            .child(passo(2, v_flex().gap(px(8.)).child("Quando ele pedir o convite, cole este texto:")
                .child(h_flex().gap(px(8.)).items_center().child(div().flex_1().min_w(px(0.)).p(px(9.)).rounded(px(6.)).bg(c.fundo).font_family("Consolas").text_size(px(13.)).child(convite.clone()))
                    .child(Button::new("copiar").outline().label(if copiado { "Copiado" } else { "Copiar" }).on_click(cx.listener(move |t, _, _, cx| {
                        cx.write_to_clipboard(ClipboardItem::new_string(convite.clone()));
                        t.copiado = true;
                        cx.notify();
                    }))))))
            .child(passo(3, v_flex().child("O instalador mostra um código, e o PC aparece nesta tela em até 1 minuto. Confira o código e aprove."))))
            .child(calmo(&c, "As pessoas que usam o PC devem saber que o Lince está lá. Ele não coleta sites, títulos de janelas, arquivos, teclas nem a tela."));
        folha("adicionar", v)
    }
}
