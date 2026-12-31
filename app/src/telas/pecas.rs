//! Cores e pedaços de tela que se repetem.
use crate::dados::Situacao;
use gpui_kit::{component::{chart::AreaChart, h_flex, v_flex, Icon}, prelude::FluentBuilder as _, *};

#[derive(Clone, Copy)]
pub struct Cores {
    pub fundo: Hsla, pub papel: Hsla, pub tinta: Hsla, pub suave: Hsla, pub linha: Hsla, pub calmo: Hsla,
    pub ruim: Hsla, pub medio: Hsla, pub medio_texto: Hsla, pub bom: Hsla,
    // Uma cor por recurso. Vermelho e amarelo ficam só para problema.
    pub mem: Hsla, pub disco: Hsla, pub cpu: Hsla, pub rede: Hsla,
}

pub fn cores(escuro: bool) -> Cores {
    let c = |claro: u32, noite: u32| Hsla::from(rgb(if escuro { noite } else { claro }));
    Cores {
        fundo: c(0xe8eef0, 0x0e1a1e), papel: c(0xffffff, 0x17272d), tinta: c(0x143039, 0xe3ecee), suave: c(0x4a626b, 0x9fb4bb),
        linha: c(0xc5d2d6, 0x2d434b), calmo: c(0xc9d8db, 0x2f4750), ruim: c(0xb3261e, 0xff8478), medio: c(0xe0a63a, 0xd99b2b),
        medio_texto: c(0x7d4f00, 0xf0be62), bom: c(0x1c7464, 0x4fb8a3), mem: c(0x6b54c6, 0xa594f5), disco: c(0x0f7c9c, 0x4fc0e0),
        cpu: c(0x2f62c4, 0x7ea6ff), rede: c(0xa03f93, 0xd58fd0),
    }
}

impl Cores {
    pub fn de(&self, s: Situacao) -> Hsla {
        match s { Situacao::Problema => self.ruim, Situacao::Atencao => self.medio_texto, Situacao::Juntando => self.suave, Situacao::Bom => self.bom }
    }
}

/// Forma além da cor: quem não distingue vermelho de verde também entende.
pub fn sinal(c: &Cores, s: Situacao) -> Div {
    let forma = match s { Situacao::Problema => "◆", Situacao::Atencao => "■", Situacao::Juntando => "○", Situacao::Bom => "●" };
    div().w(px(16.)).flex_shrink_0().text_size(px(11.)).text_color(c.de(s)).child(forma)
}

pub fn titulo(texto: impl Into<SharedString>, tamanho: f32) -> Div {
    div().font_family("Bahnschrift").font_weight(FontWeight::SEMIBOLD).text_size(px(tamanho)).line_height(relative(1.25)).child(texto.into())
}
pub fn calmo(c: &Cores, texto: impl Into<SharedString>) -> Div {
    div().text_size(px(13.)).text_color(c.suave).child(texto.into())
}
pub fn cartao(c: &Cores) -> Div {
    v_flex().rounded(px(8.)).bg(c.papel).border_1().border_color(c.linha).overflow_hidden()
}
pub fn pilula(c: &Cores, texto: impl Into<SharedString>) -> Div {
    div().px(px(8.)).rounded(px(10.)).bg(c.calmo).text_size(px(12.)).font_weight(FontWeight::SEMIBOLD).child(texto.into())
}
/// Uma aba, na barra de título ou dentro de uma tela.
pub fn aba(c: &Cores, nome: &'static str, atual: bool) -> Stateful<Div> {
    let c = *c;
    h_flex().id(nome).role(Role::Tab).aria_label(nome).aria_selected(atual).tab_index(0).h(px(30.)).px(px(10.)).gap(px(6.)).items_center().rounded(px(6.)).text_size(px(13.))
        .text_color(if atual { c.tinta } else { c.suave }).when(atual, |d| d.bg(c.calmo).font_weight(FontWeight::SEMIBOLD)).when(!atual, |d| d.hover(|s| s.bg(c.calmo.opacity(0.5))))
        .focus_visible(|s| s.border_1().border_color(c.tinta)).child(nome)
}
pub fn icone(nome: &str) -> Icon {
    Icon::empty().path(format!("icons/{nome}.svg"))
}

pub struct Medidor {
    pub nome: &'static str,
    pub cor: Hsla,
    pub canto: &'static str,
    pub valor: String,
    pub cor_valor: Hsla,
    pub unidade: String,
    pub nota: String,
}

pub fn medidor(c: &Cores, m: Medidor, grafico: Option<AnyElement>) -> Stateful<Div> {
    cartao(c).id(m.nome).role(Role::Group).aria_label(format!("{}: {} {}. {}", m.nome, m.valor, m.unidade, m.nota)).flex_1().min_w(px(0.)).h(px(156.))
        .child(v_flex().px(px(14.)).pt(px(10.))
            .child(h_flex().justify_between().text_size(px(13.)).text_color(c.suave)
                .child(h_flex().gap_2().items_center().min_w(px(0.)).child(div().size(px(8.)).flex_shrink_0().rounded(px(2.)).bg(m.cor)).child(div().truncate().child(m.nome)))
                .child(m.canto))
            .child(h_flex().items_end().gap_1()
                .child(titulo(m.valor, 28.).line_height(px(36.)).text_color(m.cor_valor))
                .child(div().text_size(px(13.)).line_height(px(26.)).text_color(c.suave).child(m.unidade)))
            .child(div().text_size(px(12.)).text_color(c.suave).truncate().child(m.nota)))
        .child(div().flex_1().w_full().min_h(px(0.)).children(grafico))
}

/// `pontos` maior que a lista deixa espaço para o que ainda não foi medido.
pub fn curva(id: &'static str, v: impl IntoIterator<Item = f64>, teto: f64, pontos: usize, cor: Hsla) -> AnyElement {
    let v: Vec<(usize, f64)> = v.into_iter().enumerate().collect();
    AreaChart::new(v).id(id).interactive(false).appear(false).x(|p: &(usize, f64)| p.0.to_string()).y(|p| p.1).y_domain(0., teto).point_count(pontos)
        .x_axis(false).y_axis(false).grid(false).linear().stroke(cor)
        .fill(linear_gradient(0., linear_color_stop(cor.opacity(0.35), 1.), linear_color_stop(cor.opacity(0.02), 0.)))
        .into_any_element()
}

pub fn barras(v: &[u32], cor: Hsla) -> AnyElement {
    let maior = v.iter().copied().max().unwrap_or(0).max(1) as f32;
    h_flex().size_full().items_end().px(px(14.)).pt(px(8.)).gap(px(6.))
        .children(v.iter().map(|x| div().flex_1().rounded_t(px(2.)).bg(cor).h(relative(*x as f32 / maior)).min_h(px(1.)))).into_any_element()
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
pub fn dia_curto(t: i64, fuso: i64) -> String {
    time::OffsetDateTime::from_unix_timestamp(t + fuso).map_or_else(|_| String::new(), |d| {
        format!("{} {:02}", ["seg", "ter", "qua", "qui", "sex", "sáb", "dom"][d.weekday().number_days_from_monday() as usize], d.day())
    })
}

pub fn tamanho(mb: u32) -> String {
    if mb >= 1024 { format!("{:.1} GB", mb as f32 / 1024.).replace('.', ",") } else { format!("{mb} MB") }
}

pub fn media(v: impl IntoIterator<Item = u8>) -> Option<u32> {
    let (soma, quantos) = v.into_iter().fold((0u32, 0u32), |a, x| (a.0 + x as u32, a.1 + 1));
    (quantos > 0).then(|| (soma + quantos / 2) / quantos)
}

/// Uso em uma palavra, para quem não é da área.
pub fn em_palavras(uso: Option<u32>) -> &'static str {
    match uso { None => "Não medido", Some(91..) => "No limite", Some(70..) => "Alto", Some(_) => "Tranquilo" }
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
    use super::{data, dia_curto, em_palavras, ha, media, n, sem_acento, tamanho};

    #[test]
    fn textos_de_tempo_e_numero() {
        assert_eq!([ha(0), ha(89), ha(120), ha(7200), ha(3 * 86400)], ["agora", "agora", "há 2 min", "há 2 h", "há 3 dias"]);
        assert_eq!((data(0, -3 * 3600), dia_curto(0, 0)), ("31/12 21:00".into(), "qui 01".into()));
        assert_eq!((media([]), media([1, 2]), n(1, "PC", "PCs"), n(0, "PC", "PCs")), (None, Some(2), "1 PC".into(), "0 PCs".into()));
        assert_eq!([None, Some(0), Some(69), Some(70), Some(90), Some(91)].map(em_palavras), ["Não medido", "Tranquilo", "Tranquilo", "Alto", "Alto", "No limite"]);
        assert_eq!((tamanho(512), tamanho(1536), sem_acento("Memória CHEIA")), ("512 MB".into(), "1,5 GB".into(), "memoria cheia".into()));
    }
}
