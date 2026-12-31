//! Um PC visto pelo técnico: à esquerda, o que o cartão escolhido mede; à direita, os problemas, a causa e o conserto.
use super::{clique, componentes::{pecas, primeira_maiuscula}, diagnostico::confianca, este_pc::{corta, duracao, grande}, historico::prazo, pecas::*, Tela};
use crate::{dados::{contas, fuso, situacao, Detalhe, Situacao, CAMPOS, MINIMO}, historico::trechos};
use gpui_kit::{component::{h_flex, scroll::ScrollableElement as _, v_flex}, prelude::FluentBuilder as _, *};
use lince_agente::sistema::agora;
use lince_central::{regras::{Nivel, Problema}, Diagnostico};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Aspecto {
    /// Memória, disco ou CPU, na ordem de `CAMPOS`.
    Uso(usize),
    Falhas,
    Pecas,
}

/// O assunto do pior problema: é por ele que o técnico abriu o PC.
fn primeiro(problemas: &[Problema]) -> Aspecto {
    match problemas.first().map(|p| p.regra.as_str()) {
        Some("hd-lento" | "disco-ocupado" | "disco-ocupado-por-memoria") => Aspecto::Uso(1),
        Some("processador-no-limite") => Aspecto::Uso(2),
        Some("falta-memoria" | "memoria-no-limite" | "memoria-esgotou") | None => Aspecto::Uso(0),
        Some(r) if r.starts_with("programa-") || r.starts_with("tela-") || r.starts_with("queda-") || r.starts_with("congelou") || r.starts_with("video-") => Aspecto::Falhas,
        Some("sem-reiniciar" | "muita-coisa-ao-ligar") => Aspecto::Uso(0),
        _ => Aspecto::Pecas,
    }
}

pub fn estado_em_palavras(s: Situacao) -> &'static str {
    match s { Situacao::Problema => "Problema", Situacao::Atencao => "Atenção", Situacao::Juntando => "Juntando dados", Situacao::Bom => "Tudo certo" }
}

impl Tela {
    pub fn abrir_pc(&mut self, id: i64, aspecto: Option<Aspecto>, cx: &mut Context<Self>) {
        self.aspecto = aspecto;
        self.escolher(Some(id), cx);
    }

    /// Os três recursos que o agente mede.
    pub fn usos(&self) -> [(&'static str, Hsla); 3] {
        let c = self.cores;
        [("Memória", c.mem), ("Disco", c.disco), ("CPU", c.cpu)]
    }

    pub fn um_pc(&self, x: &Detalhe, largura: Pixels, cx: &mut Context<Self>) -> Div {
        let (c, g, d) = (self.cores, grande(largura), &x.d);
        let aspecto = self.aspecto.unwrap_or_else(|| primeiro(&d.problemas));
        let semana = d.linha_do_tempo.iter().filter(|f| f.t >= agora() - 7 * 86400).count();
        let l = pecas(&c, d, None);
        let fracas: Vec<&str> = l.iter().filter(|p| !p.problemas.is_empty()).map(|p| p.nome.as_str()).collect();
        // PC recém-aprovado: sem medida nenhuma, "boas" seria mentira.
        let medido = l.iter().any(|p| p.situacao != Situacao::Juntando);
        let vai = |a: Aspecto, cx: &mut Context<Self>| clique(cx, move |t, cx| { (t.aspecto, t.mira, t.falha) = (Some(a), None, None); cx.notify(); });
        let mut faixa: Vec<Stateful<Div>> = self.usos().into_iter().enumerate().map(|(i, (nome, cor))| {
            let v = d.ultimo.as_ref().filter(|_| !x.parado).and_then(CAMPOS[i]);
            let horas: Vec<f64> = d.faixa.iter().filter_map(|h| h[i]).map(f64::from).collect();
            medidor(&c, Medidor { nome, cor, canto: "7 dias".into(), valor: v.map_or("–".into(), |v| v.to_string()), unidade: if v.is_some() { "%".into() } else { String::new() },
                nota: if x.parado { "Sem contato".into() } else { em_palavras(v.map(u32::from)).into() }, limite: v.is_some_and(|v| v > 90),
                curva: (horas.len() > 1).then(|| { let q = horas.len(); curva(nome, horas, 100., q, cor) }), de: 0.44, escolhido: aspecto == Aspecto::Uso(i) }, g).on_click(vai(Aspecto::Uso(i), cx))
        }).collect();
        let sem = |nome, cor, valor: String, unidade: String, nota: String, escolhido| medidor(&c, Medidor { nome, cor, canto: String::new(), valor, unidade, nota, limite: false, curva: None, de: 0., escolhido }, g);
        faixa.push(sem("Falhas", c.suave, semana.to_string(), String::new(), "em 7 dias".into(), aspecto == Aspecto::Falhas).on_click(vai(Aspecto::Falhas, cx)));
        faixa.push(sem("Peças", if !medido { c.suave } else if fracas.is_empty() { c.acento } else { c.ruim }, if !medido { "–".into() } else if fracas.is_empty() { "Boas".into() } else { fracas.len().to_string() }, if fracas.is_empty() { String::new() } else { "com problema".into() },
            if !medido { "Ainda não medidas".into() } else if fracas.is_empty() { "Nenhuma com problema".into() } else { fracas.join(", ") }, aspecto == Aspecto::Pecas).on_click(vai(Aspecto::Pecas, cx)));
        let esquerda = match aspecto {
            Aspecto::Uso(i) => self.uso_do_pc(x, i, g, cx),
            Aspecto::Falhas => v_flex().child(self.topo_da_lista("Falhas em 30 dias", &n(d.linha_do_tempo.len() as i64, "falha", "falhas"), false, cx)).child(self.lista_de_falhas(d.linha_do_tempo.iter().map(|f| (None, f)).collect(), "Nenhuma falha registrada pelo Windows.", cx)),
            Aspecto::Pecas => {
                let inicia = d.saude.as_ref().and_then(|s| s.inicia.clone());
                v_flex().child(self.topo_da_lista("Peças", "Piores primeiro", false, cx)).children(l.iter().map(|p| h_flex().px(px(16.)).py(px(9.)).child(self.linha_da_peca(p))))
                    .child(v_flex().mt(px(6.)).px(px(16.)).py(px(14.)).gap(px(8.)).border_t_1().border_color(c.linha).child(titulo("Abre com o Windows", 15.)).child(match inicia {
                        None => calmo(&c, "Não medido"), Some(l) if l.is_empty() => calmo(&c, "Nenhum programa"),
                        Some(l) => h_flex().flex_wrap().gap(px(6.)).children(l.into_iter().map(|x| pilula(&c, x))),
                    }))
            }
        };
        self.duas_partes(faixa, esquerda, self.lado_do_pc(x, cx), "um-pc", largura)
    }

    /// Os cartões em cima, a lista à esquerda e o painel à direita: serve a todos os PCs e a um só.
    pub fn duas_partes(&self, faixa: Vec<Stateful<Div>>, esquerda: Div, direita: Div, id: &'static str, largura: Pixels) -> Div {
        let (c, g) = (self.cores, grande(largura));
        let margem = px(if g { 16. } else { 12. });
        // Trocar de assunto ou de PC começa a lista do topo.
        let chave = SharedString::from(format!("{id}-{:?}-{:?}-{:?}", self.escolhido, self.aspecto, self.vista));
        v_flex().flex_1().min_h(px(0.)).px(margem).pt(px(4.)).pb(px(12.)).gap(px(12.))
            .child(cartao(&c).flex_row().flex_shrink_0().h(px(if g { 128. } else { 96. })).children(faixa.into_iter().enumerate().map(|(i, d)| d.when(i > 0, |d| d.border_l_1().border_color(c.linha)))))
            .child(cartao(&c).flex_1().min_h(px(0.)).flex_row()
                .child(div().id(chave.clone()).flex_1().min_w(px(0.)).h_full().child(v_flex().size_full().overflow_y_scrollbar().child(esquerda)))
                .child(div().id(SharedString::from(format!("lado-{chave}"))).role(Role::Complementary).w(px(if g { 340. } else { 300. })).h_full().flex_shrink_0().border_l_1().border_color(c.linha).child(v_flex().size_full().overflow_y_scrollbar().child(direita))))
    }

    pub fn topo_da_lista(&self, nome: &str, nota: &str, limpar: bool, cx: &mut Context<Self>) -> Div {
        let c = self.cores;
        h_flex().flex_shrink_0().h(px(48.)).px(px(16.)).gap(px(12.)).items_center().child(titulo(nome.to_string(), 16.)).child(corta(nota.to_string()).flex_1().text_size(px(13.)).text_color(c.suave))
            .when(limpar, |d| d.child(botao(&c, "ver-todos", "Ver todos os PCs", false).h(px(30.)).on_click(cx.listener(|t, _, _, cx| { t.vista = None; cx.notify(); }))))
    }

    fn uso_do_pc(&self, x: &Detalhe, i: usize, g: bool, cx: &mut Context<Self>) -> Div {
        let (c, d, fuso) = (self.cores, &x.d, fuso());
        let (nome, cor) = self.usos()[i];
        let (t, (segundos, quantos)) = (agora(), prazo(self.semana));
        let medidas: Vec<(i64, u8)> = d.usos.iter().filter(|u| u.t > t - segundos).filter_map(|u| Some((u.t, CAMPOS[i](u)?))).collect();
        let pontos = trechos(medidas.iter().map(|m| (m.0, Some(m.1 as f32))), t, segundos, quantos);
        let conta = contas(medidas.iter().map(|m| m.1));
        let pico = medidas.iter().max_by_key(|m| m.1);
        let altura = if g { 200. } else { 130. };
        let grafico = if d.minutos_medidos < MINIMO || medidas.is_empty() {
            let porque = if d.minutos_medidos < MINIMO { format!("Ainda juntando dados: {} de {MINIMO} minutos medidos.", d.minutos_medidos) } else { format!("Sem medidas neste período. Último contato {}.", ha(t - x.pc.visto)) };
            v_flex().h(px(altura)).items_center().justify_center().text_color(c.suave).child(porque)
        } else { self.grafico_do_prazo(pontos, 100., cor, |v| format!("{v:.0}%"), altura, cx).child(div().pl(px(64.)).pt(px(6.)).text_size(px(12.)).text_color(c.suave).child("Onde não há linha, o PC estava desligado ou sem contato.")) };
        let traco = || "–".to_string();
        let fatos = [
            ("Agora", d.ultimo.as_ref().filter(|_| !x.parado).and_then(CAMPOS[i]).map_or_else(traco, |v| format!("{v}%")), String::new()),
            ("Média", conta.map_or_else(traco, |k| format!("{}%", k.0)), String::new()),
            ("Pico", pico.filter(|_| conta.is_some()).map_or_else(traco, |p| format!("{}%", p.1)), pico.filter(|_| conta.is_some()).map_or(String::new(), |p| data(p.0, fuso))),
            ("Acima de 90%", conta.map_or_else(traco, |k| format!("{}%", k.1)), if conta.is_some() { if g { "do tempo medido" } else { "do tempo" }.into() } else { String::new() }),
        ];
        let l = pecas(&c, d, None);
        let peca = |nome: &str| l.iter().find(|p| p.nome == nome);
        let sub = match i { 0 => peca("Memória").map(|p| p.valor.clone()), 1 => peca("Armazenamento").map(|p| p.valor.clone()), _ => None }.unwrap_or_default();
        let topo = h_flex().flex_shrink_0().h(px(48.)).px(px(16.)).gap(px(12.)).items_center().child(titulo(format!("Uso de {}", if i == 2 { nome.to_string() } else { nome.to_lowercase() }), 16.)).child(corta(sub).flex_1().text_size(px(13.)).text_color(c.suave)).child(self.troca_prazo(cx));
        let baixo = v_flex().mt(px(16.)).py(px(14.)).border_t_1().border_color(c.linha);
        let baixo = if i == 1 {
            let disco = d.saude.as_ref().and_then(|s| s.discos.iter().find(|x| x.windows == Some(true)).or(s.discos.first()));
            let ou = |v: Option<String>| v.unwrap_or_else(|| "Não medido".into());
            let espaco = peca("Espaço em C:").map(|p| if p.valor.is_empty() { None } else { Some(format!("{} {}", p.valor, p.sub)) }).unwrap_or_default();
            baixo.px(px(16.)).gap(px(6.)).child(titulo("O disco", 15.)).child(v_flex().max_w(px(420.)).gap(px(6.)).children([
                ("Tipo", ou(disco.and_then(|x| x.ssd).map(|s| if s { "SSD" } else { "HD" }.into()))),
                ("Saúde", ou(disco.and_then(|x| x.situacao).map(|s| match s { lince_central::Situacao::Saudavel => "Saudável", lince_central::Situacao::Alerta => "Em alerta", lince_central::Situacao::Falha => "Com falha" }.into()))),
                ("Desgaste", ou(disco.and_then(|x| x.desgaste).map(|v| format!("{v}%")))), ("Temperatura", ou(disco.and_then(|x| x.temperatura).map(|v| format!("{v} °C")))), ("Espaço em C:", ou(espaco)),
            ].map(|(a, b)| fato(&c, a, b)))).child(calmo(&c, "O agente não mede o disco por programa."))
        } else {
            let mut p: Vec<_> = d.programas.iter().collect();
            p.sort_by_key(|x| std::cmp::Reverse(if i == 0 { x.mem_mb } else { x.cpu.unwrap_or(0).into() }));
            let maior = [p.iter().map(|x| x.mem_mb).max().unwrap_or(1).max(1) as f64, p.iter().filter_map(|x| x.cpu).max().unwrap_or(1).max(1) as f64];
            let num = || h_flex().w(px(88.)).h_full().flex_shrink_0().pr(px(14.)).justify_end().items_center();
            let desde = t - 7 * 86400;
            baixo.child(h_flex().px(px(16.)).gap(px(10.)).items_baseline().child(titulo("Quem mais usa", 15.)).when(x.parado, |d| d.child(calmo(&c, "no último contato"))))
                .child(h_flex().h(px(28.)).pl(px(16.)).items_center().text_size(px(12.)).text_color(c.suave).child(div().flex_1().child("Programa")).child(num().child("Memória")).child(num().child("CPU")).child(num().child("Falhas")))
                .when(p.is_empty(), |d| d.child(calmo(&c, "Ainda não medido.").px(px(16.))))
                .children(p.into_iter().map(|x| {
                    let falhas = d.linha_do_tempo.iter().filter(|f| f.t >= desde && f.explicacao.titulo.strip_prefix(x.nome.as_str()).is_some_and(|r| r.starts_with(' '))).count();
                    h_flex().h(px(32.)).flex_shrink_0().pl(px(16.)).items_center().child(h_flex().flex_1().min_w(px(0.)).gap(px(10.)).items_center().child(icone("app-window").size(px(18.)).flex_shrink_0().text_color(c.suave)).child(corta(x.nome.clone())))
                        .child(calor(&c, num(), x.mem_mb as f64 / maior[0] * 1.3 - 0.3).child(tamanho(x.mem_mb))).child(calor(&c, num(), x.cpu.unwrap_or(0) as f64 / maior[1] * 1.3 - 0.3).child(x.cpu.map_or("–".into(), |v| format!("{v}%"))))
                        .child(num().when(falhas == 0, |d| d.text_color(c.suave)).child(falhas.to_string()))
                }))
        };
        v_flex().child(topo).child(div().px(px(16.)).pt(px(10.)).child(grafico))
            .child(h_flex().px(px(16.)).pt(px(14.)).gap(px(if g { 34. } else { 16. })).flex_wrap().children(fatos.map(|(a, b, nota)| dado(&c, a, b, &nota)))).child(baixo)
    }

    fn lado_do_pc(&self, x: &Detalhe, cx: &mut Context<Self>) -> Div {
        let (c, d) = (self.cores, &x.d);
        let s = situacao(&d.problemas, d.minutos_medidos);
        let contato = if x.parado { format!("sem contato {}", ha(agora() - x.pc.visto)) } else { format!("contato {}", ha(agora() - x.pc.visto)) };
        let ligado = d.saude.as_ref().filter(|_| !x.parado).map_or(String::new(), |s| format!("Ligado há {}", duracao((s.ligado_ha_s as i64 + agora() - s.t).max(0))));
        let (id, nome, resumo) = (x.pc.id, x.pc.nome.clone(), resumo(&x.pc.nome, x.parado, &contato, d, &c));
        v_flex().child(self.topo_do_lado(lince(&c, s, d.problemas.len(), 46.).into_any_element(), x.pc.nome.clone(), vec![format!("{}, {contato}", estado_em_palavras(s)), ligado], false, None))
            .when(x.parado, |v| v.child(div().px(px(18.)).pb(px(12.)).text_color(c.suave).child("O PC pode estar desligado ou fora da rede. O que ele medir enquanto isso chega quando voltar, até 14 dias.")))
            .when(d.problemas.is_empty(), |v| v.child(div().px(px(18.)).pb(px(14.)).child(if s == Situacao::Juntando { "Com 1 hora medida já dá para apontar falta de memória, disco ou processador no limite." } else { "Nenhum problema em 7 dias." })))
            .children(d.problemas.iter().map(|p| self.problema_do_pc(p, cx)))
            .child(v_flex().px(px(18.)).py(px(14.)).gap(px(8.)).border_t_1().border_color(c.linha)
                .child(botao(&c, "resumo", "Copiar resumo deste PC", false).on_click(cx.listener(move |t, _, _, cx| { cx.write_to_clipboard(ClipboardItem::new_string(resumo.clone())); t.dizer("Resumo copiado.", cx); })))
                .child(botao(&c, "remover", "Remover este PC", false).text_color(c.ruim).on_click(cx.listener(move |t, _, w, cx| t.pedir_remocao(id, nome.clone(), w, cx)))))
    }

    /// O problema para o técnico: a causa e o conserto, sem os passos de quem usa o PC.
    fn problema_do_pc(&self, p: &Problema, cx: &mut Context<Self>) -> Div {
        let c = self.cores;
        let s = if p.nivel == Nivel::Problema { Situacao::Problema } else { Situacao::Atencao };
        v_flex().px(px(18.)).py(px(14.)).gap(px(8.)).border_t_1().border_color(c.linha)
            .child(h_flex().items_start().child(sinal(&c, s).pt(px(5.))).child(titulo(p.titulo.clone(), 16.).flex_1().min_w(px(0.)))).child(p.simples.clone())
            .children(p.acao.clone().or(p.faca.clone()).map(|f| v_flex().gap(px(2.)).child(titulo("Conserto", 15.)).child(f)))
            .child(self.detalhes(format!("tec-{}-{}", p.regra, p.alvo), &p.titulo, || v_flex().gap(px(6.)).text_size(px(13.)).child(format!("{}{}", confianca(p.confianca), p.porque))
                .children(p.passos.iter().enumerate().map(|(i, x)| h_flex().items_start().gap_2().child(format!("{}.", i + 1)).child(div().flex_1().min_w(px(0.)).child(x.clone())))), cx))
    }
}

/// O que o técnico cola no chamado.
fn resumo(nome: &str, parado: bool, contato: &str, d: &Diagnostico, c: &Cores) -> String {
    let uso = |i: usize| d.ultimo.as_ref().filter(|_| !parado).and_then(CAMPOS[i]).map_or("não medido".into(), |v| format!("{v}%"));
    let falhas = d.linha_do_tempo.iter().filter(|f| f.t >= agora() - 7 * 86400).count();
    let l = pecas(c, d, None);
    let partes = ["Memória", "Armazenamento", "Espaço em C:"].iter().filter_map(|n| l.iter().find(|p| p.nome == *n && !p.valor.is_empty())).map(|p| [p.valor.as_str(), p.sub.as_str()].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(if p.nome.starts_with("Espaço") { " " } else { ", " })).collect::<Vec<_>>().join("; ");
    let problemas = d.problemas.iter().map(|p| format!(" {}: {}. {}{}", p.titulo, p.acao.as_deref().or(p.faca.as_deref()).unwrap_or("veja os detalhes no Lince").trim_end_matches('.'), confianca(p.confianca), p.porque)).collect::<String>();
    let partes = if partes.is_empty() { String::new() } else { format!(" {partes}.") };
    format!("{nome} ({}, {contato}). Memória {}, disco {}, CPU {}. {} em 7 dias.{partes}{problemas}", primeira_maiuscula(&estado_em_palavras(situacao(&d.problemas, d.minutos_medidos)).to_lowercase()), uso(0), uso(1), uso(2), n(falhas as i64, "falha", "falhas"))
}

#[cfg(test)]
mod testes {
    use super::{primeiro, resumo, Aspecto};
    use crate::{dados::{detalhe, estado, Nucleo}, telas::pecas::cores};

    #[test]
    fn abre_no_assunto_do_pior_problema() {
        let n = Nucleo::exemplo().unwrap();
        let c = n.central.as_deref().unwrap();
        let e = estado(c).unwrap();
        let de = |nome: &str| detalhe(c, e.pcs.iter().find(|p| p.pc.nome == nome).unwrap().pc.id).unwrap().unwrap().d;
        for (nome, quer) in [("FINANCEIRO-01", Aspecto::Uso(0)), ("FINANCEIRO-02", Aspecto::Pecas), ("VENDAS-03", Aspecto::Uso(2)), ("PROJETOS-01", Aspecto::Falhas), ("PROJETOS-02", Aspecto::Pecas), ("VENDAS-02", Aspecto::Uso(0))] {
            assert_eq!(primeiro(&de(nome).problemas), quer, "{nome}");
        }
        let r = resumo("X", false, "contato agora", &de("FINANCEIRO-01"), &cores());
        assert!(r.starts_with("X (Problema, contato agora). Memória ") && r.contains("em 7 dias. 8 GB") && r.contains("Causa provável. "), "{r}");
        let r = resumo("X", false, "contato agora", &lince_central::diagnosticar_historico(&lince_central::regras::Regras::embutidas().unwrap(), Default::default(), 0, 0), &cores());
        assert!(r.ends_with("0 falhas em 7 dias."), "{r}");
    }
}
