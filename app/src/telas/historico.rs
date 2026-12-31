//! Histórico deste PC: o uso em 24 horas ou 7 dias e, embaixo, quem usa mais agora ou as falhas de 30 dias.
use super::{diagnostico::confianca, este_pc::{corta, grande}, pecas::*, Tela};
use crate::{dados::{contas, fuso}, historico::trechos};
use gpui_kit::{component::{h_flex, scroll::ScrollableElement as _, v_flex, Sizable}, prelude::FluentBuilder as _, *};
use lince_agente::sistema::agora;
use lince_central::sinais::Ocorrencia;

const DIA: i64 = 86400;

/// Segundos mostrados e em quantos pontos: de 5 em 5 minutos num dia, de meia em meia hora em 7.
pub fn prazo(semana: bool) -> (i64, usize) {
    if semana { (7 * DIA, 336) } else { (DIA, 288) }
}

/// O gráfico em uma frase: foi muito ou não? `conta` é a média e a parte do tempo acima de 90%.
fn conclusao(conta: Option<(u8, u8)>) -> String {
    match conta {
        None => "Ainda juntando dados para dizer se foi muito.".into(),
        Some((m, 0)) => format!("Média de {m}%. Uso tranquilo: quase nunca passou de 90%."),
        Some((m, p @ 1..=20)) => format!("Média de {m}%. Apertou em alguns momentos: passou de 90% em {p}% do tempo."),
        Some((m, p)) => format!("Média de {m}%. Trabalhou no limite por muito tempo: passou de 90% em {p}% do tempo."),
    }
}

impl Tela {
    /// 24 horas ou 7 dias. O mesmo prazo vale para este PC e para os outros.
    pub fn troca_prazo(&self, cx: &mut Context<Self>) -> Div {
        let c = self.cores;
        opcoes(&c).children([("24 horas", false), ("7 dias", true)].map(|(t, s)| opcao(&c, t, t, self.semana == s).on_click(cx.listener(move |t, _, _, cx| { (t.semana, t.mira) = (s, None); cx.notify(); }))))
    }

    /// O gráfico do prazo escolhido, com a escala à esquerda e as horas embaixo.
    pub fn grafico_do_prazo(&self, pontos: Vec<Option<f64>>, teto: f64, cor: Hsla, escreve: impl Fn(f64) -> String, altura: f32, cx: &mut Context<Self>) -> Div {
        let (c, fuso, t) = (self.cores, fuso(), agora());
        let (segundos, quantos) = prazo(self.semana);
        let quando = move |k: usize| t - segundos + segundos * (k as i64 + 1) / quantos as i64;
        let eixo: Vec<String> = if self.semana { (0..7).map(|k| dia_mes(t - (7 - k) * DIA, fuso)).collect() } else { (0..6).map(|k| format!("{}h", (t - (6 - k) * 4 * 3600 + fuso).rem_euclid(DIA) / 3600)).collect() };
        let escala: Vec<String> = [1., 0.75, 0.5, 0.25, 0.].map(|f| escreve(teto * f)).into();
        v_flex().w_full().child(h_flex().w_full().gap(px(10.)).items_stretch()
            .child(v_flex().w(px(54.)).flex_shrink_0().my(px(-8.)).justify_between().items_end().text_size(px(12.)).text_color(c.suave).children(escala))
            .child(self.com_mira(pontos, None, teto, cor, |k, v| (data(quando(k), fuso), escreve(v)), cx).flex_1().min_w(px(0.)).h(px(altura))))
            .child(h_flex().mt(px(12.)).pl(px(64.)).justify_between().text_size(px(12.)).text_color(c.suave).children(eixo).child("agora"))
    }

    pub fn historico(&self, corpo: Div, largura: Pixels, cx: &mut Context<Self>) -> Div {
        let (c, e, g) = (self.cores, &self.local, grande(largura));
        let i = e.hist;
        let (segundos, quantos) = prazo(self.semana);
        let pontos = self.nucleo.historico.ver(|l| trechos(l.iter().map(|p| (p.t, p.v[i])), agora(), segundos, quantos));
        let medidos = pontos.iter().flatten().count();
        // Rede não tem um "cheio" para comparar.
        let frase = (i != 3).then(|| conclusao(self.nucleo.historico.ver(|l| contas(l.iter().filter(|p| p.t > agora() - segundos).filter_map(|p| p.v[i]).map(|v| v.round() as u8)))));
        let teto = if i == 3 { pontos.iter().flatten().fold(1., |a: f64, b| a.max(*b)).ceil() } else { 100. };
        let gb = e.maquina.mem_mb as f64 / 1024.;
        let escreve = move |v: f64| if i == 3 { format!("{} MB/s", virgula(v)) } else { format!("{v:.0}%") };
        let fichas = h_flex().flex_shrink_0().gap(px(8.)).items_center().children(c.recursos().into_iter().enumerate().map(|(k, (nome, cor))| {
            let atual = i == k;
            let valor = match (k, e.agora(k)) { (_, None) => "–".into(), (1, Some(v)) if gb > 0. => format!("{} GB", virgula(gb * v / 100.)), (3, Some(v)) => format!("{} MB/s", virgula(v)), (_, Some(v)) => format!("{v:.0}%") };
            h_flex().id(("hist", k)).role(Role::Button).aria_label(format!("{nome}: {valor}")).aria_selected(atual).tab_index(0).h(px(34.)).px(px(if g { 14. } else { 9. })).gap(px(8.)).items_center().rounded(px(7.)).border_1().cursor_pointer().whitespace_nowrap()
                .border_color(if atual { c.acento } else { c.linha }).when(atual, |d| d.bg(c.acento.opacity(0.08))).when(!atual, |d| d.bg(c.papel).hover(|s| s.bg(c.calmo))).focus_visible(|s| s.border_color(c.tinta))
                .on_click(cx.listener(move |t, _, _, cx| { (t.local.hist, t.mira) = (k, None); cx.notify(); }))
                .child(div().size(px(8.)).rounded(px(2.)).bg(cor)).child(nome).child(div().text_color(c.suave).child(valor))
        })).child(div().flex_1()).child(self.troca_prazo(cx));
        let desenho = cartao(&c).flex_shrink_0().p(px(16.)).pb(px(10.));
        let desenho = if medidos == 0 {
            desenho.child(v_flex().h(px(if g { 236. } else { 156. })).items_center().justify_center().gap(px(4.)).text_color(c.suave)
                .child(if i > 2 { "Ainda sem medidas de rede ou GPU neste período." } else { "Ainda sem medidas neste período." }).child(div().text_size(px(13.)).child("O Lince guarda uma medida por minuto enquanto está aberto, mesmo sem a janela.")))
        } else {
            desenho.children(frase.map(|f| div().pb(px(12.)).child(f))).child(self.grafico_do_prazo(pontos, teto, c.recursos()[i].1, escreve, if g { 200. } else { 120. }, cx))
                .child(div().pl(px(64.)).pt(px(6.)).text_size(px(12.)).text_color(c.suave).child("Onde não há linha, o PC ou o Lince estava desligado."))
        };
        let falhas = e.diagnostico.as_ref().map(|d| &d.linha_do_tempo);
        let baixo = |t: &mut Self, falhas: bool, cx: &mut Context<Self>| { (t.local.hist_falhas, t.falha) = (falhas, None); cx.notify(); };
        let embaixo = match (e.hist_falhas, falhas) {
            (true, None) => vazio(&c, "Lendo os registros do Windows…", false),
            (true, Some(l)) => self.lista_de_falhas(l.iter().map(|f| (None, f)).collect(), "Nenhuma falha registrada pelo Windows.", cx),
            _ => self.mais_usam(g),
        };
        corpo.child(fichas).child(desenho).child(cartao(&c).flex_1().min_h(px(0.))
            .child(h_flex().flex_shrink_0().px(px(14.)).py(px(9.)).gap(px(12.)).items_center().child(opcoes(&c)
                .child(opcao(&c, "baixo-p", "Quem mais usa agora", !e.hist_falhas).on_click(cx.listener(move |t, _, _, cx| baixo(t, false, cx))))
                .child(opcao(&c, "baixo-f", "Falhas em 30 dias", e.hist_falhas).on_click(cx.listener(move |t, _, _, cx| baixo(t, true, cx)))))
                .when_some(falhas.filter(|l| e.hist_falhas && !l.is_empty()), |d, l| d.child(calmo(&c, n(l.len() as i64, "falha", "falhas")))))
            .child(div().id("embaixo").flex_1().min_h(px(0.)).child(v_flex().size_full().overflow_y_scrollbar().child(embaixo))))
    }

    /// Os 10 programas que mais usam a CPU agora, com o último minuto de cada um.
    fn mais_usam(&self, g: bool) -> Div {
        let (c, e) = (self.cores, &self.local);
        let mut l: Vec<_> = e.itens.iter().collect();
        l.sort_by(|a, b| b.uso.cpu.total_cmp(&a.uso.cpu).then(b.uso.mem_mb.total_cmp(&a.uso.mem_mb)));
        l.truncate(10);
        if l.is_empty() { return vazio(&c, "Lendo os programas abertos…", false); }
        let maior = |f: fn(&crate::processos::Item) -> f64, piso: f64| l.iter().map(|x| f(x)).fold(piso, f64::max);
        type Coluna = (&'static str, fn(&crate::processos::Item) -> f64, f64);
        let colunas: [Coluna; 4] = [("CPU", |x| x.uso.cpu, 4.), ("Memória", |x| x.uso.mem_mb, 300.), ("Disco", |x| x.uso.leitura + x.uso.gravacao, 0.5), ("GPU", |x| x.uso.gpu.unwrap_or(0.), 4.)];
        let num = || h_flex().w(px(if g { 108. } else { 84. })).h_full().flex_shrink_0().pr(px(14.)).justify_end().items_center().whitespace_nowrap();
        let ids = ["t0", "t1", "t2", "t3", "t4", "t5", "t6", "t7", "t8", "t9"];
        v_flex().child(h_flex().h(px(30.)).pl(px(16.)).items_center().border_b_1().border_color(c.linha).text_size(px(12.)).text_color(c.suave).child(div().flex_1().child("Nome")).child(num().w(px(120.)).child("CPU no último minuto")).children(colunas.iter().map(|x| num().child(x.0))))
            .children(l.iter().zip(ids).map(|(x, id)| {
                let antes: Vec<f64> = e.por_item.get(&x.chave).map_or(vec![], |v| v.iter().map(|p| p.0).collect());
                let teto = antes.iter().fold(10., |a: f64, b| a.max(*b)) * 1.15;
                h_flex().h(px(34.)).flex_shrink_0().pl(px(16.)).items_center()
                    .child(h_flex().flex_1().min_w(px(0.)).gap(px(10.)).items_center().child(self.logo(x, 20.)).child(corta(x.nome.clone())).when(g, |d| d.child(corta(x.exe.clone()).text_size(px(12.)).text_color(c.suave))))
                    .child(num().w(px(120.)).py(px(5.)).when(antes.len() > 1, |d| d.child(div().w(px(90.)).h_full().child(curva(id, antes, teto, 60, c.cpu)))))
                    .children(colunas.iter().map(|(nome, f, piso)| {
                        let v = f(x);
                        let texto = match *nome { "Memória" => tamanho(v.round() as u32), "Disco" => taxa(v), "GPU" if x.uso.gpu.is_none() => "–".into(), _ => format!("{v:.0}%") };
                        calor(&c, num(), v / maior(*f, *piso) * 1.3 - 0.3).child(texto)
                    }))
            }))
    }

    /// Uma falha por linha; o clique explica. Com o nome do PC quando a lista junta vários.
    pub fn lista_de_falhas(&self, l: Vec<(Option<(i64, &str)>, &Ocorrencia)>, sem: &'static str, cx: &mut Context<Self>) -> Div {
        let (c, fuso) = (self.cores, fuso());
        if l.is_empty() { return vazio(&c, sem, true); }
        v_flex().pb(px(8.)).children(l.into_iter().enumerate().map(|(i, (pc, f))| {
            let id = format!("falha-{}-{}-{i}", pc.map_or(0, |p| p.0), f.t);
            let (aberta, outra, e) = (self.falha.as_ref() == Some(&id), id.clone(), &f.explicacao);
            v_flex().flex_shrink_0().child(h_flex().id(SharedString::from(id.clone())).role(Role::Button).aria_label(e.titulo.clone()).aria_expanded(aberta).tab_index(0).h(px(34.)).px(px(16.)).gap(px(10.)).items_center().cursor_pointer().hover(|s| s.bg(c.calmo.opacity(0.35))).focus_visible(|s| s.bg(c.calmo.opacity(0.6)))
                .on_click(cx.listener(move |t, _, _, cx| { t.falha = if t.falha.as_ref() == Some(&outra) { None } else { Some(outra.clone()) }; cx.notify(); }))
                .child(icone(if aberta { "chevron-down" } else { "chevron-right" }).small().text_color(c.suave))
                .child(div().w(px(84.)).flex_shrink_0().whitespace_nowrap().text_color(c.suave).child(data(f.t, fuso)))
                .when_some(pc, |d, p| d.child(corta(p.1.to_string()).w(px(130.)).flex_shrink_0()))
                .child(corta(e.titulo.clone()).flex_1()))
                .when(aberta, |d| d.child(v_flex().pl(px(42.)).pr(px(16.)).pb(px(12.)).gap(px(6.)).max_w(px(820.)).child(e.simples.clone())
                    .when(f.aproximado, |d| d.child(calmo(&c, "Horário aproximado: o Windows só registra esta falha quando o PC volta.")))
                    .child(self.detalhes(format!("tec-{id}"), &e.titulo, || div().text_size(px(13.)).child(format!("{}{}", confianca(e.confianca), e.porque)), cx))
                    .when_some(pc, |d, (id, nome)| d.child(h_flex().child(botao(&c, SharedString::from(format!("abrir-{id}-{i}")), format!("Abrir {nome}"), false).h(px(30.)).on_click(cx.listener(move |t, _, _, cx| t.abrir_pc(id, Some(super::um_pc::Aspecto::Falhas), cx))))))))
        }))
    }
}

#[cfg(test)]
mod testes {
    use super::conclusao;

    #[test]
    fn diz_se_o_uso_foi_muito() {
        for (conta, quer) in [(None, "juntando"), (Some((25, 0)), "tranquilo"), (Some((60, 20)), "alguns momentos"), (Some((92, 21)), "muito tempo")] {
            assert!(conclusao(conta).contains(quer), "{conta:?}");
        }
    }
}
