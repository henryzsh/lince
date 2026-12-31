//! A janela: marca, busca, links, a tela atual e o rodapé. Todo texto que vem de um PC é só texto.
mod componentes;
mod configuracoes;
mod desempenho;
mod diagnostico;
mod este_pc;
mod historico;
mod inicializacao;
pub mod monitor;
mod pecas;
mod solucoes;
mod tecnico;
mod todos;
mod um_pc;

use crate::{dados::{self, Detalhe, Estado, Nucleo, Situacao}, windows_api::{abre_com_windows, Rota}};
use gpui_kit::{
    component::{button::ButtonVariant, h_flex, input::{Input, InputEvent, InputState}, v_flex, Sizable, tooltip::Tooltip, Theme, ThemeMode, TitleBar, WindowExt as _},
    prelude::FluentBuilder as _, *,
};
use lince_central::{Central, TipoDeAviso};
use este_pc::Parte;
use pecas::*;
use std::{cell::Cell, collections::{HashMap, HashSet}, rc::Rc, sync::Arc, time::Duration};

const ATUALIZAR: Duration = Duration::from_secs(30);

#[derive(Clone, Copy, PartialEq)]
pub enum Pagina { EstePc, Todos, Adicionar }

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
    /// A falha explicada agora, em qualquer lista de falhas.
    falha: Option<String>,
    /// O cartão escolhido em Todos os PCs, e o do PC aberto.
    vista: Option<todos::Vista>,
    aspecto: Option<um_pc::Aspecto>,
    /// Os gráficos mostram 7 dias, e não 24 horas.
    semana: bool,
    /// Onde está o ponteiro no gráfico aberto, e onde o gráfico está na janela.
    mira: Option<usize>,
    area: Rc<Cell<Bounds<Pixels>>>,
    /// As chaves guardadas no registro desta conta.
    ligados: HashMap<&'static str, bool>,
    busca: Entity<InputState>,
    avisos: Vec<TipoDeAviso>,
    abre: bool,
    recado: String,
    copiado: bool,
    /// Baixando a versão nova, e se a pessoa deixou para depois.
    atualizando: bool,
    depois: bool,
    /// O que acabou de acontecer, por alguns segundos. O número diz qual frase o relógio apaga.
    frase: (u64, String),
    foco: FocusHandle,
    largura: Pixels,
    /// O texto que está agora na busca vazia.
    dica: &'static str,
}

/// Um clique que só mexe na tela. Fora de um `listener`, para um mesmo clique servir a vários botões.
fn clique<F: Fn(&mut Tela, &mut Context<Tela>) + 'static>(cx: &mut Context<Tela>, f: F) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static + use<F> {
    let tela = cx.entity().downgrade();
    move |_, _, cx| { let _ = tela.update(cx, |t, cx| f(t, cx)); }
}

impl Tela {
    pub fn nova(nucleo: Arc<Nucleo>, rota: Rota, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let busca = cx.new(|cx| InputState::new(window, cx));
        cx.subscribe(&busca, |_: &mut Self, _, e: &InputEvent, cx| if matches!(e, InputEvent::Change) { cx.notify(); }).detach();
        let foco = cx.focus_handle();
        foco.focus(window, cx);
        let mut t = Self {
            cores: cores(), pagina: Pagina::EstePc, local: Default::default(), estado: None, escolhido: None, detalhe: None, erro: None,
            vez: 0, abertos: HashSet::new(), falha: None, vista: None, aspecto: None, semana: false, mira: None, area: Default::default(), ligados: HashMap::new(), busca, avisos: vec![], abre: false, recado: String::new(), copiado: false, atualizando: false, depois: false, frase: (0, String::new()), foco, largura: px(1280.), dica: "", nucleo,
        };
        t.vestir(window, cx);
        t.medir(cx);
        t.reler_ajustes(cx);
        if t.nucleo.central.is_some() {
            t.abrir_rota(rota, cx);
            t.carregar(cx);
            cx.spawn(async move |this, cx| loop {
                cx.background_executor().timer(ATUALIZAR).await;
                if this.update(cx, |t, cx| t.carregar(cx)).is_err() { break; }
            }).detach();
        }
        t
    }

    /// As cores do app também nos botões e campos prontos.
    fn vestir(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let c = self.cores;
        Theme::change(ThemeMode::Light, Some(window), cx);
        Theme::update(cx, |t| {
            t.font_family = "Segoe UI".into();
            (t.background, t.foreground, t.border, t.input, t.ring) = (c.papel, c.tinta, c.linha, c.linha, c.acento);
            (t.primary, t.primary_hover, t.primary_active, t.primary_foreground) = (c.acento, c.acento.opacity(0.88), c.acento.opacity(0.8), c.papel);
            (t.button_primary, t.button_primary_hover, t.button_primary_active, t.button_primary_foreground) = (c.acento, c.acento.opacity(0.88), c.acento.opacity(0.8), c.papel);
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
        match r {
            Rota::Mesma => {}
            Rota::EstePc => { self.ir(Pagina::EstePc, cx); self.ver_parte(Parte::Processos, cx); }
            Rota::Ajustes => { self.ir(Pagina::EstePc, cx); self.ver_parte(Parte::Configuracoes, cx); }
            _ if self.nucleo.central.is_none() => {}
            Rota::Pcs => { self.ir(Pagina::Todos, cx); self.escolher(None, cx); }
            Rota::Pc(id) => { self.ir(Pagina::Todos, cx); self.abrir_pc(id, None, cx); }
        }
    }

    fn ir(&mut self, p: Pagina, cx: &mut Context<Self>) {
        self.pagina = p;
        self.frase.1.clear();
        (self.copiado, self.falha, self.mira) = (false, None, None);
        self.recado.clear();
        cx.notify();
    }

    fn escolher(&mut self, id: Option<i64>, cx: &mut Context<Self>) {
        if self.escolhido != id { self.detalhe = None; }
        (self.falha, self.mira) = (None, None);
        self.escolhido = id;
        self.carregar(cx);
        cx.notify();
    }

    fn reler_ajustes(&mut self, cx: &mut Context<Self>) {
        if let Some(Ok(a)) = self.nucleo.central.as_ref().map(|c| c.tipos_de_aviso()) { self.avisos = a; }
        self.abre = if self.nucleo.exemplo { true } else { abre_com_windows() };
        self.reler_locais();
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

    /// Só as telas com lista têm busca.
    fn dica_da_busca(&self) -> Option<&'static str> {
        match self.pagina {
            Pagina::EstePc if self.local.parte == Parte::Processos => Some("Pesquisar programa"),
            Pagina::EstePc if self.local.parte == Parte::Inicializacao => Some("Pesquisar programa"),
            Pagina::Todos if self.escolhido.is_none() && self.estado.as_ref().is_some_and(|e| !e.pcs.is_empty()) => Some("Buscar PC ou problema"),
            _ => None,
        }
    }

    fn tecla(&mut self, e: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if window.has_active_dialog(cx) { return; }
        let na_busca = self.busca.read(cx).focus_handle(cx).is_focused(window);
        match e.keystroke.key.as_str() {
            "f" if e.keystroke.modifiers.control => {
                if self.dica_da_busca().is_none() { self.pagina = Pagina::EstePc; self.ver_parte(Parte::Processos, cx); }
                self.busca.update(cx, |b, cx| { b.focus(window, cx); b.select_all(window, cx); });
                cx.notify();
            }
            "escape" if na_busca => { self.limpar_busca(window, cx); self.foco.focus(window, cx); }
            "escape" if self.pagina == Pagina::Todos && self.escolhido.is_some() => self.escolher(None, cx),
            "escape" if self.pagina == Pagina::Todos => { self.vista = None; cx.notify(); }
            "escape" if self.pagina == Pagina::EstePc => self.soltar(window.viewport_size().width, cx),
            _ => {}
        }
    }

    fn links(&self, cx: &mut Context<Self>) -> Div {
        let c = self.cores;
        let e = &self.local;
        let base = h_flex().flex_shrink_0().h(px(if self.largura < px(1050.) { 36. } else { 42. })).px(px(8.)).items_center();
        if self.pagina != Pagina::EstePc {
            let espera = self.estado.as_ref().map_or(0, |e| e.aguardando.len());
            // Sem nenhum PC, as duas abas mostrariam a mesma coisa.
            let nenhum = self.estado.as_ref().is_some_and(|e| e.pcs.is_empty());
            // De dentro de um PC, a volta é para a lista.
            let no_pc = self.pagina == Pagina::Todos && self.escolhido.is_some();
            let volta = if no_pc { "Voltar para todos os PCs" } else { "Voltar para este PC" };
            return base.child(h_flex().id("voltar").role(Role::Button).aria_label(volta).tab_index(0).h_full().px(px(10.)).gap(px(4.)).items_center().cursor_pointer().text_color(c.suave).hover(|s| s.text_color(c.tinta)).focus_visible(|s| s.underline())
                    .child(icone("chevron-left").small()).child(volta).on_click(cx.listener(move |t, _, w, cx| { t.limpar_busca(w, cx); if no_pc { t.escolher(None, cx) } else { t.ir(Pagina::EstePc, cx) } })))
                .when(!nenhum, |d| d.children([(Pagina::Todos, "Todos os PCs"), (Pagina::Adicionar, "Adicionar PC")].map(|(p, nome)| elo(&c, nome, self.pagina == p)
                    .on_click(cx.listener(move |t, _, w, cx| { t.limpar_busca(w, cx); t.ir(p, cx); if p == Pagina::Todos { t.vista = None; t.escolher(None, cx); } }))
                    .when(p == Pagina::Adicionar && espera > 0, |d| d.child(pilula(&c, espera.to_string()).bg(c.ruim).text_color(rgb(0xffffff)))))));
        }
        let ferramenta = |id: &'static str, desenho: &'static str, ajuda: &'static str, ligada: bool| div().id(id).role(Role::Button).aria_label(ajuda).aria_selected(ligada).tab_index(0).size(px(32.)).flex().items_center().justify_center().rounded(px(6.)).border_1().border_color(c.linha).bg(c.papel).cursor_pointer()
            .text_color(if ligada { c.acento } else { c.tinta }).hover(|s| s.bg(c.calmo)).focus_visible(|s| s.border_color(c.acento)).tooltip(move |w, cx| Tooltip::new(ajuda).build(w, cx)).child(icone(desenho).size(px(18.)));
        base.children([(Parte::Processos, "Processos"), (Parte::Desempenho, "Desempenho"), (Parte::Inicializacao, "Inicialização"), (Parte::Historico, "Histórico"), (Parte::Componentes, "Componentes"), (Parte::Configuracoes, "Configurações"), (Parte::Sobre, "Sobre")].map(|(p, nome)| elo(&c, nome, e.parte == p).on_click(cx.listener(move |t, _, w, cx| { t.limpar_busca(w, cx); t.ver_parte(p, cx) }))))
            .child(div().flex_1())
            .when(e.parte == Parte::Processos, |d| d.child(h_flex().gap(px(8.)).pr(px(8.))
                .child(ferramenta("sem-windows", "eye-off", "Esconder os processos do Windows", e.sem_windows).on_click(cx.listener(|t, _, _, cx| { t.local.sem_windows = !t.local.sem_windows; cx.notify(); })))
                .child(ferramenta("painel-lado", "panel-right", "Painel deste PC", e.com_painel(self.largura)).on_click(cx.listener(|t, _, w, cx| t.abrir_painel(w.viewport_size().width, cx))))))
    }

    fn rodape(&self, cx: &mut Context<Self>) -> Div {
        let c = self.cores;
        let base = h_flex().h(px(32.)).flex_shrink_0().px(px(16.)).gap(px(20.)).items_center().text_size(px(12.)).text_color(c.suave).child(concat!("Beta ", env!("CARGO_PKG_VERSION")));
        let exemplo = |d: Div| d.when(self.nucleo.exemplo, |d| d.child(div().flex_1()).child("Dados de exemplo"));
        if self.pagina == Pagina::EstePc { return exemplo(self.rodape_do_pc(base, cx)); }
        let base = match self.estado.as_ref() {
            Some(e) if !e.pcs.is_empty() => base.child(n(e.pcs.len() as i64, "PC", "PCs")).child(format!("Último envio {}", ha(e.agora - e.pcs.iter().map(|p| p.pc.visto).max().unwrap_or(0)))),
            _ => base,
        };
        let base = base.child(div().flex_1().id("aviso").role(Role::Status).truncate().child(self.recado.clone()));
        match (&self.nucleo.sem_porta, self.nucleo.exemplo) {
            (Some(e), _) => base.child(div().text_color(c.ruim).child(e.clone())),
            (None, true) => base.child("Dados de exemplo, estes PCs não existem"),
            (None, false) => base.child(h_flex().items_center().child(sinal(&c, Situacao::Bom)).child("Recebendo dos PCs")),
        }
    }

    /// A marca à esquerda e a busca no meio da janela. Quem fecha, minimiza e aumenta fica por conta do sistema.
    fn cabecalho(&self, largura: Pixels, cx: &mut Context<Self>) -> TitleBar {
        let c = self.cores;
        // Os três botões da janela ocupam 102 px só à direita: a folga à esquerda devolve a busca ao meio.
        let lado = || h_flex().flex_1().min_w(px(0.)).items_center();
        let larga = if largura >= px(1050.) { 380. } else { 320. };
        TitleBar::new().h(px(52.)).child(h_flex().w_full().h_full().items_center()
            .child(lado().pl(px(4.)).gap(px(10.)).child(lince(&c, Situacao::Atencao, 0, 32.)).child(titulo("Lince", 16.)))
            .child(div().w(px(90.)).flex_shrink_0())
            .child(div().id("busca").w(px(larga)).flex_shrink_0().when(self.dica_da_busca().is_some(), |d| d.on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(Input::new(&self.busca).h(px(34.)).aria_label(self.dica_da_busca().unwrap_or_default()).prefix(icone("search").small().text_color(c.suave)).cleanable(true)
                    .suffix(div().px(px(6.)).rounded(px(4.)).border_1().border_color(c.linha).text_size(px(11.)).text_color(c.suave).child("Ctrl+F")))))
            .child(lado().justify_end().pr(px(8.)).when(self.nucleo.central.is_some() && self.pagina == Pagina::EstePc, |d| d.child(botao(&c, "todos", "Todos os PCs", false)
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation()).on_click(cx.listener(|t, _, w, cx| { t.limpar_busca(w, cx); t.ir(Pagina::Todos, cx) }))))))
    }
}

impl Render for Tela {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = self.cores;
        let largura = window.viewport_size().width;
        self.largura = largura;
        if let Some(d) = self.dica_da_busca().filter(|d| *d != self.dica) { self.dica = d; self.busca.update(cx, |b, cx| b.set_placeholder(d, window, cx)); }
        let corpo = match (self.pagina, &self.erro) {
            (Pagina::EstePc, _) => self.este_pc(largura, cx),
            (_, Some(e)) => v_flex().flex_1().p(px(24.)).gap(px(8.)).child(titulo("Não consegui ler os dados", 22.)).child(e.clone()).child(calmo(&c, "Tento de novo a cada 30 segundos.")).into_any_element(),
            (Pagina::Todos, _) => self.todos(largura, cx),
            (Pagina::Adicionar, _) => self.adicionar(cx),
        };
        v_flex().id("lince").track_focus(&self.foco).on_key_down(cx.listener(Self::tecla)).relative().size_full().bg(c.fundo).text_color(c.tinta).font_family("Segoe UI").text_size(px(14.))
            .child(self.cabecalho(largura, cx)).child(self.links(cx)).children(self.faixa_da_versao(cx)).child(corpo).child(self.rodape(cx))
            .when(!self.frase.1.is_empty(), |d| d.child(h_flex().absolute().left_0().right_0().bottom(px(44.)).justify_center()
                .child(div().id("frase").role(Role::Status).max_w(relative(0.86)).px(px(16.)).py(px(9.)).rounded(px(6.)).bg(c.tinta).text_color(c.papel).child(self.frase.1.clone()))))
    }
}
