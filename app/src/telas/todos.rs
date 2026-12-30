//! "Todos os PCs": só no PC do técnico. Resumo, lista em grupos e o painel do PC escolhido.
use super::{pecas::*, Pagina, Tela};
use crate::dados::{Detalhe, Estado, Linha, Situacao, MINIMO};
use gpui_kit::{component::{button::{Button, ButtonVariants as _}, h_flex, scroll::ScrollableElement as _, v_flex, Sizable}, prelude::FluentBuilder as _, *};
use lince_central::{regras::Quando, Uso};

const GRUPOS: [(Situacao, &str); 4] = [(Situacao::Problema, "Com problema"), (Situacao::Atencao, "Pedem atenção"), (Situacao::Juntando, "Ainda juntando dados"), (Situacao::Bom, "Sem problemas")];
type Campo = fn(&Uso) -> Option<u8>;
const COLUNAS: [Campo; 3] = [|u| u.mem, |u| u.disco, |u| u.cpu];

impl Tela {
    /// Os PCs da busca, na ordem em que aparecem.
    pub fn achados<'a>(&self, e: &'a Estado, cx: &App) -> Vec<&'a Linha> {
        let procura = sem_acento(self.busca.read(cx).value().trim());
        e.pcs.iter().filter(|p| {
            let tudo = p.problemas.iter().fold(p.pc.nome.clone(), |a, x| a + " " + &x.titulo);
            sem_acento(&tudo).contains(&procura)
        }).collect()
    }

    pub fn todos(&self, largura: Pixels, cx: &mut Context<Self>) -> AnyElement {
        let c = self.cores;
        let Some(e) = &self.estado else { return calmo(&c, "Carregando os PCs…").flex_1().p(px(20.)).into_any_element() };
        if e.pcs.is_empty() {
            let espera = e.aguardando.len() as i64;
            let (t, x, b) = if espera > 0 {
                ("Falta aprovar o primeiro PC", format!("{} para entrar. Confira o código e aprove.", n(espera, "PC já pediu", "PCs já pediram")), "Ver quem está esperando")
            } else {
                ("Nenhum PC ainda", "Instale o Lince em um PC e ele aparece aqui para você aprovar.".into(), "Adicionar um PC")
            };
            return v_flex().flex_1().p(px(24.)).gap(px(10.)).items_start().child(titulo(t, 22.)).child(x)
                .child(Button::new("ir-adicionar").primary().label(b).on_click(cx.listener(|t, _, _, cx| t.ir(Pagina::Adicionar, cx)))).into_any_element();
        }
        let painel = match (self.escolhido, &self.detalhe) {
            (None, _) => self.plano(e, cx),
            (Some(_), Some(Some(d))) => self.painel(d, e.agora, cx),
            (Some(_), Some(None)) => v_flex().gap(px(8.)).child(self.topo("Este PC não está mais na lista", cx)).child("Ele foi removido."),
            (Some(_), None) => calmo(&c, "Carregando…"),
        };
        v_flex().flex_1().min_h(px(0.)).px(px(14.)).pb(px(12.)).gap(px(12.))
            .child(self.medidores(e))
            .child(h_flex().flex_1().min_h(px(0.)).gap(px(12.)).items_stretch()
                .child(self.lista(e, largura, cx))
                .child(cartao(&c).id("painel").role(Role::Complementary).aria_label(if self.escolhido.is_some() { "PC escolhido" } else { "Plano de ação" }).w(px(if largura < px(1100.) { 330. } else { 400. })).flex_shrink_0()
                    // A chave por PC faz o painel de outro PC começar do topo.
                    .child(div().id(("painel-de", self.escolhido.unwrap_or(0) as usize)).size_full().child(v_flex().size_full().overflow_y_scrollbar().p(px(14.)).child(painel)))))
            .into_any_element()
    }

    /// O conjunto dos PCs: média de agora e a curva de 7 dias.
    fn medidores(&self, e: &Estado) -> Div {
        let c = self.cores;
        let nivel = |s| e.pcs.iter().filter(|p| p.situacao == s).count();
        let (ruins, atencao, parados) = (nivel(Situacao::Problema), nivel(Situacao::Atencao), e.pcs.iter().filter(|p| p.parado).count());
        let nota = [(atencao, "em atenção"), (parados, "sem enviar")].iter().filter(|x| x.0 > 0).map(|(q, t)| format!("{q} {t}")).collect::<Vec<_>>().join(" · ");
        let mut por_dia = [0u32; 7];
        for f in e.pcs.iter().flat_map(|p| &p.falhas) { por_dia[((f - e.comeco) / 86400).clamp(0, 6) as usize] += 1; }
        let uso = |nome: &'static str, cor: Hsla, i: usize| {
            let agora: Vec<u8> = e.pcs.iter().filter_map(|p| COLUNAS[i](p.ultimo.as_ref()?)).collect();
            let cheios = agora.iter().filter(|v| **v > 90).count();
            // Só as horas medidas, em sequência: noites e fins de semana desligados não picotam a curva.
            let horas: Vec<f64> = (0..168).filter_map(|h| media(e.pcs.iter().filter_map(|p| p.faixa.get(h)?[i]))).map(f64::from).collect();
            medidor(&c, Medidor {
                nome, cor, canto: "7 dias", cor_valor: c.tinta,
                valor: media(agora.iter().copied()).map_or("–".into(), |v| v.to_string()),
                unidade: if agora.is_empty() { String::new() } else { "%".into() },
                nota: match (agora.len(), cheios) { (0, _) => "sem medição agora".into(), (_, 0) => "média · nenhum no limite".into(), _ => format!("média · {cheios} acima de 90%") },
            }, (horas.len() > 1).then(|| { let q = horas.len(); curva(nome, horas, 100., q, cor) }))
        };
        h_flex().gap(px(12.)).flex_shrink_0()
            .child(medidor(&c, Medidor { nome: "Com problema", cor: c.ruim, canto: "", valor: ruins.to_string(), cor_valor: if ruins > 0 { c.ruim } else { c.tinta },
                unidade: format!("de {}", n(e.pcs.len() as i64, "PC", "PCs")), nota: if nota.is_empty() { "nenhum em atenção".into() } else { nota } }, None))
            .child(uso("Memória", c.mem, 0)).child(uso("Disco", c.disco, 1)).child(uso("Processador", c.cpu, 2))
            .child(medidor(&c, Medidor { nome: "Falhas", cor: c.suave, canto: "7 dias", valor: por_dia.iter().sum::<u32>().to_string(), cor_valor: c.tinta, unidade: String::new(), nota: format!("{} hoje", por_dia[6]) }, Some(barras(&por_dia, c.suave))))
    }

    fn lista(&self, e: &Estado, largura: Pixels, cx: &mut Context<Self>) -> Div {
        let c = self.cores;
        let achados = self.achados(e, cx);
        let busca = self.busca.read(cx).value().trim().to_string();
        let larga = largura >= px(1180.);
        // Com pouca largura somem disco e processador: continuam no painel.
        let usos = if larga { 0..3 } else { 0..1 };
        let num = |t: String| div().w(px(84.)).flex_shrink_0().px(px(6.)).text_right().child(t);
        let cabeca = |t: &'static str| num(t.into()).text_size(px(12.));
        let linha = || h_flex().px(px(10.)).gap(px(6.)).items_center();
        let mut corpo = v_flex();
        for (s, nome) in GRUPOS {
            let grupo: Vec<_> = achados.iter().filter(|p| p.situacao == s).collect();
            if grupo.is_empty() { continue; }
            corpo = corpo.child(linha().h(px(32.)).bg(c.calmo.opacity(0.4)).text_size(px(12.)).text_color(c.suave)
                .child(h_flex().flex_1().gap_2().child(div().font_weight(FontWeight::SEMIBOLD).text_color(c.de(s)).child(nome)).child(pilula(&c, n(grupo.len() as i64, "PC", "PCs"))))
                .children(usos.clone().map(|i| num(media(grupo.iter().filter_map(|p| COLUNAS[i](p.ultimo.as_ref()?))).map_or("–".into(), |v| format!("{v}%")))))
                .child(num(grupo.iter().map(|p| p.falhas.len()).sum::<usize>().to_string())).child(num(String::new())));
            for p in grupo {
                let id = p.pc.id;
                let atual = self.escolhido == Some(id);
                let oque = if p.problemas.is_empty() {
                    if s == Situacao::Juntando { format!("{} de {MINIMO}", n(p.minutos as i64, "minuto medido", "minutos medidos")) } else { "Tudo certo".into() }
                } else { p.problemas.iter().map(|x| x.titulo.as_str()).collect::<Vec<_>>().join(" · ") };
                corpo = corpo.child(linha().id(("pc", id as usize)).role(Role::Button).aria_label(format!("{}: {oque}", p.pc.nome)).aria_selected(atual).tab_index(0)
                    .h(px(36.)).border_b_1().border_color(c.linha).text_size(px(13.))
                    .when(atual, |d| d.bg(c.calmo)).when(!atual, |d| d.hover(|s| s.bg(c.calmo.opacity(0.45)))).focus_visible(|s| s.border_1().border_color(c.tinta))
                    .on_click(cx.listener(move |t, _, _, cx| t.escolher(Some(id), cx)))
                    .child(sinal(&c, s)).child(div().w(px(130.)).flex_shrink_0().truncate().font_weight(FontWeight::SEMIBOLD).child(p.pc.nome.clone()))
                    .child(div().flex_1().min_w(px(0.)).truncate().text_color(if p.problemas.is_empty() { c.suave } else { c.tinta }).child(oque))
                    .children(usos.clone().map(|i| {
                        let v = p.ultimo.as_ref().and_then(COLUNAS[i]);
                        let quente = match v { Some(91..) => 0.5, Some(70..) => 0.2, _ => 0. };
                        num(v.map_or("–".into(), |v| format!("{v}%"))).h_full().flex().items_center().justify_end().bg(c.medio.opacity(quente))
                    }))
                    .child(num(p.falhas.len().to_string()).when(p.falhas.is_empty(), |d| d.text_color(c.suave)))
                    .child(num(ha(e.agora - p.pc.visto)).text_color(if p.parado { c.medio_texto } else { c.suave })));
            }
        }
        let vazio = achados.is_empty();
        cartao(&c).flex_1().min_w(px(0.))
            .child(h_flex().px(px(12.)).pt(px(10.)).pb(px(6.)).gap_2().items_end().child(titulo(n(achados.len() as i64, "PC", "PCs"), 16.))
                .when(!busca.is_empty(), |d| d.child(calmo(&c, format!("com “{busca}”, de {}", e.pcs.len())))))
            .child(linha().pb(px(5.)).text_size(px(12.)).text_color(c.suave).border_b_1().border_color(c.linha)
                .child(div().w(px(152.)).flex_shrink_0().child("PC")).child(div().flex_1().min_w(px(0.)).truncate().child("O que está acontecendo"))
                .children(usos.map(|i| cabeca(["Memória", "Disco", "Processador"][i]))).child(cabeca("Falhas")).child(cabeca("Contato")))
            .child(div().id("lista").role(Role::List).aria_label("Lista de PCs").flex_1().min_h(px(0.)).child(v_flex().size_full().overflow_y_scrollbar().child(corpo)
                .when(vazio, |d| d.child(v_flex().p(px(14.)).gap(px(8.)).items_start().child("Nenhum PC com esse nome ou problema.")
                    .child(Button::new("limpar").label("Limpar busca").on_click(cx.listener(|t, _, w, cx| t.limpar_busca(w, cx))))))))
    }

    /// O painel sem nenhum PC escolhido.
    fn plano(&self, e: &Estado, cx: &mut Context<Self>) -> Div {
        let c = self.cores;
        if e.pcs.iter().all(|p| p.problemas.is_empty()) {
            return v_flex().gap(px(6.)).child(titulo("Nada para resolver", 18.)).child(calmo(&c, "Escolha um PC na lista para ver a saúde dele."));
        }
        let mut v = v_flex().gap(px(8.)).child(titulo("Plano de ação", 18.)).child(calmo(&c, "Escolha um PC na lista para ver a causa e o conserto."));
        for (quando, nome) in [(Quando::Hoje, "Fazer hoje"), (Quando::SemGastar, "Resolver sem gastar"), (Quando::Comprar, "Vale comprar")] {
            let mut acoes: Vec<(&str, Vec<(i64, &str)>)> = vec![];
            for p in &e.pcs {
                for a in p.problemas.iter().filter(|x| x.quando == quando).filter_map(|x| x.acao.as_deref()) {
                    let i = acoes.iter().position(|x| x.0 == a).unwrap_or_else(|| { acoes.push((a, vec![])); acoes.len() - 1 });
                    if !acoes[i].1.iter().any(|x| x.0 == p.pc.id) { acoes[i].1.push((p.pc.id, &p.pc.nome)); }
                }
            }
            if acoes.is_empty() { continue; }
            acoes.sort_by_key(|a| std::cmp::Reverse(a.1.len()));
            v = v.child(titulo(nome, 14.).pt(px(6.)).text_color(if quando == Quando::Hoje { c.ruim } else { c.suave }))
                .children(acoes.into_iter().enumerate().map(|(i, (a, quem))| v_flex().gap(px(4.)).pb(px(8.)).border_b_1().border_color(c.linha).child(div().font_weight(FontWeight::SEMIBOLD).child(a.to_string()))
                    .child(h_flex().flex_wrap().gap(px(5.)).children(quem.into_iter().map(|(id, nome)| Button::new(SharedString::from(format!("plano-{nome}-{i}-{id}-{}", quando as u8))).small().outline().label(nome.to_string())
                        .on_click(cx.listener(move |t, _, _, cx| t.escolher(Some(id), cx))))))));
        }
        v
    }

    fn topo(&self, nome: &str, cx: &mut Context<Self>) -> Div {
        h_flex().justify_between().items_start().child(titulo(nome.to_string(), 18.).flex_1().min_w(px(0.)))
            .child(Button::new("fechar-painel").ghost().small().icon(icone("x")).accessibility_label("Fechar e ver o plano de ação").on_click(cx.listener(|t, _, _, cx| t.escolher(None, cx))))
    }

    fn painel(&self, x: &Detalhe, agora: i64, cx: &mut Context<Self>) -> Div {
        let c = self.cores;
        let (d, minutos) = (&x.d, x.d.minutos_medidos);
        let contato = ha(agora - x.pc.visto);
        let (id, nome) = (x.pc.id, x.pc.nome.clone());
        v_flex().gap(px(10.)).text_size(px(14.))
            .child(self.topo(&x.pc.nome, cx))
            .child(h_flex().flex_wrap().gap_2().child(self.estado_do_pc(d, false)).child(calmo(&c, if x.parado { format!("sem enviar {contato}") } else { format!("último contato {contato}") })))
            .when(x.parado, |v| v.child(calmo(&c, "O PC pode estar desligado ou fora da rede. O que ele medir enquanto isso chega quando voltar, até 14 dias.")))
            .when(minutos < MINIMO, |v| v.child(calmo(&c, format!("{} nos últimos 7 dias. Com 1 hora já dá para apontar falta de memória, disco ou processador no limite.", n(minutos as i64, "minuto medido", "minutos medidos")))))
            .child(self.problemas(d, if minutos < MINIMO { "Nada encontrado até agora." } else { "Nenhum problema em 7 dias." }, cx))
            .child(self.componentes(d, false)).child(self.semana(d, agora)).child(self.falhas(&d.linha_do_tempo, cx))
            .child(h_flex().pt(px(8.)).child(Button::new("remover").danger().outline().label("Remover este PC").on_click(cx.listener(move |t, _, w, cx| t.pedir_remocao(id, nome.clone(), w, cx)))))
    }
}
