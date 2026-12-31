//! Desempenho: um recurso por vez, com o último minuto e os números dele. O que o Windows não diz aparece como "Não medido".
use super::{diagnostico::num, este_pc::{corta, duracao, grande, PONTOS}, pecas::*, Tela};
use gpui_kit::{component::{h_flex, scroll::ScrollableElement as _, v_flex}, prelude::FluentBuilder as _, *};
use lince_agente::sistema::agora;
use lince_central::{regras::Valor, Situacao as Saude};

impl Tela {
    pub fn desempenho(&self, largura: Pixels, cx: &mut Context<Self>) -> Div {
        let (c, e, g) = (self.cores, &self.local, grande(largura));
        let (m, d, x) = (&e.maquina, e.diagnostico.as_deref(), &e.extras);
        let falta = || if d.is_some() { "Não medido".to_string() } else { "Lendo…".into() };
        let sinal = |nome: &str| d.and_then(|d| num(&d.sinais, nome));
        let saude = d.and_then(|d| d.saude.as_ref());
        let disco = saude.and_then(|s| s.discos.iter().find(|x| x.windows == Some(true)).or(s.discos.first()));
        let letra_c = saude.and_then(|s| s.volumes.iter().find(|v| v.letra == 'C'));
        let padrao = d.and_then(|d| match d.sinais.get("memoria_padrao") { Some(Valor::Texto(p)) => Some(p.clone()), _ => None });
        let tipo = disco.and_then(|x| x.ssd).map(|s| if s { "SSD" } else { "HD" });
        let rede = m.rede.clone().unwrap_or_else(|| "Sem conexão".into());
        let sem_fio = ["wi-fi", "wifi", "wireless", "802.11", "wlan"].iter().any(|x| rede.to_lowercase().contains(x));
        let gb = m.mem_mb as f64 / 1024.;
        let subs = [
            m.processador.clone().unwrap_or_else(falta),
            if gb > 0. { format!("{} GB{}", virgula(gb), padrao.as_ref().map_or(String::new(), |p| format!(" {p}"))) } else { falta() },
            disco.map_or_else(falta, |x| [Some(x.nome.clone()), tipo.map(str::to_string)].into_iter().flatten().collect::<Vec<_>>().join(", ")),
            rede.clone(), m.video.clone().unwrap_or_else(falta),
        ];
        let nomes = ["CPU", "Memória", "Disco", if m.rede.is_none() { "Rede" } else if sem_fio { "Wi-Fi" } else { "Ethernet" }, "GPU"];
        let cores = c.recursos().map(|x| x.1);

        let lista = v_flex().w(px(if g { 250. } else { 204. })).flex_shrink_0().gap(px(8.)).children((0..5).map(|i| {
            let (valor, unidade) = e.valor(i);
            let atual = e.recurso == i;
            h_flex().id(("recurso", i)).role(Role::Button).aria_label(format!("{}: {valor} {unidade}", nomes[i])).aria_selected(atual).tab_index(0).relative().h(px(if g { 82. } else { 74. })).pl(px(14.)).gap(px(8.)).items_center().rounded(px(8.)).border_1().overflow_hidden().cursor_pointer()
                .border_color(if atual { c.linha } else { c.linha.opacity(0.) }).when(atual, |d| d.bg(c.papel).child(div().absolute().left_0().top(px(16.)).bottom(px(16.)).w(px(3.)).rounded(px(2.)).bg(c.acento))).when(!atual, |d| d.hover(|s| s.bg(c.papel.opacity(0.7))))
                .focus_visible(|s| s.border_color(c.acento)).on_click(cx.listener(move |t, _, _, cx| { (t.local.recurso, t.mira) = (i, None); cx.notify(); }))
                .child(v_flex().flex_1().min_w(px(0.)).child(corta(nomes[i])).child(corta(subs[i].clone()).text_size(px(12.)).text_color(c.suave)).child(div().text_size(px(13.)).whitespace_nowrap().child(format!("{valor}{}{unidade}", if unidade == "%" { "" } else { " " }))))
                .child(div().w(px(if g { 84. } else { 60. })).h_full().flex_shrink_0().pt(px(20.)).when(e.curvas[i].iter().flatten().count() > 1, |d| d.child(curva(("CPU Memória Disco Rede GPU").split(' ').nth(i).unwrap_or("x"), e.curvas[i].iter().map(|v| v.unwrap_or(0.)), e.teto(i), PONTOS, cores[i]))))
        }));

        let i = e.recurso;
        let conta = |f: fn(&crate::processos::Item) -> u64| if e.itens.is_empty() { "Lendo…".to_string() } else { inteiro(e.itens.iter().map(f).sum()) };
        let pct = |v: Option<f64>| v.map_or("Não medido".into(), |v| format!("{v:.0}%"));
        let taxa_ou = |v: Option<f64>| v.map_or("Não medido".into(), taxa);
        let nota = |v: Option<String>| v.unwrap_or_else(falta);
        let (grandes, fatos): (Vec<(&str, String)>, Vec<(&str, String)>) = match i {
            0 => (vec![
                ("Utilização", pct(e.agora(0))), ("Velocidade", x.ghz.map_or("Não medido".into(), |g| format!("{} GHz", virgula(g)))), ("Processos", conta(|x| x.ids.len() as u64)),
                ("Threads", conta(|x| x.uso.threads.into())), ("Identificadores", conta(|x| x.uso.identificadores.into())), ("Tempo de atividade", if m.desde > 0 { duracao(agora() - m.desde) } else { falta() }),
            ], vec![
                ("Processadores lógicos", nota((m.nucleos > 0).then(|| m.nucleos.to_string()))), ("Núcleos", nota(m.fisicos.map(|x| x.0.to_string()))), ("Soquetes", nota(m.fisicos.map(|x| x.1.to_string()))),
                ("Virtualização", nota(m.virtualizacao.map(|v| if v { "Ativada" } else { "Desativada" }.into()))),
            ]),
            1 => (vec![
                ("Em uso", e.agora(1).filter(|_| gb > 0.).map_or("Não medido".into(), |v| format!("{} GB", virgula(gb * v / 100.)))), ("Disponível", e.agora(1).filter(|_| gb > 0.).map_or("Não medido".into(), |v| format!("{} GB", virgula(gb * (1. - v / 100.))))),
            ], vec![("Total", format!("{} GB", virgula(gb))), ("Tipo", nota(padrao)), ("Encaixes livres", nota(sinal("encaixes_livres").map(|x| x.to_string())))]),
            2 => (vec![("Tempo ativo", pct(e.agora(2))), ("Leitura", taxa_ou(x.leitura)), ("Gravação", taxa_ou(x.gravacao))], vec![
                ("Livre em C:", nota(letra_c.map(|v| format!("{} GB de {} GB", v.livre_gb, v.total_gb)))), ("Tipo", nota(tipo.map(str::to_string))),
                ("Saúde", nota(disco.and_then(|x| x.situacao).map(|s| match s { Saude::Saudavel => "Saudável", Saude::Alerta => "Em alerta", Saude::Falha => "Com falha" }.into()))),
                ("Desgaste", nota(disco.and_then(|x| x.desgaste).map(|v| format!("{v}%")))), ("Temperatura", nota(disco.and_then(|x| x.temperatura).map(|v| format!("{v} °C")))),
            ]),
            3 => (vec![("Entrada e saída", e.agora(3).map_or("Não medido".into(), |v| format!("{} MB/s", virgula(v))))], vec![("Adaptador", rede), ("Endereço", m.endereco.clone().unwrap_or_else(|| "Sem conexão".into()))]),
            _ => (vec![("Utilização", pct(e.agora(4))), ("Memória em uso", x.video_mb.map_or("Não medido".into(), |v| tamanho(v as u32)))],
                vec![("Falhas em 7 dias", nota(sinal("video_reiniciou").map(|v| if v > 0 { v.to_string() } else { "Nenhuma".into() })))]),
        };
        // A lista começa vazia: o que falta fica à esquerda, para o agora estar sempre na ponta direita.
        let cheia = |l: &std::collections::VecDeque<Option<f64>>| -> Vec<Option<f64>> { std::iter::repeat_n(None, PONTOS - l.len()).chain(l.iter().copied()).collect() };
        let teto = e.teto(i);
        let escreve = move |k: usize, v: f64| (format!("há {} s", PONTOS - 1 - k), if i == 3 { format!("{} MB/s", virgula(v)) } else if i == 1 && gb > 0. { format!("{} GB ({v:.0}%)", virgula(gb * v / 100.)) } else { format!("{v:.0}%") });
        let grande_ = cartao(&c).flex_1().min_w(px(0.)).h_full().child(v_flex().id("recurso-aberto").size_full().child(v_flex().size_full().overflow_y_scrollbar().px(px(if g { 22. } else { 16. })).py(px(if g { 16. } else { 12. }))
            .child(h_flex().gap(px(16.)).items_baseline().justify_between().child(titulo(nomes[i], 24.).flex_shrink_0()).child(corta(subs[i].clone()).text_color(c.suave)))
            .child(h_flex().mt(px(10.)).justify_between().text_size(px(12.)).text_color(c.suave).child(if i == 3 { "Entrada e saída" } else { "% de utilização" }).child(if i == 3 { format!("{teto:.0} MB/s") } else { "100%".into() }))
            .child(self.com_mira(cheia(&e.curvas[i]), (i == 0 && e.kernel.iter().any(Option::is_some)).then(|| cheia(&e.kernel)), teto, cores[i], escreve, cx).h(px(if g { 290. } else { 170. })).mt(px(4.)))
            .child(h_flex().mt(px(4.)).justify_between().text_size(px(12.)).text_color(c.suave).child("60 segundos").child("agora"))
            .when(i == 0, |d| d.child(h_flex().mt(px(6.)).gap(px(18.)).text_size(px(12.)).text_color(c.suave)
                .child(h_flex().gap(px(6.)).items_center().child(div().w(px(14.)).h(px(2.)).bg(c.cpu)).child("Total"))
                .child(h_flex().gap(px(6.)).items_center().child(h_flex().gap(px(2.)).children((0..3).map(|_| div().w(px(4.)).h(px(2.)).bg(c.cpu)))).child(if e.extras.kernel.is_some() { "Usado pelo próprio Windows" } else { "Usado pelo próprio Windows: não medido" }))))
            .child(h_flex().mt(px(18.)).gap(px(28.)).items_start().child(h_flex().flex_1().min_w(px(0.)).flex_wrap().gap_x(px(28.)).gap_y(px(14.)).children(grandes.into_iter().map(|(a, b)| dado(&c, a, b, "").min_w(px(112.)))))
                .child(v_flex().w(px(if g { 300. } else { 230. })).flex_shrink_0().gap(px(6.)).children(fatos.into_iter().map(|(a, b)| fato(&c, a, b)))))));
        h_flex().flex_1().min_h(px(0.)).items_stretch().gap(px(12.)).child(lista).child(grande_)
    }

    /// Um gráfico que diz o valor no ponto em que está o ponteiro. `escreve` recebe a posição e o valor.
    pub fn com_mira(&self, v: Vec<Option<f64>>, segunda: Option<Vec<Option<f64>>>, teto: f64, cor: Hsla, escreve: impl Fn(usize, f64) -> (String, String), cx: &mut Context<Self>) -> Stateful<Div> {
        let c = self.cores;
        let (pontos, area) = (v.len().max(2), self.area.clone());
        let mira = self.mira.filter(|k| *k < v.len()).map(|k| {
            let x = k as f32 / (pontos - 1) as f32;
            let (quando, quanto) = match v[k] { Some(y) => escreve(k, y), None => (escreve(k, 0.).0, "sem medida".into()) };
            let dica = h_flex().absolute().top(px(6.)).gap(px(8.)).px(px(10.)).py(px(4.)).rounded(px(6.)).bg(c.tinta).text_color(c.papel).text_size(px(12.)).whitespace_nowrap().child(quando).child(quanto);
            // No lado direito a etiqueta abre para a esquerda, para não sair do gráfico.
            div().absolute().top_0().bottom_0().left(relative(x)).w(px(1.)).bg(c.suave).child(if x > 0.5 { dica.right(px(8.)) } else { dica.left(px(8.)) })
        });
        div().id("grafico").relative().w_full().child(grafico(&c, v, segunda, teto, cor, area.clone())).children(mira)
            .on_mouse_move(cx.listener(move |t, e: &MouseMoveEvent, _, cx| {
                let b = area.get();
                if b.size.width <= px(0.) { return; }
                let x = ((e.position.x - b.origin.x) / b.size.width).clamp(0., 1.);
                let k = (x * (pontos - 1) as f32).round() as usize;
                if t.mira != Some(k) { t.mira = Some(k); cx.notify(); }
            }))
            .on_hover(cx.listener(|t, dentro: &bool, _, cx| if !dentro && t.mira.is_some() { t.mira = None; cx.notify(); }))
    }
}
