//! Inicialização: todos os programas do PC, cada um com a chave de abrir junto com o Windows.
use super::{este_pc::{corta, grande}, pecas::*, Tela};
use crate::{dados::programas_do_inicio, inicio::{mudar, Cuidado, Erro}};
use gpui_kit::{component::{button::ButtonVariant, h_flex, scroll::ScrollableElement as _, switch::Switch, v_flex, WindowExt as _}, prelude::FluentBuilder as _, *};

impl Tela {
    pub fn ler_inicio(&mut self, cx: &mut Context<Self>) {
        self.local.inicio = None;
        let exemplo = self.nucleo.exemplo;
        // Abrir o menu Iniciar inteiro demora: fora da linha da janela, para ela não congelar.
        let ler = cx.background_executor().spawn(async move { programas_do_inicio(exemplo) });
        cx.spawn(async move |this, cx| {
            let mut l = ler.await;
            // Quem está ativado vem primeiro. A ordem só muda ao entrar na tela, para a linha não fugir do clique.
            l.sort_by_key(|p| (!p.ligado, sem_acento(&p.nome)));
            let _ = this.update(cx, |t, cx| { t.local.inicio = Some(l); cx.notify(); });
        }).detach();
    }

    /// Uma chave que desliza, com a palavra ao lado.
    pub fn chave(&self, id: impl Into<ElementId>, nome: String, ligada: bool, muda: impl Fn(&mut Self, bool, &mut Window, &mut Context<Self>) + 'static, cx: &mut Context<Self>) -> Div {
        h_flex().flex_shrink_0().gap(px(10.)).items_center().child(Switch::new(id).accessibility_label(nome).checked(ligada).on_click(cx.listener(move |t, ligar: &bool, w, cx| muda(t, *ligar, w, cx))))
            .child(div().w(px(74.)).text_size(px(13.)).when(!ligada, |d| d.text_color(self.cores.suave)).child(if ligada { "Ativado" } else { "Desativado" }))
    }

    pub fn inicializacao(&self, corpo: Div, largura: Pixels, cx: &mut Context<Self>) -> Div {
        let (c, g, tecnico) = (self.cores, grande(largura), self.nucleo.central.is_some());
        let Some(todos) = &self.local.inicio else { return corpo.child(vazio(&c, "Lendo os programas deste PC…", false)) };
        let procura = sem_acento(self.busca.read(cx).value().trim());
        let (nome, editor, abre) = (px(if g { 330. } else { 250. }), px(if g { 260. } else { 190. }), px(150.));
        let linhas: Vec<AnyElement> = todos.iter().enumerate().filter(|(_, p)| sem_acento(&format!("{} {}", p.nome, p.editora.as_deref().unwrap_or_default())).contains(&procura)).map(|(i, p)| {
            let exe = if p.cuidado() == Some(Cuidado::Lince) { "lince.exe" } else { "" };
            h_flex().h(px(if g { 40. } else { 34. })).flex_shrink_0().px(px(16.)).items_center().hover(|s| s.bg(c.calmo.opacity(0.35)))
                .child(h_flex().w(nome).flex_shrink_0().pr(px(12.)).gap(px(12.)).items_center().child(self.logo_de(exe, p.icone.as_ref(), 20.)).child(corta(p.nome.clone())))
                .child(corta(p.editora.clone().unwrap_or_else(|| "Não informado".into())).w(editor).flex_shrink_0().pr(px(12.)).text_color(c.suave))
                .child(self.chave(("abre", i), format!("Abrir {} com o PC", p.nome), p.ligado, move |t, ligar, w, cx| t.pedir_abertura(i, ligar, w, cx), cx).w(abre))
                .child(corta(if tecnico { p.comando.clone() } else { String::new() }).flex_1().pl(px(12.)).font_family("Consolas").text_size(px(12.)).text_color(c.suave)).into_any_element()
        }).collect();
        let nada = linhas.is_empty();
        corpo.child(div().text_color(c.suave).child("Todos os programas deste PC. Ative os que devem abrir sozinhos quando você liga o computador. Desativar não desinstala. Se não souber o que é, deixe como está."))
            .child(cartao(&c).flex_1().min_h(px(0.))
                .child(h_flex().h(px(38.)).flex_shrink_0().px(px(16.)).items_center().border_b_1().border_color(c.linha).text_size(px(13.)).text_color(c.suave)
                    .child(div().w(nome).flex_shrink_0().child("Nome")).child(div().w(editor).flex_shrink_0().child("Editor")).child(div().w(abre).flex_shrink_0().child("Abre com o PC")).when(tecnico, |d| d.child(div().pl(px(12.)).child("Comando"))))
                .child(div().id("inicio").role(Role::List).aria_label("Programas deste PC").flex_1().min_h(px(0.)).child(v_flex().size_full().overflow_y_scrollbar().children(linhas).when(nada, |d| d.child(vazio(&c, "Nenhum programa com esse nome.", false)))))
                .child(h_flex().h(px(36.)).flex_shrink_0().px(px(16.)).justify_between().items_center().border_t_1().border_color(c.linha).text_size(px(12.)).text_color(c.suave)
                    .child(format!("{} de {} abrem com o PC", todos.iter().filter(|p| p.ligado).count(), todos.len())).child("Vale na próxima vez que o PC ligar.")))
    }

    fn pedir_abertura(&mut self, i: usize, ligar: bool, window: &mut Window, cx: &mut Context<Self>) {
        let cuidado = self.local.inicio.as_ref().and_then(|l| l.get(i)).and_then(|p| p.cuidado());
        let (titulo, texto) = match cuidado.filter(|_| !ligar) {
            None => return self.mudar_inicio(i, ligar, cx),
            Some(Cuidado::Lince) => ("Desativar o Lince?", "Ele deixa de avisar quando algo vai mal, até você abrir o Lince."),
            Some(Cuidado::Seguranca) => ("Desativar a Segurança do Windows?", "É ela que mostra os avisos de vírus. O melhor é deixar como está."),
        };
        let tela = cx.entity().downgrade();
        window.open_alert_dialog(cx, move |d, _, _| {
            let tela = tela.clone();
            d.title(titulo).description(texto).show_cancel(true).cancel_text("Cancelar").ok_text("Desativar").ok_variant(ButtonVariant::Danger)
                .on_ok(move |_, _, cx| { let _ = tela.update(cx, |t, cx| t.mudar_inicio(i, ligar, cx)); true })
        });
    }

    fn mudar_inicio(&mut self, i: usize, ligar: bool, cx: &mut Context<Self>) {
        let exemplo = self.nucleo.exemplo;
        let Some(p) = self.local.inicio.as_mut().and_then(|l| l.get_mut(i)) else { return };
        let r = if exemplo { Ok(p.cadastros.clone()) } else { mudar(p, ligar) };
        let nome = p.nome.clone();
        match r {
            Ok(cadastros) => {
                p.cadastros = cadastros;
                p.ligado = ligar;
                if p.cuidado() == Some(Cuidado::Lince) { self.abre = ligar; }
                if exemplo { self.dizer("Nos dados de exemplo, nada muda neste PC.", cx); }
            }
            Err(Erro::Administrador) => self.dizer(format!("{nome} abre para todas as contas deste PC. Para mudar, use Configurações, Abrir como administrador."), cx),
            Err(Erro::SoNoWindows) => {
                self.dizer(format!("O Windows só deixa mudar {nome} nas Configurações dele. Abri a tela certa para você."), cx);
                crate::leitura::abrir_configuracoes("startupapps");
            }
            Err(Erro::Outro(e)) => self.dizer(format!("Não consegui mudar {nome}: {e}"), cx),
        }
        cx.notify();
    }
}
