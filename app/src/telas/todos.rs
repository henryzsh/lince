//! "Todos os PCs": só no PC do técnico. Cada cartão abre uma lista, e cada PC abre a tela dele. Só mostra o que o agente já envia.
use super::{clique, este_pc::{corta, grande}, pecas::*, um_pc::Aspecto, Tela};
use crate::dados::{Estado, Linha, Situacao, CAMPOS, MINIMO};
use gpui_kit::{component::{h_flex, v_flex}, prelude::FluentBuilder as _, *};
use lince_central::regras::Quando;

const GRUPOS: [(Situacao, &str); 4] = [(Situacao::Problema, "Com problema"), (Situacao::Atencao, "Pedem atenção"), (Situacao::Juntando, "Ainda juntando dados"), (Situacao::Bom, "Sem problemas")];

/// O que cada cartão do alto abre.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Vista { Problema, Uso(usize), Falhas }

/// Um PC parado há mais de um dia pede uma olhada.
fn contato(c: &Cores, e: &Estado, p: &Linha) -> Div {
    let s = e.agora - p.pc.visto;
    div().whitespace_nowrap().text_color(if s > 86400 { c.ruim } else { c.suave }).child(ha(s))
}

impl Tela {
    /// Os PCs da busca, na ordem em que aparecem.
    fn achados<'a>(&self, e: &'a Estado, cx: &App) -> Vec<&'a Linha> {
        let procura = sem_acento(self.busca.read(cx).value().trim());
        e.pcs.iter().filter(|p| {
            let mut tudo = p.problemas.iter().fold(p.pc.nome.clone(), |a, x| a + " " + &x.titulo);
            if self.vista == Some(Vista::Falhas) { for f in &p.falhas { tudo = tudo + " " + &f.explicacao.titulo; } }
            sem_acento(&tudo).contains(&procura)
        }).collect()
    }

    pub fn todos(&self, largura: Pixels, cx: &mut Context<Self>) -> AnyElement {
        let c = self.cores;
        let Some(e) = &self.estado else { return vazio(&c, "Carregando os PCs…", false).flex_1().into_any_element() };
        if self.escolhido.is_some() {
            return match &self.detalhe {
                None => vazio(&c, "Carregando…", false).flex_1(),
                Some(Some(d)) => self.um_pc(d, largura, cx),
                Some(None) => v_flex().flex_1().p(px(24.)).gap(px(10.)).items_start().child(titulo("Este PC não está mais na lista", 22.)).child("Ele foi removido.").child(botao(&c, "volta-lista", "Ver todos os PCs", true).on_click(cx.listener(|t, _, _, cx| t.escolher(None, cx)))),
            }.into_any_element();
        }
        // A lista vazia já é o caminho para o primeiro PC.
        if e.pcs.is_empty() {
            return self.adicionar(cx);
        }
        let l = self.achados(e, cx);
        let g = grande(largura);
        let (esquerda, direita) = match self.vista {
            Some(Vista::Falhas) => self.falhas_de_todos(&l, cx),
            Some(Vista::Uso(i)) => (self.por_uso(e, l, i, g, cx), self.plano(e, cx)),
            v => (self.por_grupo(e, &l, v.is_some(), g, cx), self.plano(e, cx)),
        };
        self.duas_partes(self.cartoes(e, g, cx), esquerda, direita, "frota", largura).into_any_element()
    }

    /// O conjunto dos PCs: a média de agora e a curva de 7 dias.
    fn cartoes(&self, e: &Estado, g: bool, cx: &mut Context<Self>) -> Vec<Stateful<Div>> {
        let c = self.cores;
        let nivel = |s| e.pcs.iter().filter(|p| p.situacao == s).count();
        // O segundo clique no mesmo cartão volta para a lista toda.
        let vai = |v: Vista, cx: &mut Context<Self>| clique(cx, move |t, cx| { (t.vista, t.falha) = (if t.vista == Some(v) { None } else { Some(v) }, None); cx.notify(); });
        let sem = |nome, cor, valor: usize, unidade: String, nota: String, v| medidor(&c, Medidor { nome, cor, canto: String::new(), valor: valor.to_string(), unidade, nota, limite: false, curva: None, de: 0., escolhido: self.vista == Some(v) }, g);
        let mut l = vec![sem("Com problema", c.ruim, nivel(Situacao::Problema), format!("de {}", n(e.pcs.len() as i64, "PC", "PCs")), match nivel(Situacao::Atencao) { 0 => "nenhum em atenção".into(), x => format!("{x} em atenção") }, Vista::Problema).on_click(vai(Vista::Problema, cx))];
        l.extend(self.usos().into_iter().enumerate().map(|(i, (nome, cor))| {
            let agora: Vec<u8> = e.pcs.iter().filter_map(|p| CAMPOS[i](p.ultimo.as_ref()?)).collect();
            let cheios = agora.iter().filter(|v| **v > 90).count();
            // Só as horas medidas, em sequência: noites e fins de semana desligados não picotam a curva.
            let horas: Vec<f64> = (0..168).filter_map(|h| media(e.pcs.iter().filter_map(|p| p.faixa.get(h)?[i]))).map(f64::from).collect();
            medidor(&c, Medidor { nome, cor, canto: "7 dias".into(), valor: media(agora.iter().copied()).map_or("–".into(), |v| v.to_string()), unidade: if agora.is_empty() { String::new() } else { "%".into() },
                nota: match (agora.len(), cheios) { (0, _) => "sem medida agora".into(), (_, 0) => "média agora".into(), _ => format!("agora, {cheios} no limite") }, limite: false,
                curva: (horas.len() > 1).then(|| { let q = horas.len(); curva(nome, horas, 100., q, cor) }), de: 0.44, escolhido: self.vista == Some(Vista::Uso(i)) }, g).on_click(vai(Vista::Uso(i), cx))
        }));
        l.push(sem("Falhas", c.suave, e.pcs.iter().map(|p| p.falhas.len()).sum(), String::new(), "em 7 dias".into(), Vista::Falhas).on_click(vai(Vista::Falhas, cx)));
        l
    }

    /// A linha de um PC. O clique abre a tela dele.
    fn linha_do_pc(&self, p: &Linha, aspecto: Option<Aspecto>, g: bool, cx: &mut Context<Self>) -> Stateful<Div> {
        let (c, id) = (self.cores, p.pc.id);
        h_flex().id(("pc", id as usize)).role(Role::Button).aria_label(format!("Abrir {}", p.pc.nome)).tab_index(0).h(px(if g { 36. } else { 31. })).flex_shrink_0().pl(px(16.)).items_center().cursor_pointer().hover(|s| s.bg(c.calmo.opacity(0.35))).focus_visible(|s| s.bg(c.calmo.opacity(0.6)))
            .on_click(cx.listener(move |t, _, _, cx| t.abrir_pc(id, aspecto, cx))).child(sinal(&c, p.situacao)).child(corta(p.pc.nome.clone()).w(px(if g { 126. } else { 122. })).flex_shrink_0().pr(px(8.)))
    }

    fn quente(&self, d: Div, v: Option<u8>) -> Div {
        calor(&self.cores, d, match v { Some(91..) => 1., Some(70..) => 0.4, _ => 0. }).child(v.map_or("–".into(), |v| format!("{v}%")))
    }

    fn por_grupo(&self, e: &Estado, l: &[&Linha], so_problemas: bool, g: bool, cx: &mut Context<Self>) -> Div {
        let c = self.cores;
        // Quem procura pelo nome quer achar o PC, mesmo que ele não tenha problema.
        let so_problemas = so_problemas && self.busca.read(cx).value().trim().is_empty();
        let num = |w: f32| h_flex().w(px(w)).h_full().flex_shrink_0().pr(px(12.)).justify_end().items_center().whitespace_nowrap();
        let usos = if g { 0..3 } else { 0..1 };
        let mut v = v_flex().pb(px(8.)).when(so_problemas, |d| d.child(self.topo_da_lista("PCs que precisam de você", "", true, cx)))
            .child(h_flex().h(px(38.)).flex_shrink_0().pl(px(34.)).items_center().border_b_1().border_color(c.linha).text_size(px(12.)).text_color(c.suave).child(div().w(px(if g { 126. } else { 122. })).flex_shrink_0().child("PC")).child(corta("O que está acontecendo").flex_1())
                .children(usos.clone().map(|i| num(72.).child(self.usos()[i].0))).child(num(62.).child("Falhas")).child(num(if g { 92. } else { 78. }).child("Contato")));
        let mut achou = false;
        for (s, nome) in GRUPOS.into_iter().take(if so_problemas { 2 } else { 4 }) {
            let grupo: Vec<_> = l.iter().filter(|p| p.situacao == s).collect();
            if grupo.is_empty() { continue; }
            achou = true;
            v = v.child(h_flex().h(px(if g { 34. } else { 28. })).flex_shrink_0().pl(px(16.)).gap(px(10.)).items_center().bg(c.calmo.opacity(0.28)).child(nome).child(pilula(&c, n(grupo.len() as i64, "PC", "PCs"))))
                .children(grupo.into_iter().map(|p| {
                    let oque = if !p.problemas.is_empty() { p.problemas.iter().map(|x| x.titulo.as_str()).collect::<Vec<_>>().join(", ") } else if s == Situacao::Juntando { format!("{} de {MINIMO} minutos medidos", p.minutos) } else { "Tudo certo".into() };
                    self.linha_do_pc(p, None, g, cx).child(corta(oque).flex_1().pr(px(8.)).when(p.problemas.is_empty(), |d| d.text_color(c.suave)))
                        .children(usos.clone().map(|i| self.quente(num(72.), p.ultimo.as_ref().and_then(CAMPOS[i])))).child(num(62.).when(p.falhas.is_empty(), |d| d.text_color(c.suave)).child(p.falhas.len().to_string())).child(num(if g { 92. } else { 78. }).child(contato(&c, e, p)))
                }));
        }
        v.when(!achou, |d| d.child(if so_problemas { vazio(&c, "Nenhum PC precisa de você agora.", true) } else { vazio(&c, "Nenhum PC com esse nome ou problema.", false) }))
    }

    /// Do mais cheio para o mais livre. Sem medida agora vai para o fim.
    fn por_uso(&self, e: &Estado, mut l: Vec<&Linha>, i: usize, g: bool, cx: &mut Context<Self>) -> Div {
        let c = self.cores;
        l.sort_by_key(|p| std::cmp::Reverse(p.ultimo.as_ref().and_then(CAMPOS[i]).map_or(-1, i32::from)));
        let num = |w: f32| h_flex().w(px(w)).h_full().flex_shrink_0().pr(px(12.)).justify_end().items_center().whitespace_nowrap();
        let nada = l.is_empty();
        v_flex().pb(px(8.)).child(self.topo_da_lista(&format!("{} em cada PC", self.usos()[i].0), "Do mais cheio para o mais livre", true, cx))
            .child(h_flex().h(px(30.)).flex_shrink_0().pl(px(34.)).items_center().border_b_1().border_color(c.linha).text_size(px(12.)).text_color(c.suave).child(div().w(px(if g { 126. } else { 122. })).flex_shrink_0().child("PC")).child(corta(if i == 1 { "Disco" } else { "Quem mais usa" }).flex_1())
                .child(num(72.).child("Agora")).child(num(100.).child("Média 7 dias")).child(num(112.).child("Acima de 90%")).when(g, |d| d.child(num(if g { 92. } else { 78. }).child("Contato"))))
            .children(l.into_iter().map(|p| {
                let quem = if i == 1 {
                    [p.ssd.map(|s| if s { "SSD" } else { "HD" }.to_string()), p.espaco.map(|x| format!("{} GB livres", x.0))].into_iter().flatten().collect::<Vec<_>>().join(", ")
                } else {
                    p.programas.iter().max_by_key(|x| if i == 0 { x.mem_mb } else { x.cpu.unwrap_or(0).into() }).map_or(String::new(), |x| if i == 0 { format!("{}, {}", x.nome, tamanho(x.mem_mb)) } else { x.cpu.map_or(x.nome.clone(), |v| format!("{}, {v}%", x.nome)) })
                };
                let traco = || "–".to_string();
                self.linha_do_pc(p, Some(Aspecto::Uso(i)), g, cx).child(corta(if quem.is_empty() { "Não medido".into() } else { quem }).flex_1().pr(px(8.))).child(self.quente(num(72.), p.ultimo.as_ref().and_then(CAMPOS[i])))
                    .child(num(100.).child(p.contas[i].map_or_else(traco, |x| format!("{}%", x.0)))).child(num(112.).when(p.contas[i].is_none_or(|x| x.1 == 0), |d| d.text_color(c.suave)).child(p.contas[i].map_or_else(traco, |x| format!("{}% do tempo", x.1))))
                    .when(g, |d| d.child(num(if g { 92. } else { 78. }).child(contato(&c, e, p))))
            })).when(nada, |d| d.child(vazio(&c, "Nenhum PC com esse nome ou problema.", false)))
    }

    /// As falhas de todos, da mais nova à mais velha, e ao lado o que mais se repete.
    fn falhas_de_todos(&self, l: &[&Linha], cx: &mut Context<Self>) -> (Div, Div) {
        let c = self.cores;
        let mut todas: Vec<_> = l.iter().flat_map(|p| p.falhas.iter().map(|f| (Some((p.pc.id, p.pc.nome.as_str())), f))).collect();
        todas.sort_by_key(|x| std::cmp::Reverse(x.1.t));
        let mut quem: Vec<(&str, i64, &str, usize)> = vec![];
        for (pc, f) in &todas {
            let Some((id, nome)) = pc else { continue };
            let t = f.explicacao.titulo.as_str();
            let oque = t.strip_suffix(" parou de responder").or_else(|| t.strip_suffix(" fechou com erro")).unwrap_or(t);
            match quem.iter_mut().find(|x| x.0 == oque && x.1 == *id) { Some(x) => x.3 += 1, None => quem.push((oque, *id, nome, 1)) }
        }
        quem.sort_by_key(|x| std::cmp::Reverse(x.3));
        let lado = self.topo_do_plano("O que mais se repete", "Muitas falhas do mesmo programa no mesmo PC costumam ter uma causa só.")
            .children(quem.into_iter().take(20).enumerate().map(|(i, (oque, id, nome, q))| h_flex().px(px(18.)).py(px(9.)).gap(px(10.)).items_center().border_t_1().border_color(c.linha).child(div().flex_1().min_w(px(0.)).child(format!("{oque}: {}", n(q as i64, "vez", "vezes"))))
                .child(botao(&c, ("repete", i), nome.to_string(), false).h(px(28.)).px(px(10.)).text_size(px(13.)).on_click(cx.listener(move |t, _, _, cx| t.abrir_pc(id, Some(Aspecto::Falhas), cx))))));
        let nota = n(todas.len() as i64, "falha", "falhas");
        (v_flex().child(self.topo_da_lista("Falhas em 7 dias", &nota, true, cx)).child(self.lista_de_falhas(todas, "Nenhuma falha para mostrar.", cx)), lado)
    }

    fn topo_do_plano(&self, nome: &'static str, nota: &'static str) -> Div {
        v_flex().pb(px(10.)).child(v_flex().px(px(18.)).pt(px(16.)).pb(px(12.)).gap(px(3.)).child(titulo(nome, 19.)).child(calmo(&self.cores, nota)))
    }

    /// O que fazer em todos os PCs, do mais urgente ao que custa dinheiro.
    fn plano(&self, e: &Estado, cx: &mut Context<Self>) -> Div {
        let c = self.cores;
        if e.pcs.iter().all(|p| p.problemas.is_empty()) { return self.topo_do_plano("Nada para resolver", "Clique em um PC para ver tudo sobre ele."); }
        let mut v = self.topo_do_plano("Plano de ação", "Clique em um PC para ver tudo sobre ele.");
        let mut texto = String::from("Plano de ação dos PCs");
        for (quando, nome) in [(Quando::Hoje, "Fazer hoje"), (Quando::SemGastar, "Resolver sem gastar"), (Quando::Comprar, "Vale comprar")] {
            let mut acoes: Vec<(&str, Vec<(i64, &str)>)> = vec![];
            for p in &e.pcs {
                for a in p.problemas.iter().filter_map(|x| if x.quando == quando { x.acao.as_deref() } else if quando == Quando::Comprar { x.compra.as_deref() } else { None }) {
                    let i = acoes.iter().position(|x| x.0 == a).unwrap_or_else(|| { acoes.push((a, vec![])); acoes.len() - 1 });
                    if !acoes[i].1.iter().any(|x| x.0 == p.pc.id) { acoes[i].1.push((p.pc.id, &p.pc.nome)); }
                }
            }
            if acoes.is_empty() { continue; }
            acoes.sort_by_key(|a| std::cmp::Reverse(a.1.len()));
            texto += &format!("\n\n{nome}");
            for (a, quem) in &acoes { texto += &format!("\n- {a}: {}", quem.iter().map(|x| x.1).collect::<Vec<_>>().join(", ")); }
            v = v.child(v_flex().px(px(18.)).py(px(12.)).gap(px(12.)).border_t_1().border_color(c.linha).child(titulo(nome, 15.).text_color(c.suave)).children(acoes.into_iter().enumerate().map(|(i, (a, quem))| v_flex().gap(px(6.)).child(a.to_string())
                .child(h_flex().flex_wrap().gap(px(6.)).children(quem.into_iter().map(|(id, nome)| botao(&c, SharedString::from(format!("plano-{i}-{id}-{}", quando as u8)), nome.to_string(), false).h(px(28.)).px(px(10.)).text_size(px(13.))
                    .on_click(cx.listener(move |t, _, _, cx| t.abrir_pc(id, None, cx)))))))));
        }
        v.child(h_flex().px(px(18.)).py(px(12.)).border_t_1().border_color(c.linha).child(botao(&c, "copiar-plano", "Copiar plano para o técnico", false).on_click(cx.listener(move |t, _, _, cx| {
            cx.write_to_clipboard(ClipboardItem::new_string(texto.clone()));
            t.dizer("Plano copiado. Agora cole no WhatsApp ou no e-mail do técnico.", cx);
        }))))
    }
}
