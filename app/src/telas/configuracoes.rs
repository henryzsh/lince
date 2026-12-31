//! Configurações e Sobre.
use super::{clique, componentes::primeira_maiuscula, pecas::*, Tela};
use crate::{atualizacao, dados::{vale, Pedido, Situacao, ATUALIZACAO, BARRA, CARTAO, CONTINUAR, ICONE, MESA}, historico::LIMITES, inicio::Cuidado, windows_api::{abrir_como_administrador, administrador, mudar_abertura, mudar_ajuste, notificar}};
use gpui_kit::{component::{h_flex, scroll::ScrollableElement as _, v_flex, Sizable}, prelude::FluentBuilder as _, *};

const REPOSITORIO: &str = "https://github.com/henryzsh/lince";

impl Tela {
    pub fn reler_locais(&mut self) {
        let exemplo = self.nucleo.exemplo;
        for x in LIMITES.iter().map(|x| (x.0, true)).chain([CONTINUAR, ICONE, CARTAO, MESA, BARRA, ATUALIZACAO]) { self.ligados.entry(x.0).or_insert_with(|| if exemplo { x.1 } else { vale(x) }); }
    }
    pub fn ligado(&self, nome: &str) -> bool {
        self.ligados.get(nome).copied().unwrap_or(true)
    }
    /// Nos dados de exemplo a chave se move, mas nada muda neste PC.
    pub fn ligar(&mut self, nome: &'static str, liga: bool, cx: &mut Context<Self>) {
        if !self.nucleo.exemplo {
            if let Err(e) = mudar_ajuste(nome, liga as u32) { return self.dizer(format!("Não consegui mudar: {e}"), cx); }
            if !LIMITES.iter().any(|x| x.0 == nome) { self.pedir(Pedido::Ajustar); }
        }
        self.ligados.insert(nome, liga);
        if self.nucleo.exemplo { self.dizer("Nos dados de exemplo, nada muda neste PC.", cx); }
        cx.notify();
    }
    fn pedir(&self, p: Pedido) {
        if let Some(x) = &self.nucleo.pede { let _ = x.unbounded_send(p); }
    }

    /// Em cima de qualquer tela, quando há versão nova.
    pub fn faixa_da_versao(&self, cx: &mut Context<Self>) -> Option<Div> {
        let c = self.cores;
        let n = atualizacao::nova().filter(|_| !self.depois)?;
        let titulo = format!("Lince {} disponível", n.versao);
        let base = |sub| self.linha_de_ajuste("download", &titulo, sub).mx(px(16.)).mb(px(12.));
        if self.atualizando { return Some(base("Baixando. O Windows vai pedir sua permissão.")); }
        Some(base("O Lince fecha, instala e abre de novo. Seus dados continuam.")
            .child(botao(&c, "depois", "Depois", false).on_click(cx.listener(|t, _, _, cx| { t.depois = true; cx.notify(); })))
            .child(botao(&c, "atualizar", "Atualizar", true).on_click(cx.listener(move |t, _, _, cx| t.atualizar(n.clone(), cx)))))
    }

    fn atualizar(&mut self, n: atualizacao::Nova, cx: &mut Context<Self>) {
        self.atualizando = true;
        let instalar = cx.background_executor().spawn(async move { atualizacao::instalar(&n) });
        cx.spawn(async move |this, cx| {
            let r = instalar.await;
            let _ = this.update(cx, |t, cx| match r {
                Ok(()) => t.pedir(Pedido::Sair),
                Err(e) => { t.atualizando = false; t.dizer(format!("Não atualizei: {e}. O Lince continua como estava."), cx); }
            });
        }).detach();
        cx.notify();
    }

    fn procurar_versao(&mut self, cx: &mut Context<Self>) {
        if self.nucleo.exemplo { return self.dizer("Nos dados de exemplo, nada é procurado.", cx); }
        self.dizer("Procurando…", cx);
        let procurar = cx.background_executor().spawn(async { atualizacao::procurar() });
        cx.spawn(async move |this, cx| {
            let r = procurar.await;
            let _ = this.update(cx, |t, cx| match r {
                Ok(Some(n)) => { t.depois = false; t.dizer(format!("Achei o Lince {}.", n.versao), cx); }
                Ok(None) => t.dizer("Você já tem a versão mais nova.", cx),
                Err(e) => t.dizer(format!("Não consegui procurar: {e}."), cx),
            });
        }).detach();
    }

    /// Desenho, nome e explicação. O botão ou a chave entra depois.
    pub fn linha_de_ajuste(&self, desenho: &str, nome: &str, sub: &str) -> Div {
        let c = self.cores;
        h_flex().flex_shrink_0().px(px(16.)).py(px(12.)).gap(px(16.)).items_center().rounded(px(8.)).bg(c.papel).border_1().border_color(c.linha)
            .child(icone(desenho).size(px(20.)).flex_shrink_0().text_color(c.suave)).child(v_flex().flex_1().min_w(px(0.)).child(nome.to_string()).when(!sub.is_empty(), |d| d.child(calmo(&c, sub.to_string()))))
    }

    pub fn configuracoes(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let (c, tecnico, exemplo) = (self.cores, self.nucleo.central.is_some(), self.nucleo.exemplo);
        let parte = |t: &'static str| titulo(t, 18.).pt(px(8.));
        let adm = !exemplo && administrador();
        let fechar = if tecnico { "Ele segue recebendo dos PCs e avisando. Desligado, fechar a janela para tudo." } else { "Ele segue guardando o uso e avisando. Para encerrar, use o ícone perto do relógio ou o botão em Sobre." };
        let folha = v_flex().w_full().max_w(px(820.)).mx_auto().gap(px(8.)).pb(px(14.)).child(parte("Inicialização").pt(px(0.)))
            .child(self.linha_de_ajuste("power", "Abrir com o Windows", "Abre sem janela, perto do relógio.").child(self.chave("abrir-com-windows", "Abrir com o Windows".into(), self.abre, |t, liga, _, cx| {
                if !t.nucleo.exemplo { if let Err(e) = mudar_abertura(liga) { return t.dizer(format!("Não consegui mudar: {e}"), cx); } }
                t.abre = liga;
                // É a mesma chave do Lince em Inicialização.
                if let Some(p) = t.local.inicio.iter_mut().flatten().find(|p| p.cuidado() == Some(Cuidado::Lince)) { p.ligado = liga; }
                cx.notify();
            }, cx)))
            .child(self.linha_de_ajuste("app-window", "Continuar ao fechar a janela", fechar).child(self.chave("continuar", "Continuar ao fechar a janela".into(), self.ligado(CONTINUAR.0), |t, l, _, cx| t.ligar(CONTINUAR.0, l, cx), cx)));
        let folha = if !tecnico { folha } else {
            folha.child(parte("Avisar sobre os PCs acompanhados")).children(self.avisos.iter().map(|x| {
                let tipo = x.tipo;
                self.linha_de_ajuste("triangle-alert", &primeira_maiuscula(x.nome), "").py(px(8.)).child(self.chave(SharedString::from(format!("aviso-{tipo}")), x.nome.to_string(), x.ligado, move |t, liga, _, cx| {
                    let r = t.nucleo.central.as_ref().map(|k| k.ligar_aviso(tipo, liga));
                    if let Some(Err(e)) = r { t.dizer(format!("Não consegui mudar: {e}"), cx); }
                    t.reler_ajustes(cx);
                }, cx))
            })).child(calmo(&c, if exemplo { "Os dados de exemplo não enviam avisos." } else { "Os avisos deste PC ficam em Componentes, Limites. O mesmo problema no mesmo PC só avisa de novo depois de 7 dias, ou antes se piorar muito." }))
        };
        let folha = folha.child(parte("Avisos do Windows")).child(self.linha_de_ajuste("messages-square", "Testar um aviso", "Se não aparecer, veja em Configurações do Windows, Sistema, Notificações.").child(botao(&c, "testar", "Enviar um teste", false).on_click(cx.listener(|t, _, _, cx| {
                let frase = if t.nucleo.exemplo { "Nos dados de exemplo, nada é enviado.".into() } else { match notificar("Teste do Lince", "Os avisos vão chegar assim. Clique para abrir o app.", "ajustes") { Ok(()) => "Aviso enviado.".to_string(), Err(e) => format!("Não consegui enviar: {e}") } };
                t.dizer(frase, cx);
            }))))
            .child(parte("Atualizações")).child(self.linha_de_ajuste("download", "Procurar versão nova", "Uma vez por dia, no GitHub. Nenhum dado deste PC vai junto.").child(self.chave("procurar-versao", "Procurar versão nova".into(), self.ligado(ATUALIZACAO.0), |t, l, _, cx| t.ligar(ATUALIZACAO.0, l, cx), cx)))
            .child(parte("Permissões")).child(self.linha_de_ajuste("shield", if adm { "Administrador" } else { "Usuário padrão" }, if adm { "Dá para mudar os programas que abrem para todas as contas deste PC." } else { "Mudar um programa que abre para todas as contas deste PC pede administrador." })
                .when(!adm, |d| d.child(botao(&c, "administrador", "Abrir como administrador", false).on_click(cx.listener(|t, _, _, cx| {
                    if t.nucleo.exemplo { t.dizer("Nos dados de exemplo, nada é aberto.", cx) } else if abrir_como_administrador() { t.pedir(Pedido::Sair) } else { t.dizer("O Lince continua como usuário padrão.", cx) }
                })))))
            .child(self.linha_de_ajuste("eye-off", "Privacidade", "Não coleta sites, títulos de janelas, arquivos, teclas nem a tela. Sem convite de um técnico, nada sai deste PC. Com convite e aprovação, o técnico recebe o uso por minuto (o que também mostra quando o PC esteve ligado), as falhas, a saúde das peças e os programas que mais usam o PC, que travam ou que abrem com o Windows."));
        div().id("configuracoes").flex_1().min_h(px(0.)).child(v_flex().size_full().overflow_y_scrollbar().child(folha))
    }

    pub fn sobre(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let c = self.cores;
        let abre = |cx: &mut Context<Self>, caminho: &'static str| clique(cx, move |_, cx| cx.open_url(&format!("{REPOSITORIO}{caminho}")));
        let em_breve = |cx: &mut Context<Self>| clique(cx, |t, cx| t.dizer("O site do Lince ainda não está no ar.", cx));
        let cima = |id: &'static str, figura: AnyElement, nome: &'static str, onde: &'static str| h_flex().id(id).role(Role::Link).aria_label(nome).tab_index(0).p(px(18.)).gap(px(14.)).items_center().cursor_pointer().hover(|s| s.bg(c.calmo.opacity(0.35))).focus_visible(|s| s.bg(c.calmo.opacity(0.6)))
            .child(div().size(px(44.)).flex().flex_shrink_0().items_center().justify_center().child(figura)).child(v_flex().flex_1().min_w(px(0.)).child(titulo(nome, 16.)).child(calmo(&c, onde))).child(icone("external-link").small().text_color(c.suave));
        let atalho = |nome: &'static str, desenho: &'static str| h_flex().id(nome).role(Role::Link).aria_label(nome).tab_index(0).flex_1().min_w(px(0.)).py(px(11.)).px(px(4.)).gap(px(6.)).items_center().justify_center().cursor_pointer().text_size(px(12.)).text_color(c.suave).whitespace_nowrap().hover(|s| s.text_color(c.tinta).bg(c.calmo.opacity(0.35))).focus_visible(|s| s.text_color(c.tinta).underline())
            .child(icone(desenho).small().flex_shrink_0()).child(nome);
        let pe = || h_flex().border_t_1().border_color(c.linha);
        let folha = v_flex().w_full().max_w(px(860.)).mx_auto().gap(px(12.)).pb(px(14.))
            .child(cartao(&c).flex_row().p(px(24.)).gap(px(24.)).items_center().child(lince(&c, Situacao::Atencao, 0, 96.))
                .child(v_flex().flex_1().min_w(px(0.)).gap(px(6.)).child(h_flex().gap(px(10.)).items_center().child(titulo("Lince", 28.)).child(pilula(&c, concat!("Beta ", env!("CARGO_PKG_VERSION")))))
                    .child("Mostra a saúde do seu PC e explica por que ele trava.").child(calmo(&c, "Está em testes e pode ter erros. Feito em 2026.")))
                .child(v_flex().w(px(184.)).flex_shrink_0().gap(px(8.))
                    .child(botao(&c, "novidades", "Novidades", false).on_click(abre(cx, "/releases")))
                    .child(botao(&c, "atualizacoes", "Verificar atualizações", false).on_click(cx.listener(|t, _, _, cx| t.procurar_versao(cx))))
                    .child(botao(&c, "sair", "Sair do Lince", false).on_click(cx.listener(|t, _, _, _| t.pedir(Pedido::Sair))))))
            .child(h_flex().gap(px(12.)).items_stretch()
                .child(cartao(&c).flex_1().min_w(px(0.)).child(cima("site", lince(&c, Situacao::Atencao, 0, 40.).into_any_element(), "Site do Lince", "Endereço em breve").on_click(em_breve(cx)))
                    .child(pe().children([("Download", "download"), ("Guia do usuário", "book-open"), ("Alterações", "file-text")].map(|(t, d)| atalho(t, d).on_click(em_breve(cx))))))
                .child(cartao(&c).flex_1().min_w(px(0.)).child(cima("github", icone("github").size(px(34.)).into_any_element(), "Repositório no GitHub", "github.com/henryzsh/lince").on_click(abre(cx, "")))
                    .child(pe().children([("Problemas", "circle-dot", "/issues"), ("Discussões", "messages-square", "/discussions"), ("Lançamentos", "tag", "/releases")].map(|(t, d, u)| atalho(t, d).on_click(abre(cx, u)))))));
        div().id("sobre").flex_1().min_h(px(0.)).child(v_flex().size_full().overflow_y_scrollbar().child(folha))
    }
}
