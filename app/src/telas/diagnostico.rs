//! O diagnóstico de um PC: o que acontece, componentes, semana e falhas. Serve ao painel e a "Este PC".
use super::{pecas::*, Tela};
use crate::dados::{comeco, fuso, situacao, Situacao, MINIMO};
use gpui_kit::{component::{button::Button, h_flex, v_flex, Sizable}, prelude::FluentBuilder as _, *};
use lince_central::{regras::{Confianca, Nivel, Problema, Sinais, Valor}, sinais::Ocorrencia, Diagnostico, Situacao as Saude};

pub fn confianca(x: Confianca) -> &'static str {
    match x { Confianca::Confirmado => "Confirmado pelo Windows. ", Confianca::Provavel => "Causa provável. ", Confianca::SemCausaClara => "Sem causa clara. " }
}
pub fn num(s: &Sinais, nome: &str) -> Option<i64> {
    match s.get(nome) { Some(Valor::Numero(x)) => Some(*x), _ => None }
}
fn parte(texto: &'static str) -> Div {
    titulo(texto, 15.).pt(px(6.))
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

    fn causa(&self, p: &Problema, cx: &mut Context<Self>) -> Div {
        let c = self.cores;
        let s = if p.nivel == Nivel::Problema { Situacao::Problema } else { Situacao::Atencao };
        cartao(&c).p(px(12.)).gap(px(6.))
            .child(h_flex().items_start().gap_1().child(sinal(&c, s).pt(px(3.))).child(titulo(p.titulo.clone(), 15.).flex_1().min_w(px(0.))))
            .child(p.simples.clone())
            .children(p.faca.clone().map(|f| v_flex().child(div().font_weight(FontWeight::SEMIBOLD).child("O que fazer")).child(f)))
            .child(self.detalhes(format!("tec-{}-{}", p.regra, p.alvo), &p.titulo, || {
                v_flex().gap(px(6.)).text_size(px(13.))
                    .child(format!("{}{}", confianca(p.confianca), p.porque))
                    .children(p.passos.iter().enumerate().map(|(i, x)| h_flex().items_start().gap_2().child(format!("{}.", i + 1)).child(div().flex_1().min_w(px(0.)).child(x.clone()))))
            }, cx))
    }

    pub fn problemas(&self, d: &Diagnostico, vazio: &'static str, cx: &mut Context<Self>) -> Div {
        let c = self.cores;
        v_flex().gap(px(8.)).child(parte("O que está acontecendo"))
            .when(d.problemas.is_empty(), |v| v.child(calmo(&c, vazio)))
            .children(d.problemas.iter().map(|p| self.causa(p, cx)))
    }

    /// `local`: a tela "Este PC" já mostra o uso ao vivo, e não tem 7 dias de medição.
    pub fn componentes(&self, d: &Diagnostico, local: bool) -> Div {
        let (c, s) = (self.cores, &d.sinais);
        let mede = |v: Option<i64>, f: &dyn Fn(i64) -> String| v.map_or("não medido".into(), f);
        let vezes = |v: Option<i64>| mede(v, &|x| if x > 0 { format!("{} em 7 dias", n(x, "vez", "vezes")) } else { "nenhuma vez em 7 dias".into() });
        let erros = |v: Option<i64>| mede(v, &|x| if x > 0 { format!("{x} em 7 dias") } else { "nenhum em 7 dias".into() });
        let pct = |v: Option<i64>, onde: &str| v.map_or("uso ainda sem 1 hora medida".into(), |v| format!("{onde} acima de 90% em {v}% do tempo"));
        let mut linhas: Vec<(&str, String, Vec<String>)> = vec![];
        let discos = d.saude.as_ref().map_or(&[][..], |s| &s.discos);
        for x in discos {
            linhas.push(("hard-drive", if x.windows == Some(true) { "Disco do Windows".into() } else { "Disco".into() }, vec![
                x.nome.clone(),
                x.ssd.map_or("tipo não medido", |s| if s { "SSD" } else { "HD" }).into(),
                x.situacao.map_or("saúde não medida", |s| match s { Saude::Saudavel => "saudável", Saude::Alerta => "em alerta", Saude::Falha => "com falha" }).into(),
                x.desgaste.map_or("desgaste não medido".into(), |v| format!("{v}% de desgaste")),
                x.temperatura.map_or("temperatura não medida".into(), |v| format!("{v} °C")),
            ]));
        }
        if discos.is_empty() {
            linhas.push(("hard-drive", "Disco".into(), vec!["não medido".into()]));
        }
        let mut uso_disco = vec![format!("erros de leitura: {}", erros(num(s, "erros_disco")))];
        if !local { uso_disco.insert(0, pct(num(s, "disco_ocupado_pct"), "ocupado")); }
        linhas.push(("activity", "Uso do disco".into(), uso_disco));
        for v in d.saude.iter().flat_map(|s| &s.volumes) {
            linhas.push(("folder", format!("Espaço em {}:", v.letra), vec![format!("{} GB livres de {} GB", v.livre_gb, v.total_gb)]));
        }
        let padrao = match s.get("memoria_padrao") { Some(Valor::Texto(p)) => format!(" {p}"), _ => String::new() };
        let mut memoria = vec![
            num(s, "memoria_gb").map_or("tamanho não medido".into(), |g| format!("{g} GB{padrao}")),
            num(s, "encaixes_livres").map_or("encaixes não medidos".into(), |e| n(e, "encaixe livre", "encaixes livres")),
        ];
        if !local { memoria.push(pct(num(s, "memoria_cheia_pct"), "uso")); }
        memoria.push(format!("esgotou: {}", vezes(num(s, "memoria_esgotada"))));
        linhas.push(("memory-stick", "Memória".into(), memoria));
        if !local { linhas.push(("cpu", "Processador".into(), vec![pct(num(s, "processador_alto_pct"), "uso")])); }
        let tem_bateria = matches!(s.get("tem_bateria"), Some(Valor::SimNao(true)));
        linhas.push(("battery", "Bateria".into(), vec![match num(s, "bateria_pct") {
            Some(b) => format!("guarda {b}% da carga de fábrica"),
            None if tem_bateria => "capacidade não medida".into(),
            None => "não informada: PC de mesa ou não medida".into(),
        }]));
        linhas.push(("monitor", "Vídeo".into(), vec![format!("falhou e voltou: {}", vezes(num(s, "video_reiniciou")))]));
        linhas.push(("wrench", "Peças internas".into(), vec![format!("erros graves: {}", erros(num(s, "erros_hardware"))), format!("telas azuis: {}", vezes(num(s, "telas_azuis")))]));
        let quedas = num(s, "quedas_sem_botao").zip(num(s, "quedas_com_botao")).map(|(a, b)| a + b);
        linhas.push(("zap", "Energia".into(), vec![format!("apagou sem desligar: {}", vezes(quedas))]));
        v_flex().gap(px(8.)).child(parte("Componentes"))
            .child(cartao(&c).children(linhas.into_iter().enumerate().map(|(i, (desenho, nome, mut partes))| {
                let principal = partes.remove(0);
                h_flex().items_start().gap(px(10.)).px(px(12.)).py(px(8.)).when(i > 0, |d| d.border_t_1().border_color(c.linha))
                    .child(icone(desenho).small().mt(px(2.)).text_color(c.suave))
                    .child(div().w(px(118.)).flex_shrink_0().text_size(px(13.)).text_color(c.suave).child(nome))
                    .child(v_flex().flex_1().min_w(px(0.)).text_size(px(13.)).child(principal).when(!partes.is_empty(), |d| d.child(calmo(&c, partes.join(" · ")))))
            })))
    }

    /// Uso por hora em 7 dias, com um risco em cada falha.
    pub fn semana(&self, d: &Diagnostico, agora: i64) -> Div {
        let (c, fuso) = (self.cores, fuso());
        let inicio = comeco(agora, fuso);
        let faixa = d.faixa.clone();
        let falhas: Vec<f32> = d.linha_do_tempo.iter().filter(|f| f.t >= inicio).map(|f| (f.t - inicio) as f32 / 3600.).collect();
        let cheias = faixa.iter().filter(|h| h[0].is_some_and(|v| v > 90)).count();
        let descricao = format!("Uso por hora em 7 dias: memória acima de 90% em {}, {}.", n(cheias as i64, "hora", "horas"), n(falhas.len() as i64, "falha", "falhas"));
        let tons = [c.calmo, c.calor, c.ruim];
        let chave = |cor: Hsla, t: &'static str| h_flex().gap_1().items_center().child(div().size(px(9.)).rounded(px(2.)).bg(cor)).child(t);
        let desenho = canvas(|_, _, _| (), move |b, _, window, _| {
            let hora = b.size.width / 168.;
            let mut ret = |x: f32, y: f32, w: Pixels, h: f32, cor: Hsla| window.paint_quad(fill(Bounds::new(point(b.origin.x + hora * x, b.origin.y + px(y)), size(w, px(h))), cor));
            for (x, h) in faixa.iter().enumerate() {
                for (i, v) in h.iter().enumerate().filter_map(|(i, v)| Some((i, (*v)?))) {
                    ret(x as f32, 12. + 22. * i as f32, hora + px(0.5), 18., tons[if v > 90 { 2 } else if v >= 70 { 1 } else { 0 }]);
                }
            }
            for f in &falhas { ret(*f, 0., px(2.), 9., c.tinta); }
        }).w_full().h(px(76.));
        v_flex().gap(px(8.)).child(parte("Últimos 7 dias"))
            .child(h_flex().flex_wrap().gap(px(10.)).text_size(px(12.)).text_color(c.suave)
                .child(chave(tons[0], "folgado")).child(chave(tons[1], "70 a 90%")).child(chave(tons[2], "acima de 90%")).child(chave(c.tinta, "falha")).child("em branco: sem medição"))
            .child(h_flex().id("semana").role(Role::Image).aria_label(descricao).items_start().gap(px(8.)).text_size(px(12.)).text_color(c.suave)
                .child(v_flex().flex_shrink_0().pt(px(11.)).children(["Memória", "Disco", "Processador"].map(|x| div().h(px(22.)).child(x))))
                .child(v_flex().flex_1().min_w(px(0.)).child(desenho)
                    .child(h_flex().children((0..7).map(|i| div().flex_1().min_w(px(0.)).text_size(px(11.)).child(dia_curto(inicio + i * 86400, fuso)))))))
    }

    pub fn falhas(&self, lista: &[Ocorrencia], cx: &mut Context<Self>) -> Div {
        let (c, fuso) = (self.cores, fuso());
        let quantas = if self.todas_as_falhas { lista.len() } else { 5 };
        v_flex().gap(px(8.)).child(parte("Falhas em 30 dias"))
            .when(lista.is_empty(), |d| d.child(calmo(&c, "Nenhuma falha registrada pelo Windows.")))
            .children(lista.iter().take(quantas).enumerate().map(|(i, f)| {
                let e = &f.explicacao;
                h_flex().items_start().gap(px(10.)).pb(px(6.)).border_b_1().border_color(c.linha)
                    .child(v_flex().w(px(84.)).flex_shrink_0().text_size(px(12.)).text_color(c.suave).child(data(f.t, fuso)).when(f.aproximado, |d| d.child("aproximado")))
                    .child(v_flex().flex_1().min_w(px(0.)).child(div().font_weight(FontWeight::SEMIBOLD).child(e.titulo.clone())).child(div().text_size(px(13.)).child(e.simples.clone()))
                        .child(self.detalhes(format!("falha-{}-{i}", f.t), &e.titulo, || div().text_size(px(13.)).child(format!("{}{}", confianca(e.confianca), e.porque)), cx)))
            }))
            .when(lista.len() > quantas, |d| d.child(h_flex().child(Button::new("mais").label(format!("Mostrar as {} falhas", lista.len())).on_click(cx.listener(|t, _, _, cx| { t.todas_as_falhas = true; cx.notify(); })))))
    }

    /// A linha com forma, cor e nome do estado.
    pub fn estado_do_pc(&self, d: &Diagnostico, local: bool) -> Div {
        // Falta de histórico de uso não é "juntando dados" em Este PC: lá ele nunca é juntado.
        let s = situacao(&d.problemas, if local { MINIMO } else { d.minutos_medidos });
        let nome = match s { Situacao::Problema => "Problema", Situacao::Atencao => "Atenção", Situacao::Juntando => "Ainda juntando dados", Situacao::Bom => "Tudo certo" };
        h_flex().gap_1().items_center().child(sinal(&self.cores, s)).child(div().font_weight(FontWeight::SEMIBOLD).text_color(self.cores.de(s)).child(nome))
    }
}
