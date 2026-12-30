//! A janela: barra de título, abas, a tela atual e a barra de estado. Todo texto que vem de um PC é só texto.
mod diagnostico;
mod este_pc;
mod pecas;
mod tecnico;
mod todos;

use crate::{dados::{self, Detalhe, Estado, Nucleo}, windows_api::{abre_com_windows, Rota}};
use gpui_kit::{
    component::{button::ButtonVariant, h_flex, input::{Input, InputEvent, InputState}, v_flex, Sizable, Theme, ThemeMode, TitleBar, WindowExt as _},
    prelude::FluentBuilder as _, *,
};
use lince_central::{Central, TipoDeAviso};
use pecas::*;
use std::{collections::HashSet, sync::Arc, time::Duration};

const ATUALIZAR: Duration = Duration::from_secs(30);

#[derive(Clone, Copy, PartialEq)]
pub enum Pagina { EstePc, Todos, Adicionar, Ajustes }

pub struct Tela {
    nucleo: Arc<Nucleo>,
    cores: Cores,
    pagina: Pagina,
    local: este_pc::EstePc,
    estado: Option<Estado>,
    escolhido: Option<i64>,
    /// `Some(None)` se o PC foi removido.
    detalhe: Option<Option<Detalhe>>,
    erro: Option<String>,
    /// Só a leitura mais nova vale: a pessoa pode já ter escolhido outro PC.
    vez: u64,
    abertos: HashSet<String>,
    todas_as_falhas: bool,
    busca: Entity<InputState>,
    avisos: Vec<TipoDeAviso>,
    abre: bool,
    recado: String,
    copiado: bool,
    foco: FocusHandle,
}

impl Tela {
    pub fn nova(nucleo: Arc<Nucleo>, rota: Rota, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let busca = cx.new(|cx| InputState::new(window, cx).placeholder("Buscar PC ou problema"));
        cx.subscribe(&busca, |t: &mut Self, _, e: &InputEvent, cx| if matches!(e, InputEvent::Change) { t.pagina = Pagina::Todos; cx.notify(); }).detach();
        cx.observe_window_appearance(window, |t, w, cx| t.vestir(w, cx)).detach();
        let foco = cx.focus_handle();
        foco.focus(window, cx);
        let mut t = Self {
            cores: cores(true), pagina: if nucleo.central.is_some() { Pagina::Todos } else { Pagina::EstePc }, local: Default::default(), estado: None, escolhido: None, detalhe: None, erro: None,
            vez: 0, abertos: HashSet::new(), todas_as_falhas: false, busca, avisos: vec![], abre: false, recado: String::new(), copiado: false, foco, nucleo,
        };
        t.vestir(window, cx);
        t.medir(cx);
        if t.nucleo.central.is_some() {
            t.reler_ajustes(cx);
            t.abrir_rota(rota, cx);
            t.carregar(cx);
            cx.spawn(async move |this, cx| loop {
                cx.background_executor().timer(ATUALIZAR).await;
                if this.update(cx, |t, cx| t.carregar(cx)).is_err() { break; }
            }).detach();
        }
        t
    }

    /// Claro ou escuro, conforme o Windows, também nos botões e campos prontos.
    fn vestir(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // `LINCE_TEMA` serve para conferir os dois temas sem mudar o Windows.
        let escuro = match std::env::var("LINCE_TEMA").as_deref() {
            Ok("claro") => false,
            Ok("escuro") => true,
            _ => matches!(window.appearance(), WindowAppearance::Dark | WindowAppearance::VibrantDark),
        };
        let c = cores(escuro);
        self.cores = c;
        Theme::change(if escuro { ThemeMode::Dark } else { ThemeMode::Light }, Some(window), cx);
        Theme::update(cx, |t| {
            t.font_family = "Segoe UI".into();
            (t.background, t.foreground, t.border, t.input, t.ring) = (c.papel, c.tinta, c.linha, c.linha, c.tinta);
            (t.primary, t.primary_hover, t.primary_active, t.primary_foreground) = (c.tinta, c.tinta.opacity(0.88), c.tinta.opacity(0.8), c.fundo);
            (t.button_primary, t.button_primary_hover, t.button_primary_active, t.button_primary_foreground) = (c.tinta, c.tinta.opacity(0.88), c.tinta.opacity(0.8), c.fundo);
            (t.muted_foreground, t.danger, t.popover, t.popover_foreground) = (c.suave, c.ruim, c.papel, c.tinta);
            (t.title_bar, t.title_bar_border) = (c.fundo, c.fundo);
        });
        cx.notify();
    }

    fn medir(&self, cx: &mut Context<Self>) {
        let recebe = dados::medir_este_pc(&self.nucleo);
        cx.spawn(async move |this, cx| loop {
            cx.background_executor().timer(Duration::from_millis(250)).await;
            let novos: Vec<_> = recebe.try_iter().collect();
            let r = this.update(cx, |t, cx| if !novos.is_empty() {
                novos.into_iter().for_each(|x| t.local.chegou(x));
                if t.pagina == Pagina::EstePc { cx.notify(); }
            });
            if r.is_err() { break; } // a janela fechou; soltar `recebe` para a medição
        }).detach();
    }

    /// Lê o banco fora da linha da janela, para ela não congelar.
    fn carregar(&mut self, cx: &mut Context<Self>) {
        let Some(c) = self.nucleo.central.clone() else { return };
        self.vez += 1;
        let (vez, id) = (self.vez, self.escolhido);
        let ler = cx.background_executor().spawn(async move { Ok::<_, String>((dados::estado(&c)?, id.map(|id| dados::detalhe(&c, id)).transpose()?)) });
        cx.spawn(async move |this, cx| {
            let r = ler.await;
            let _ = this.update(cx, |t, cx| {
                if t.vez != vez { return; }
                match r {
                    Ok((e, d)) => { t.estado = Some(e); t.detalhe = d; t.erro = None; }
                    Err(e) => t.erro = Some(e),
                }
                cx.notify();
            });
        }).detach();
    }

    pub fn abrir_rota(&mut self, r: Rota, cx: &mut Context<Self>) {
        if self.nucleo.central.is_none() { return; }
        match r {
            Rota::Mesma => {}
            Rota::Pcs => { self.pagina = Pagina::Todos; self.escolher(None, cx); }
            Rota::Pc(id) => { self.pagina = Pagina::Todos; self.escolher(Some(id), cx); }
            Rota::Ajustes => self.ir(Pagina::Ajustes, cx),
        }
    }

    fn ir(&mut self, p: Pagina, cx: &mut Context<Self>) {
        self.pagina = p;
        (self.copiado, self.todas_as_falhas) = (false, false);
        self.recado.clear();
        cx.notify();
    }

    fn escolher(&mut self, id: Option<i64>, cx: &mut Context<Self>) {
        if self.escolhido != id { self.detalhe = None; self.todas_as_falhas = false; }
        self.escolhido = id;
        self.carregar(cx);
        cx.notify();
    }

    fn reler_ajustes(&mut self, cx: &mut Context<Self>) {
        if let Some(Ok(a)) = self.nucleo.central.as_ref().map(|c| c.tipos_de_aviso()) { self.avisos = a; }
        self.abre = abre_com_windows();
        cx.notify();
    }

    fn limpar_busca(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.busca.update(cx, |b, cx| b.set_value("", window, cx));
        cx.notify();
    }

    fn mudar_pc<E: std::fmt::Display>(&mut self, feito: String, cx: &mut Context<Self>, mudar: impl FnOnce(&Central) -> Result<bool, E>) {
        let Some(c) = &self.nucleo.central else { return };
        self.recado = match mudar(c) { Ok(_) => feito, Err(e) => format!("Não consegui mudar: {e}") };
        self.carregar(cx);
        cx.notify();
    }

    fn pedir_remocao(&mut self, id: i64, nome: String, window: &mut Window, cx: &mut Context<Self>) {
        let tela = cx.entity().downgrade();
        window.open_alert_dialog(cx, move |d, _, _| {
            let (tela, removido) = (tela.clone(), nome.clone());
            d.title(format!("Remover {nome}?")).description("Tudo o que ele já enviou será apagado. Se o agente continuar instalado, o PC volta a pedir aprovação.")
                .show_cancel(true).cancel_text("Cancelar").ok_text("Remover").ok_variant(ButtonVariant::Danger)
                .on_ok(move |_, _, cx| {
                    let removido = removido.clone();
                    let _ = tela.update(cx, |t, cx| { t.escolhido = None; t.mudar_pc(format!("{removido} saiu da lista."), cx, |c| c.remover(id)); });
                    true
                })
        });
    }

    fn tecla(&mut self, e: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if self.nucleo.central.is_none() || window.has_active_dialog(cx) { return; }
        let na_busca = self.busca.read(cx).focus_handle(cx).is_focused(window);
        match e.keystroke.key.as_str() {
            "f" if e.keystroke.modifiers.control => {
                self.pagina = Pagina::Todos;
                self.busca.update(cx, |b, cx| { b.focus(window, cx); b.select_all(window, cx); });
                cx.notify();
            }
            "escape" if na_busca => { self.limpar_busca(window, cx); self.foco.focus(window, cx); }
            "escape" if self.pagina == Pagina::Todos && self.escolhido.is_some() => self.escolher(None, cx),
            seta @ ("up" | "down") if self.pagina == Pagina::Todos => {
                let Some(estado) = &self.estado else { return };
                let ids: Vec<i64> = self.achados(estado, cx).iter().map(|p| p.pc.id).collect();
                let atual = ids.iter().position(|i| Some(*i) == self.escolhido);
                let alvo = match (atual, seta) { (None, _) => 0, (Some(i), "up") => i.saturating_sub(1), (Some(i), _) => (i + 1).min(ids.len().saturating_sub(1)) };
                if let Some(id) = ids.get(alvo) {
                    // Sem isto o contorno ficaria na linha em que a pessoa clicou.
                    if !na_busca { self.foco.focus(window, cx); }
                    self.escolher(Some(*id), cx);
                }
            }
            _ => {}
        }
    }

    fn abas(&self, cx: &mut Context<Self>) -> Div {
        let c = self.cores;
        let espera = self.estado.as_ref().map_or(0, |e| e.aguardando.len());
        let abas: &[_] = if self.nucleo.central.is_some() { &[(Pagina::EstePc, "Este PC"), (Pagina::Todos, "Todos os PCs"), (Pagina::Adicionar, "Adicionar PC"), (Pagina::Ajustes, "Ajustes")] } else { &[(Pagina::EstePc, "Este PC")] };
        h_flex().gap_1().h_full().children(abas.iter().map(|&(p, nome)| {
            let atual = self.pagina == p;
            h_flex().id(nome).role(Role::Tab).aria_label(nome).aria_selected(atual).tab_index(0).h(px(30.)).px(px(10.)).gap(px(6.)).items_center().rounded(px(6.)).text_size(px(13.))
                .text_color(if atual { c.tinta } else { c.suave }).when(atual, |d| d.bg(c.calmo).font_weight(FontWeight::SEMIBOLD)).when(!atual, |d| d.hover(|s| s.bg(c.calmo.opacity(0.5))))
                .focus_visible(|s| s.border_1().border_color(c.tinta))
                // A barra de título arrasta a janela: o clique numa aba não pode começar o arrasto.
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(cx.listener(move |t, _, _, cx| t.ir(p, cx)))
                .child(nome).when(p == Pagina::Adicionar && espera > 0, |d| d.child(pilula(&c, espera.to_string()).bg(c.medio).text_color(rgb(0x143039))))
        }))
    }

    fn rodape(&self) -> Div {
        let c = self.cores;
        let base = h_flex().h(px(28.)).flex_shrink_0().px(px(14.)).gap(px(14.)).items_center().border_t_1().border_color(c.linha).text_size(px(12.)).text_color(c.suave).child(concat!("v", env!("CARGO_PKG_VERSION")));
        let meio = div().flex_1();
        if self.nucleo.central.is_none() {
            return base.child(meio).child("Só os dados deste PC. Mede a cada segundo enquanto a janela está aberta.");
        }
        let base = match self.estado.as_ref() {
            Some(e) if !e.pcs.is_empty() => base.child(n(e.pcs.len() as i64, "PC", "PCs")).child(format!("Último envio {}", ha(e.agora - e.pcs.iter().map(|p| p.pc.visto).max().unwrap_or(0)))),
            _ => base,
        };
        let base = base.child(meio.id("aviso").role(Role::Status).truncate().when(self.pagina != Pagina::Ajustes, |d| d.child(self.recado.clone())));
        match (&self.nucleo.sem_porta, self.nucleo.exemplo) {
            (Some(e), _) => base.child(div().text_color(c.ruim).child(e.clone())),
            (None, true) => base.child("Dados de exemplo, estes PCs não existem"),
            (None, false) => base.child(h_flex().gap_1().child(div().text_color(c.bom).child("●")).child("Recebendo dos PCs")),
        }
    }
}

impl Render for Tela {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = self.cores;
        let largura = window.viewport_size().width;
        let corpo = match (self.pagina, &self.erro) {
            (Pagina::EstePc, _) => self.este_pc(cx),
            (_, Some(e)) => v_flex().flex_1().p(px(24.)).gap(px(8.)).child(titulo("Não consegui ler os dados", 22.)).child(e.clone()).child(calmo(&c, "Tento de novo a cada 30 segundos.")).into_any_element(),
            (Pagina::Todos, _) => self.todos(largura, cx),
            (Pagina::Adicionar, _) => self.adicionar(cx),
            (Pagina::Ajustes, _) => self.ajustes(cx),
        };
        v_flex().id("lince").track_focus(&self.foco).on_key_down(cx.listener(Self::tecla)).size_full().bg(c.fundo).text_color(c.tinta).font_family("Segoe UI").text_size(px(14.))
            .child(TitleBar::new().h(px(46.)).child(h_flex().w_full().h_full().gap(px(18.)).items_center().pr(px(14.))
                .child(h_flex().gap(px(8.)).items_center().flex_shrink_0().child(img("lince-pequeno.svg").size(px(24.))).child(titulo("Lince", 16.)))
                .child(self.abas(cx)).child(div().flex_1())
                .when(self.nucleo.central.is_some(), |d| d.child(div().id("busca").w(px(260.)).on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(Input::new(&self.busca).small().aria_label("Buscar PC ou problema (Ctrl+F)").prefix(icone("search").small()).cleanable(true))))))
            .child(corpo)
            .child(self.rodape())
    }
}
