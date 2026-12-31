//! Cores e pedaços de tela que se repetem.
use crate::dados::Situacao;
use gpui_kit::{component::{chart::AreaChart, h_flex, v_flex, Icon}, prelude::FluentBuilder as _, *};

#[derive(Clone, Copy)]
pub struct Cores {
    pub fundo: Hsla, pub papel: Hsla, pub tinta: Hsla, pub suave: Hsla, pub linha: Hsla, pub calmo: Hsla,
    /// Verde dos olhos do lince: o que está escolhido ou certo, e o botão principal.
    pub acento: Hsla,
    pub ruim: Hsla,
    /// Só no fundo de quem mais usa.
    pub calor: Hsla,
    // Uma cor por recurso. O vermelho fica só para problema.
    pub mem: Hsla, pub disco: Hsla, pub cpu: Hsla, pub rede: Hsla, pub gpu: Hsla,
}

/// Só claro por enquanto, pedido do dono.
pub fn cores() -> Cores {
    let c = |x: u32| Hsla::from(rgb(x));
    Cores {
        fundo: c(0xf3f3f3), papel: c(0xfbfbfb), tinta: c(0x1b1b1b), suave: c(0x5e5e64), linha: c(0xe2e2e5), calmo: c(0xe9e9ec), acento: c(0x47760f), ruim: c(0xb3261e), calor: c(0xf3b65c),
        mem: c(0x6b54d6), disco: c(0xb07100), cpu: c(0x2a6fca), rede: c(0x0c8783), gpu: c(0xcf3268),
    }
}

impl Cores {
    /// Os cinco recursos, na ordem em que o app mostra.
    pub fn recursos(&self) -> [(&'static str, Hsla); 5] {
        [("CPU", self.cpu), ("Memória", self.mem), ("Disco", self.disco), ("Rede", self.rede), ("GPU", self.gpu)]
    }
    pub fn de(&self, s: Situacao) -> Hsla {
        match s { Situacao::Problema | Situacao::Atencao => self.ruim, Situacao::Juntando => self.suave, Situacao::Bom => self.acento }
    }
}

/// A bolinha: vermelha, verde ou vazada. Sempre com o texto do estado ao lado.
pub fn sinal(c: &Cores, s: Situacao) -> Div {
    let bola = div().size(px(10.)).rounded_full();
    div().w(px(18.)).flex_shrink_0().child(if s == Situacao::Juntando { bola.border_2().border_color(c.suave) } else { bola.bg(c.de(s)) })
}

/// Sem bolinha é o lince padrão, igual em todo lugar. No recado, os olhos mudam com o estado, e a bolinha conta os problemas.
pub fn lince(c: &Cores, s: Situacao, quantos: usize, lado: f32) -> Div {
    div().relative().flex_shrink_0().size(px(lado)).child(img(if s == Situacao::Problema { "lince-problema.svg" } else { "lince-atencao.svg" }).size(px(lado)))
        .when(quantos > 0, |d| d.child(h_flex().absolute().top(px(-3.)).right(px(-7.)).min_w(px(22.)).h(px(22.)).px(px(5.)).justify_center().items_center().rounded_full().border_2().border_color(c.papel)
            .bg(c.ruim).text_color(rgb(0xffffff)).text_size(px(12.)).line_height(px(16.)).font_weight(FontWeight::SEMIBOLD).child(quantos.to_string())))
}

pub fn titulo(texto: impl Into<SharedString>, tamanho: f32) -> Div {
    div().text_size(px(tamanho)).line_height(relative(1.25)).child(texto.into())
}
pub fn calmo(c: &Cores, texto: impl Into<SharedString>) -> Div {
    div().text_size(px(13.)).text_color(c.suave).child(texto.into())
}
pub fn cartao(c: &Cores) -> Div {
    v_flex().rounded(px(8.)).bg(c.papel).border_1().border_color(c.linha).overflow_hidden()
}
pub fn pilula(c: &Cores, texto: impl Into<SharedString>) -> Div {
    div().flex_shrink_0().px(px(8.)).rounded(px(9.)).bg(c.calmo).text_size(px(12.)).line_height(px(18.)).child(texto.into())
}
/// Um link do cabeçalho, com um traço verde curto embaixo do atual.
pub fn elo(c: &Cores, nome: &'static str, atual: bool) -> Stateful<Div> {
    let c = *c;
    h_flex().id(nome).role(Role::Tab).aria_label(nome).aria_selected(atual).tab_index(0).relative().h_full().px(px(12.)).gap(px(6.)).items_center().cursor_pointer()
        .text_color(if atual { c.tinta } else { c.suave }).hover(|s| s.text_color(c.tinta)).focus_visible(|s| s.border_1().border_color(c.acento))
        .child(nome).when(atual, |d| d.child(h_flex().absolute().left_0().right_0().bottom(px(5.)).justify_center().child(div().w(px(20.)).h(px(3.)).rounded(px(2.)).bg(c.acento))))
}
/// Um botão do app. `forte` é o verde, só no que mais ajuda.
pub fn botao(c: &Cores, id: impl Into<ElementId>, texto: impl Into<SharedString>, forte: bool) -> Stateful<Div> {
    let (c, texto) = (*c, texto.into());
    let d = h_flex().id(id).role(Role::Button).aria_label(texto.clone()).tab_index(0).flex_shrink_0().h(px(32.)).px(px(14.)).gap(px(6.)).items_center().justify_center().rounded(px(6.)).border_1().cursor_pointer().text_size(px(14.));
    if forte { d.bg(c.acento).border_color(c.acento).text_color(rgb(0xffffff)).hover(|s| s.bg(c.acento.opacity(0.88))).focus_visible(|s| s.border_color(c.tinta)) }
    else { d.bg(c.papel).border_color(c.linha).hover(|s| s.bg(c.calmo)).focus_visible(|s| s.border_color(c.acento)) }.child(texto)
}
pub fn icone(nome: &str) -> Icon {
    Icon::empty().path(format!("icons/{nome}.svg"))
}

/// O quadradinho colorido com o desenho de uma peça.
pub fn quadro(desenho: &str, cor: Hsla) -> Div {
    div().size(px(36.)).flex().flex_shrink_0().items_center().justify_center().rounded(px(6.)).bg(cor.opacity(0.16)).text_color(cor).child(icone(desenho).size(px(18.)))
}

/// Uma célula que pode ficar laranja: só em quem mais usa.
pub fn calor(c: &Cores, d: Div, forca: f64) -> Div {
    d.when(forca > 0., |d| d.bg(c.calor.opacity(forca.min(1.) as f32 * 0.48)))
}

/// Uma de poucas opções, lado a lado.
pub fn opcao(c: &Cores, id: impl Into<ElementId>, texto: &'static str, atual: bool) -> Stateful<Div> {
    let c = *c;
    h_flex().id(id).role(Role::Button).aria_label(texto).aria_selected(atual).tab_index(0).h(px(26.)).px(px(12.)).rounded(px(5.)).items_center().cursor_pointer().text_size(px(13.)).whitespace_nowrap()
        .when(atual, |d| d.bg(c.papel).border_1().border_color(c.linha)).when(!atual, |d| d.text_color(c.suave).border_1().border_color(c.calmo).hover(|s| s.text_color(c.tinta))).focus_visible(|s| s.border_color(c.acento)).child(texto)
}
pub fn opcoes(c: &Cores) -> Div {
    h_flex().flex_shrink_0().p(px(2.)).rounded(px(7.)).bg(c.calmo)
}

/// Uma lista que diz por que está vazia.
pub fn vazio(c: &Cores, texto: impl Into<SharedString>, bom: bool) -> Div {
    h_flex().p(px(24.)).justify_center().items_center().text_color(c.suave).when(bom, |d| d.child(sinal(c, Situacao::Bom))).child(texto.into())
}

/// Nome em cinza e valor, um embaixo do outro.
pub fn dado(c: &Cores, nome: impl Into<SharedString>, valor: impl Into<SharedString>, nota: &str) -> Div {
    v_flex().min_w(px(0.)).child(div().text_size(px(12.)).text_color(c.suave).child(nome.into()))
        .child(h_flex().items_baseline().gap(px(6.)).whitespace_nowrap().child(div().text_size(px(20.)).font_weight(FontWeight::LIGHT).child(valor.into())).child(div().text_size(px(12.)).text_color(c.suave).child(nota.to_string())))
}
pub fn fato(c: &Cores, nome: impl Into<SharedString>, valor: impl Into<SharedString>) -> Div {
    h_flex().gap(px(16.)).justify_between().text_size(px(13.)).child(div().flex_shrink_0().text_color(c.suave).child(nome.into())).child(div().min_w(px(0.)).truncate().child(valor.into()))
}

/// O cartão de um número, com a tendência ao fundo.
pub struct Medidor {
    pub nome: &'static str,
    pub cor: Hsla,
    /// O teto da escala, no canto.
    pub canto: String,
    pub valor: String,
    pub unidade: String,
    pub nota: String,
    pub limite: bool,
    pub curva: Option<AnyElement>,
    /// Onde a curva começa: quem tem número comprido precisa de mais espaço.
    pub de: f32,
    pub escolhido: bool,
}

/// `g`: a janela é grande. Quem chama põe o clique e a largura.
pub fn medidor(c: &Cores, m: Medidor, g: bool) -> Stateful<Div> {
    let c = *c;
    let mut d = div();
    d.style().flex_grow = Some(1.);
    d.id(m.nome).role(Role::Button).aria_label(format!("{}: {} {}. {}", m.nome, m.valor, m.unidade, m.nota)).aria_selected(m.escolhido).tab_index(0).relative().flex_basis(px(0.)).min_w(px(0.)).h_full().px(px(if g { 16. } else { 14. })).pt(px(if g { 12. } else { 8. }))
        .group(m.nome).cursor_pointer().focus_visible(|s| s.bg(c.calmo.opacity(0.6)))
        // A linha fina no alto é o teto da escala.
        .when(m.curva.is_some(), |d| d.child(div().absolute().top(px(24.)).left(relative(0.3)).right_0().h(px(1.)).bg(linear_gradient(90., linear_color_stop(c.linha.opacity(0.), 0.), linear_color_stop(c.linha, 0.5))))
            .child(div().absolute().top(px(if g { 5. } else { 4. })).right(px(16.)).text_size(px(12.)).text_color(c.suave).child(m.canto)))
        .when_some(m.curva, |d, x| d.child(div().absolute().top(px(25.)).bottom_0().right_0().left(relative(m.de)).child(x)
            .child(div().absolute().inset_0().bg(linear_gradient(90., linear_color_stop(c.papel, 0.), linear_color_stop(c.papel.opacity(0.), 0.45))))))
        .child(v_flex().relative().gap(px(if g { 3. } else { 0. }))
            .child(h_flex().gap(px(8.)).items_center().text_size(px(13.)).whitespace_nowrap().child(div().size(px(7.)).flex_shrink_0().rounded_full().bg(m.cor)).child(m.nome))
            .child(h_flex().items_baseline().gap(px(4.)).whitespace_nowrap()
                .child(div().text_size(px(if g { 35. } else { 27. })).line_height(relative(1.2)).font_weight(FontWeight::LIGHT).when(m.limite, |d| d.text_color(c.ruim)).child(m.valor))
                .child(div().text_size(px(if g { 16. } else { 14. })).font_weight(FontWeight::LIGHT).text_color(c.suave).child(m.unidade)))
            .child(div().text_size(px(12.)).truncate().text_color(if m.limite { c.ruim } else { c.suave }).child(m.nota)))
        .child(div().absolute().left_0().right_0().bottom_0().h(px(3.)).when(m.escolhido, |d| d.bg(c.acento)).when(!m.escolhido, |d| d.group_hover(m.nome, |s| s.bg(c.linha))))
}

// ---------- Gráficos ----------
/// A linha e o que fica embaixo dela. Onde falta medida, a linha se interrompe.
fn pintar(b: Bounds<Pixels>, v: &[Option<f64>], teto: f64, cor: Hsla, cheio: bool, tracos: bool, window: &mut Window) {
    let passo = b.size.width / (v.len().max(2) - 1) as f32;
    let ponto = |i: usize, y: f64| point(b.origin.x + passo * i as f32, b.origin.y + b.size.height * (1. - (y / teto).clamp(0., 1.) as f32));
    let base = b.origin.y + b.size.height;
    let mut i = 0;
    while i < v.len() {
        let mut trecho = vec![];
        while let Some(Some(y)) = v.get(i) { trecho.push(ponto(i, *y)); i += 1; }
        i += 1;
        let (Some(a), Some(z)) = (trecho.first().copied(), trecho.last().copied()) else { continue };
        if trecho.len() == 1 {
            // Uma medida sozinha entre dois buracos ainda precisa aparecer.
            window.paint_quad(fill(Bounds::centered_at(a, size(px(3.), px(3.))), cor));
            continue;
        }
        if cheio {
            let mut p = PathBuilder::fill();
            p.move_to(point(a.x, base));
            for x in &trecho { p.line_to(*x); }
            p.line_to(point(z.x, base));
            p.close();
            if let Ok(p) = p.build() { window.paint_path(p, linear_gradient(180., linear_color_stop(cor.opacity(0.26), 0.), linear_color_stop(cor.opacity(0.04), 1.))); }
        }
        let mut p = PathBuilder::stroke(px(if tracos { 1.4 } else { 1.8 }));
        if tracos { p = p.dash_array(&[px(4.), px(3.)]); }
        p.move_to(a);
        for x in &trecho[1..] { p.line_to(*x); }
        if let Ok(p) = p.build() { window.paint_path(p, cor); }
    }
}

/// Um gráfico grande. `segunda` é uma linha tracejada por cima. Devolve também onde ele foi desenhado, para achar o ponteiro.
pub fn grafico(c: &Cores, v: Vec<Option<f64>>, segunda: Option<Vec<Option<f64>>>, teto: f64, cor: Hsla, area: std::rc::Rc<std::cell::Cell<Bounds<Pixels>>>) -> AnyElement {
    let linha = c.linha;
    canvas(move |b, _, _| area.set(b), move |b, _, window, _| {
        for i in 0..=4 {
            window.paint_quad(fill(Bounds::new(point(b.origin.x, b.origin.y + (b.size.height - px(1.)) * (i as f32 / 4.)), size(b.size.width, px(1.))), linha));
        }
        pintar(b, &v, teto, cor, true, false, window);
        if let Some(s) = &segunda { pintar(b, s, teto, cor, false, true, window); }
    }).size_full().into_any_element()
}

/// `pontos` maior que a lista deixa espaço para o que ainda não foi medido.
pub fn curva(id: &'static str, v: impl IntoIterator<Item = f64>, teto: f64, pontos: usize, cor: Hsla) -> AnyElement {
    let v: Vec<(usize, f64)> = v.into_iter().enumerate().collect();
    AreaChart::new(v).id(id).interactive(false).appear(false).x(|p: &(usize, f64)| p.0.to_string()).y(|p| p.1).y_domain(0., teto).point_count(pontos)
        .x_axis(false).y_axis(false).grid(false).linear().stroke(cor)
        .fill(linear_gradient(0., linear_color_stop(cor.opacity(0.35), 1.), linear_color_stop(cor.opacity(0.02), 0.)))
        .into_any_element()
}

// ---------- Textos ----------
pub fn n(x: impl Into<i64>, um: &str, varios: &str) -> String {
    let x = x.into();
    format!("{x} {}", if x == 1 { um } else { varios })
}

pub fn ha(s: i64) -> String {
    let arred = |por: i64| (s + por / 2) / por;
    match s {
        ..90 => "agora".into(),
        ..3600 => format!("há {} min", arred(60)),
        ..172_800 => format!("há {} h", arred(3600)),
        _ => format!("há {} dias", arred(86400)),
    }
}

pub fn data(t: i64, fuso: i64) -> String {
    time::OffsetDateTime::from_unix_timestamp(t + fuso).map_or_else(|_| "data inválida".into(), |d| format!("{:02}/{:02} {:02}:{:02}", d.day(), u8::from(d.month()), d.hour(), d.minute()))
}
/// "31/12"
pub fn dia_mes(t: i64, fuso: i64) -> String {
    data(t, fuso).chars().take(5).collect()
}
/// "12.345"
pub fn inteiro(x: u64) -> String {
    let t = x.to_string();
    t.chars().enumerate().fold(String::new(), |a, (i, c)| a + if i > 0 && (t.len() - i) % 3 == 0 { "." } else { "" } + &c.to_string())
}
pub fn tamanho(mb: u32) -> String {
    if mb >= 1024 { format!("{:.1} GB", mb as f32 / 1024.).replace('.', ",") } else { format!("{mb} MB") }
}

/// Memória com uma casa: "3,5".
pub fn virgula(x: f64) -> String {
    format!("{x:.1}").replace('.', ",")
}
/// Em MB por segundo. Abaixo de 5 KB/s é barulho.
pub fn taxa(x: f64) -> String {
    if x >= 1. { format!("{} MB/s", virgula(x)) } else if x >= 0.005 { format!("{:.0} KB/s", x * 1024.) } else { "0".into() }
}
pub fn hora(t: i64, agora: i64, fuso: i64) -> String {
    if (t + fuso).div_euclid(86400) == (agora + fuso).div_euclid(86400) { format!("hoje, {}", &data(t, fuso)[6..]) } else { data(t, fuso) }
}

pub fn media(v: impl IntoIterator<Item = u8>) -> Option<u32> {
    let (soma, quantos) = v.into_iter().fold((0u32, 0u32), |a, x| (a.0 + x as u32, a.1 + 1));
    (quantos > 0).then(|| (soma + quantos / 2) / quantos)
}

/// Uso em uma palavra, para quem não é da área.
pub fn em_palavras(uso: Option<u32>) -> &'static str {
    match uso { None => "Não medido", Some(91..) => "No limite", Some(70..) => "Alto", Some(_) => "Normal" }
}

/// Para a busca: "Memória" e "memoria" são a mesma coisa.
pub fn sem_acento(s: &str) -> String {
    s.to_lowercase().chars().map(|c| match c {
        'á' | 'à' | 'â' | 'ã' | 'ä' => 'a', 'é' | 'ê' | 'è' => 'e', 'í' => 'i', 'ó' | 'ô' | 'õ' | 'ö' => 'o', 'ú' | 'ü' => 'u', 'ç' => 'c', c => c,
    }).collect()
}

#[cfg(test)]
mod testes {
    // Sem `*`: o GPUI também tem um `test`.
    use super::{data, dia_mes, em_palavras, ha, hora, inteiro, media, n, sem_acento, tamanho, taxa};

    #[test]
    fn textos_de_tempo_e_numero() {
        assert_eq!([ha(0), ha(89), ha(120), ha(7200), ha(3 * 86400)], ["agora", "agora", "há 2 min", "há 2 h", "há 3 dias"]);
        assert_eq!((data(0, -3 * 3600), dia_mes(0, 0)), ("31/12 21:00".into(), "01/01".into()));
        assert_eq!((media([]), media([1, 2]), n(1, "PC", "PCs"), n(0, "PC", "PCs")), (None, Some(2), "1 PC".into(), "0 PCs".into()));
        assert_eq!([None, Some(0), Some(69), Some(70), Some(90), Some(91)].map(em_palavras), ["Não medido", "Normal", "Normal", "Alto", "Alto", "No limite"]);
        assert_eq!((tamanho(512), tamanho(1536), sem_acento("Memória CHEIA")), ("512 MB".into(), "1,5 GB".into(), "memoria cheia".into()));
        assert_eq!([taxa(0.001), taxa(0.5), taxa(2.34)], ["0", "512 KB/s", "2,3 MB/s"]);
        assert_eq!([0, 999, 1000, 1234567].map(inteiro), ["0", "999", "1.000", "1.234.567"]);
        assert_eq!((hora(3600, 7200, 0), hora(-60, 7200, 0)), ("hoje, 01:00".into(), "31/12 23:59".into()));
    }
}
