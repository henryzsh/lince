//! Componentes deste PC: a saúde das peças, os monitores, o ícone perto do relógio e os limites que geram aviso.
use super::{diagnostico::num, monitor, pecas::*, Tela};
use crate::{dados::{Agora, Maquina, Situacao, BARRA, CARTAO, ICONE, MESA}, historico::LIMITES};
use gpui_kit::{component::{h_flex, scroll::ScrollableElement as _, v_flex, Sizable}, prelude::FluentBuilder as _, *};
use lince_central::{regras::{Nivel, Problema, Valor}, Diagnostico, Situacao as Saude};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Secao { Pecas, Monitores, Bandeja, Limites }

/// Uma peça e o que se sabe dela. `problemas` são os das regras, que explicam a causa e o conserto.
pub struct Peca<'a> { pub situacao: Situacao, pub texto: String, pub desenho: &'static str, pub cor: Hsla, pub nome: &'static str, pub valor: String, pub sub: String, pub problemas: Vec<&'a Problema> }

/// A peça de cada regra. O que é de um programa ou de hábito não é peça.
fn peca_da_regra(regra: &str) -> Option<&'static str> {
    Some(match regra {
        "falta-memoria" | "memoria-no-limite" | "memoria-esgotou" => "Memória",
        "disco-quase-cheio" | "pouco-espaco" | "espaco-diminuindo" => "Espaço em C:",
        "processador-no-limite" => "Processador",
        "video-reiniciou" => "Gráficos",
        "bateria-gasta" => "Bateria",
        "defeito-de-hardware" | "hardware-corrigindo-erros" | "tela-azul" => "Peças internas",
        "congelou-ate-segurar-o-botao" | "queda-notebook" | "queda-energia" => "Energia",
        r if r.starts_with("disco-") || r.starts_with("hd-") || r.starts_with("ssd-") || r == "erros-de-disco" => "Armazenamento",
        _ => return None,
    })
}

/// Piores primeiro. `maquina` só existe para este PC: de longe, o agente não envia o modelo das peças.
pub fn pecas<'a>(c: &Cores, d: &'a Diagnostico, maquina: Option<&Maquina>) -> Vec<Peca<'a>> {
    let s = &d.sinais;
    let vezes = |v: Option<i64>, nada: &str, uma: &str, varias: &str| match v { None => "Não medido".into(), Some(0) => nada.to_string(), Some(x) => n(x, uma, varias) };
    let saude = d.saude.as_ref();
    let discos = saude.map_or(&[][..], |s| &s.discos);
    let disco = discos.iter().find(|x| x.windows == Some(true)).or(discos.first());
    let letra_c = saude.and_then(|s| s.volumes.iter().find(|v| v.letra == 'C').or(s.volumes.first()));
    let padrao = match s.get("memoria_padrao") { Some(Valor::Texto(p)) => format!(" {p}"), _ => String::new() };
    let tem_bateria = matches!(s.get("tem_bateria"), Some(Valor::SimNao(true)));
    let quedas = num(s, "quedas_sem_botao").zip(num(s, "quedas_com_botao")).map(|(a, b)| a + b);
    // Nome, desenho, cor, valor e detalhe. Valor vazio: não medido.
    let mut brutas: Vec<(&'static str, &'static str, Hsla, Option<String>, String)> = vec![
        ("Memória", "memory-stick", c.mem, num(s, "memoria_gb").map(|g| format!("{g} GB{padrao}")), num(s, "encaixes_livres").map_or(String::new(), |e| n(e, "encaixe livre", "encaixes livres"))),
        ("Armazenamento", "hard-drive", c.disco, disco.map(|x| [Some(x.nome.clone()), x.ssd.map(|s| if s { "SSD" } else { "HD" }.to_string())].into_iter().flatten().collect::<Vec<_>>().join(", ")),
            disco.map_or(String::new(), |x| [
                x.situacao.map_or("saúde não medida", |s| match s { Saude::Saudavel => "saudável", Saude::Alerta => "em alerta", Saude::Falha => "com falha" }).to_string(),
                x.desgaste.map_or("desgaste não medido".into(), |v| format!("{v}% de desgaste")), x.temperatura.map_or("temperatura não medida".into(), |v| format!("{v} °C")),
            ].join(", "))),
        ("Espaço em C:", "folder", c.disco, letra_c.map(|v| format!("{} GB livres", v.livre_gb)), letra_c.map_or(String::new(), |v| format!("de {} GB", v.total_gb))),
        ("Gráficos", "monitor", c.gpu, Some(maquina.and_then(|m| m.video.clone()).unwrap_or_default()), vezes(num(s, "video_reiniciou"), "nenhuma falha em 7 dias", "falha em 7 dias", "falhas em 7 dias")),
        ("Bateria", "battery", c.suave, num(s, "bateria_pct").map(|b| format!("Guarda {b}% da carga de fábrica")), if tem_bateria { String::new() } else { "PC de mesa ou não informada".into() }),
        ("Energia", "zap", c.suave, quedas.map(|q| if q == 0 { "Nenhum desligamento sozinho".into() } else { format!("Apagou sozinho {}", n(q, "vez", "vezes")) }), "em 7 dias".into()),
        ("Peças internas", "wrench", c.suave, num(s, "erros_hardware").map(|q| if q == 0 { "Nenhum erro grave".into() } else { n(q, "erro grave", "erros graves") }), match num(s, "telas_azuis") { Some(t) if t > 0 => format!("e {} em 7 dias", n(t, "tela azul", "telas azuis")), _ => "em 7 dias".into() }),
    ];
    if let Some(m) = maquina { brutas.insert(0, ("Processador", "cpu", c.cpu, m.processador.clone(), if m.nucleos > 0 { n(m.nucleos as i64, "núcleo lógico", "núcleos lógicos") } else { String::new() })); }
    // Processador no limite também aparece de longe, onde não há o modelo.
    else if d.problemas.iter().any(|p| p.regra == "processador-no-limite") { brutas.insert(0, ("Processador", "cpu", c.cpu, Some(String::new()), "acima de 90% por muito tempo".into())); }
    let mut v: Vec<Peca> = brutas.into_iter().map(|(nome, desenho, cor, valor, sub)| {
        let problemas: Vec<&Problema> = d.problemas.iter().filter(|p| peca_da_regra(&p.regra) == Some(nome)).collect();
        let (situacao, texto) = match (problemas.first(), &valor) {
            (Some(p), _) => (if p.nivel == Nivel::Problema { Situacao::Problema } else { Situacao::Atencao }, p.titulo.clone()),
            (None, None) => (Situacao::Juntando, "Não medido".into()),
            _ => (Situacao::Bom, "Tudo certo".into()),
        };
        Peca { situacao, texto, desenho, cor, nome, valor: valor.unwrap_or_default(), sub, problemas }
    }).collect();
    v.sort_by_key(|p| p.situacao);
    v
}

impl Tela {
    pub fn linha_da_peca(&self, p: &Peca) -> Div {
        let c = self.cores;
        let sub = [p.valor.as_str(), p.sub.as_str()].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(if p.sub.starts_with("em 7") || p.sub.starts_with("de ") || p.sub.starts_with("e ") { " " } else { ", " });
        h_flex().flex_1().min_w(px(0.)).gap(px(14.)).items_center().child(quadro(p.desenho, p.cor))
            .child(v_flex().flex_1().min_w(px(0.)).child(p.nome).child(calmo(&c, primeira_maiuscula(&sub))))
            .child(h_flex().flex_shrink_0().max_w(relative(0.45)).items_center().child(sinal(&c, p.situacao)).child(div().min_w(px(0.)).when(p.situacao == Situacao::Juntando, |d| d.text_color(c.suave)).child(p.texto.clone())))
    }

    pub fn componentes(&self, largura: Pixels, cx: &mut Context<Self>) -> Div {
        let (c, e) = (self.cores, &self.local);
        let menu = v_flex().w(px(if largura < px(1050.) { 180. } else { 220. })).flex_shrink_0().gap(px(4.)).children([("Saúde das peças", "cpu", Secao::Pecas), ("Monitores", "monitor", Secao::Monitores), ("Bandeja do sistema", "panel-bottom", Secao::Bandeja), ("Limites", "triangle-alert", Secao::Limites)].map(|(nome, desenho, secao)| {
            let atual = e.secao == secao;
            h_flex().id(nome).role(Role::Tab).aria_label(nome).aria_selected(atual).tab_index(0).relative().h(px(38.)).px(px(14.)).gap(px(10.)).items_center().rounded(px(6.)).border_1().border_color(c.fundo).cursor_pointer().whitespace_nowrap()
                .when(atual, |d| d.bg(c.calmo).child(div().absolute().left_0().top(px(10.)).bottom(px(10.)).w(px(3.)).rounded(px(2.)).bg(c.acento))).when(!atual, |d| d.hover(|s| s.bg(c.calmo.opacity(0.5)))).focus_visible(|s| s.border_color(c.acento))
                .on_click(cx.listener(move |t, _, _, cx| { t.local.secao = secao; cx.notify(); })).child(icone(desenho).size(px(18.)).text_color(c.suave)).child(nome)
        }));
        let folha = v_flex().w_full().max_w(px(820.)).gap(px(8.)).pb(px(14.));
        let chave = |id: &'static str, nome: &str, cx: &mut Context<Self>| self.chave(id, nome.to_string(), self.ligado(id), move |t, l, _, cx| t.ligar(id, l, cx), cx);
        let dentro = match (e.secao, &e.diagnostico) {
            (Secao::Limites, _) => folha.child(titulo("Limites", 20.)).child(div().pb(px(4.)).text_color(c.suave).child("O Windows avisa quando passar de um destes. O mesmo aviso não volta por 7 dias."))
                .children(LIMITES.iter().zip(["memory-stick", "hard-drive", "triangle-alert"]).map(|((id, nome, sub), desenho)| self.linha_de_ajuste(desenho, nome, sub).child(chave(id, nome, cx))))
                .child(calmo(&c, "Os avisos chegam enquanto o Lince estiver aberto, mesmo sem a janela.")),
            (Secao::Bandeja, _) => folha.child(titulo("Bandeja do sistema", 20.)).child(div().pb(px(4.)).text_color(c.suave).child("O que aparece perto do relógio do Windows."))
                .child(self.linha_de_ajuste("eye", "Mostrar o ícone perto do relógio", "Sem ele, abra o Lince pelo menu Iniciar.").child(chave(ICONE.0, "Mostrar o ícone perto do relógio", cx)))
                .child(self.linha_de_ajuste("app-window", "Resumo ao passar o cursor", "Mostra CPU, memória e rede sem abrir o Lince. Precisa do ícone.").child(chave(CARTAO.0, "Resumo ao passar o cursor", cx))),
            (Secao::Monitores, _) => {
                let a = Agora { cpu: e.agora(0), mem: e.agora(1), rede: e.agora(3), gpu: e.agora(4) };
                let cartao_ = |id: (&'static str, bool), nome: &'static str, sub: &'static str, foto: Div, cx: &mut Context<Self>| cartao(&c).flex_shrink_0().child(h_flex().items_stretch()
                    .child(v_flex().flex_1().min_w(px(0.)).p(px(16.)).gap(px(10.)).child(titulo(nome, 16.)).child(calmo(&c, sub)).child(chave(id.0, nome, cx)))
                    .child(h_flex().w(px(260.)).flex_shrink_0().min_h(px(142.)).justify_center().items_center().bg(c.calmo).child(foto)));
                folha.child(titulo("Monitores", 20.)).child(div().pb(px(4.)).text_color(c.suave).child("As medidas à vista, sem abrir o Lince. Somem quando algo ocupa a tela inteira."))
                    .child(cartao_(MESA, "Monitor da área de trabalho", "Uma pequena janela por cima das outras. Arraste para onde quiser.", div().w(monitor::MESA.width).h(monitor::MESA.height).child(monitor::na_mesa(&c, &a)), cx))
                    .child(cartao_(BARRA, "Monitor da barra de tarefas", "As medidas ao lado do relógio. Clique nelas para abrir o Lince.", div().w(monitor::BARRA.width).h(monitor::BARRA.height).child(monitor::na_barra(&c, &a)), cx))
                    .child(calmo(&c, "Eles aparecem enquanto o Lince estiver aberto, mesmo sem a janela."))
            }
            (_, None) => folha.child(vazio(&c, "Lendo as peças deste PC…", false)),
            (_, Some(d)) => {
                let l = pecas(&c, d, Some(&e.maquina));
                let fracas = l.iter().filter(|p| !p.problemas.is_empty()).count();
                let frase = match fracas { 0 => "Nenhuma peça com problema.".into(), 1 => "Uma peça pede atenção. Clique para saber mais.".to_string(), x => format!("{x} peças pedem atenção. Clique para saber mais.") };
                folha.child(titulo("Saúde das peças", 20.)).child(div().pb(px(4.)).text_color(c.suave).child(frase)).children(l.iter().enumerate().map(|(i, p)| {
                    let (abre, aberta) = (!p.problemas.is_empty(), e.peca == Some(i));
                    cartao(&c).flex_shrink_0().child(h_flex().id(("peca", i)).px(px(16.)).py(px(11.)).gap(px(10.)).items_center().child(self.linha_da_peca(p))
                        .when(abre, |d| d.role(Role::Button).aria_label(p.nome).aria_expanded(aberta).tab_index(0).cursor_pointer().hover(|s| s.bg(c.calmo.opacity(0.35))).focus_visible(|s| s.bg(c.calmo.opacity(0.6))).child(icone(if aberta { "chevron-down" } else { "chevron-right" }).small().text_color(c.suave))
                            .on_click(cx.listener(move |t, _, _, cx| { t.local.peca = if t.local.peca == Some(i) { None } else { Some(i) }; cx.notify(); }))))
                        .when(aberta, |d| d.children(p.problemas.iter().map(|x| self.problema(x, p.problemas.len() > 1, cx))))
                }))
            }
        };
        h_flex().flex_1().min_h(px(0.)).items_stretch().gap(px(16.)).child(menu).child(div().id(SharedString::from(format!("{:?}", e.secao))).flex_1().min_w(px(0.)).child(v_flex().size_full().overflow_y_scrollbar().child(dentro)))
    }
}

pub fn primeira_maiuscula(t: &str) -> String {
    let mut l = t.chars();
    l.next().map_or(String::new(), |a| a.to_uppercase().collect::<String>() + l.as_str())
}

#[cfg(test)]
mod testes {
    use super::{peca_da_regra, pecas, primeira_maiuscula};
    use crate::{dados::{detalhe, estado, Nucleo, Situacao}, telas::pecas::cores};

    #[test]
    fn toda_regra_de_peca_tem_lugar() {
        for r in ["falta-memoria", "disco-gasto", "disco-ocupado", "ssd-quente", "hd-quente", "hd-lento", "erros-de-disco", "pouco-espaco", "video-reiniciou", "queda-energia", "tela-azul", "bateria-gasta"] { assert!(peca_da_regra(r).is_some(), "{r}"); }
        assert_eq!([peca_da_regra("disco-quase-cheio"), peca_da_regra("programa-trava"), peca_da_regra("sem-reiniciar")], [Some("Espaço em C:"), None, None]);
        assert_eq!((primeira_maiuscula("é isso"), primeira_maiuscula("")), ("É isso".into(), String::new()));
    }

    #[test]
    fn piores_primeiro() {
        let n = Nucleo::exemplo().unwrap();
        let k = n.central.as_deref().unwrap();
        let id = estado(k).unwrap().pcs.iter().find(|p| p.pc.nome == "FINANCEIRO-02").unwrap().pc.id;
        let d = detalhe(k, id).unwrap().unwrap().d;
        let l = pecas(&cores(), &d, None);
        assert_eq!((l[0].nome, l[0].situacao, l[0].problemas.len()), ("Armazenamento", Situacao::Problema, 2));
        assert!(l.windows(2).all(|x| x[0].situacao <= x[1].situacao));
    }
}
