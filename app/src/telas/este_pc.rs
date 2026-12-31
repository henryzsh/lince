//! O próprio PC: Processos, e o que as outras telas dele têm em comum. Desenho em docs/prototipo/este-pc.html.
use super::{componentes::Secao, diagnostico::{confianca, num}, pecas::*, solucoes::{solucoes, Faz, Passo}, Tela};
use crate::{dados::{fuso, situacao, Local, Maquina, Situacao, MINIMO}, inicio::Programa, leitura::{abrir_configuracoes, fechar, Extras, Fechou}, processos::{total, Consumo, Grupo, Item}};
use gpui_kit::{component::{h_flex, scroll::ScrollableElement as _, tooltip::Tooltip, v_flex, Sizable}, prelude::FluentBuilder as _, *};
use lince_agente::sistema::agora;
use lince_central::{regras::{Nivel, Problema, Valor}, Diagnostico};
use std::{collections::{HashMap, HashSet, VecDeque}, time::Duration};

pub const PONTOS: usize = 60;
const GRUPOS: [(Grupo, &str); 3] = [(Grupo::Aplicativos, "Aplicativos"), (Grupo::SegundoPlano, "Segundo plano"), (Grupo::Windows, "Windows")];

#[derive(Clone, Copy, PartialEq, Default)]
pub enum Parte { #[default] Processos, Desempenho, Inicializacao, Historico, Componentes, Configuracoes, Sobre }

#[derive(Clone, Copy, PartialEq, Default)]
enum Coluna { #[default] Nome, Pid, Cpu, Memoria, Leitura, Gravacao, Gpu, Threads, Identificadores }
use Coluna::*;

struct Desc { coluna: Coluna, nome: &'static str, ajuda: &'static str, largura: f32, so_larga: bool }
const COLUNAS: [Desc; 8] = [
    Desc { coluna: Pid, nome: "PID", ajuda: "O número do processo no Windows", largura: 80., so_larga: true },
    Desc { coluna: Cpu, nome: "CPU", ajuda: "Quanto o processador está trabalhando", largura: 80., so_larga: false },
    Desc { coluna: Memoria, nome: "Memória", ajuda: "Espaço para manter programas abertos. Não é onde ficam as fotos", largura: 96., so_larga: false },
    Desc { coluna: Leitura, nome: "Leitura", ajuda: "O que o programa está lendo, quase tudo do disco", largura: 104., so_larga: false },
    Desc { coluna: Gravacao, nome: "Gravação", ajuda: "O que o programa está gravando, quase tudo no disco", largura: 104., so_larga: false },
    Desc { coluna: Gpu, nome: "GPU", ajuda: "Uso da placa de vídeo", largura: 76., so_larga: false },
    Desc { coluna: Threads, nome: "Threads", ajuda: "Tarefas dentro do programa", largura: 84., so_larga: true },
    Desc { coluna: Identificadores, nome: "Identificadores", ajuda: "Arquivos e outros recursos abertos", largura: 128., so_larga: true },
];

impl Coluna {
    fn valor(self, u: &Consumo) -> Option<f64> {
        match self { Nome | Pid => None, Cpu => Some(u.cpu), Memoria => Some(u.mem_mb), Leitura => Some(u.leitura), Gravacao => Some(u.gravacao), Gpu => u.gpu, Threads => Some(u.threads.into()), Identificadores => Some(u.identificadores.into()) }
    }
    fn texto(self, u: &Consumo) -> String {
        let Some(v) = self.valor(u) else { return if self == Gpu { "–".into() } else { String::new() } };
        match self { Cpu | Gpu => format!("{v:.0}%"), Memoria => tamanho(v.round() as u32), Leitura | Gravacao => taxa(v), _ => format!("{v:.0}") }
    }
    /// De quanto para cima alguém "pesa", mesmo que os outros usem ainda menos.
    fn piso(self) -> f64 {
        match self { Memoria => 300., Leitura | Gravacao => 0.5, _ => 4. }
    }
    /// Zero na tela aparece em cinza.
    fn some(self, u: &Consumo) -> bool {
        match self { Cpu | Gpu => self.valor(u).is_none_or(|v| v < 0.5), Leitura | Gravacao => self.valor(u).is_some_and(|v| v < 0.005), _ => false }
    }
}

/// O caminho até fechar um programa: sempre pergunta antes.
#[derive(Clone, Copy, PartialEq, Default)]
enum Pergunta { #[default] Nenhuma, Fechar, Fechando, Insistir }

pub struct EstePc {
    pub parte: Parte,
    /// CPU, memória, disco, rede e GPU. `None` é "não medido".
    pub curvas: [VecDeque<Option<f64>>; 5],
    /// Quanto da CPU era do próprio Windows, para o gráfico de Desempenho.
    pub kernel: VecDeque<Option<f64>>,
    pub extras: Extras,
    pub itens: Vec<Item>,
    /// CPU e memória do último minuto de cada programa, para o painel dele.
    pub por_item: HashMap<String, VecDeque<(f64, f64)>>,
    pub maquina: Maquina,
    pub diagnostico: Option<Box<Diagnostico>>,
    /// Vazio: aberto quando há largura.
    painel: Option<bool>,
    escolhido: Option<String>,
    problemas: bool,
    pergunta: Pergunta,
    abertos: HashSet<String>,
    fechados: HashSet<Grupo>,
    ordem: Coluna,
    sobe: bool,
    pub sem_windows: bool,
    /// O que Desempenho e Histórico mostram: a posição em `curvas`.
    pub recurso: usize,
    pub hist: usize,
    pub hist_falhas: bool,
    /// Em Componentes: a peça aberta e a parte escolhida.
    pub peca: Option<usize>,
    pub secao: Secao,
    /// Quem abre com o PC, na ordem de quando a pessoa entrou na tela.
    pub inicio: Option<Vec<Programa>>,
}

impl Default for EstePc {
    fn default() -> Self {
        Self { parte: Parte::Processos, curvas: Default::default(), kernel: VecDeque::new(), extras: Extras::default(), itens: vec![], por_item: HashMap::new(), maquina: Default::default(), diagnostico: None, painel: None, escolhido: None, problemas: false,
            pergunta: Pergunta::Nenhuma, abertos: HashSet::new(), fechados: HashSet::new(), ordem: Nome, sobe: true, sem_windows: false,
            recurso: 0, hist: 0, hist_falhas: false, peca: None, secao: Secao::Pecas, inicio: None }
    }
}

impl EstePc {
    pub fn chegou(&mut self, l: Local) {
        match l {
            Local::Maquina(m) => self.maquina = m,
            Local::Diagnostico(d) => self.diagnostico = Some(d),
            Local::Medida { uso, rede, gpu, itens, extras } => {
                let p = |x: Option<u8>| x.map(f64::from);
                for (curva, v) in self.curvas.iter_mut().zip([p(uso.cpu), p(uso.mem), p(uso.disco), Some(rede), gpu]) { guardar(curva, v); }
                guardar(&mut self.kernel, extras.kernel);
                self.extras = extras;
                let Some(itens) = itens else { return };
                self.por_item.retain(|k, _| itens.iter().any(|x| x.chave == *k));
                for x in &itens { guardar(self.por_item.entry(x.chave.clone()).or_default(), (x.uso.cpu, x.uso.mem_mb)); }
                self.itens = itens;
                // O programa escolhido pode ter fechado sozinho.
                if self.pergunta != Pergunta::Fechando && self.item().is_none() { (self.escolhido, self.pergunta) = (None, Pergunta::Nenhuma); }
            }
        }
    }
    fn item(&self) -> Option<&Item> {
        self.itens.iter().find(|x| Some(&x.chave) == self.escolhido.as_ref())
    }
    /// Média de 10 segundos, para a palavra não ficar trocando.
    fn recente(&self, i: usize) -> Option<u32> {
        media(self.curvas[i].iter().rev().take(10).flatten().map(|v| *v as u8))
    }
    pub fn agora(&self, i: usize) -> Option<f64> {
        self.curvas[i].back().copied().flatten()
    }
    /// O teto do gráfico: 100%, ou o maior valor da rede no último minuto.
    pub fn teto(&self, i: usize) -> f64 {
        if i == 3 { self.curvas[3].iter().flatten().fold(1., |a: f64, b| a.max(*b)).ceil() } else { 100. }
    }
    /// O valor de agora e a unidade.
    pub fn valor(&self, i: usize) -> (String, String) {
        let total_gb = self.maquina.mem_mb as f64 / 1024.;
        match (i, self.agora(i)) {
            (_, None) => ("–".into(), String::new()),
            (1, Some(v)) if total_gb > 0. => (virgula(total_gb * v / 100.), format!("/ {} GB", virgula(total_gb))),
            (3, Some(v)) => (virgula(v), "MB/s".into()),
            (_, Some(v)) => (format!("{v:.0}"), "%".into()),
        }
    }
    pub fn com_painel(&self, largura: Pixels) -> bool {
        self.painel.unwrap_or(grande(largura))
    }
    fn voltar(&mut self, largura: Pixels) {
        (self.escolhido, self.problemas, self.pergunta) = (None, false, Pergunta::Nenhuma);
        if !grande(largura) { self.painel = None; }
    }
}

fn guardar<T>(l: &mut VecDeque<T>, v: T) {
    if l.len() == PONTOS { l.pop_front(); }
    l.push_back(v);
}
pub fn grande(l: Pixels) -> bool { l >= px(1050.) }
pub fn larga(l: Pixels) -> bool { l >= px(1600.) }

/// Um texto numa caixa que cede largura e corta com reticências.
pub fn corta(texto: impl Into<SharedString>) -> Div {
    div().min_w(px(0.)).truncate().child(texto.into())
}

impl Tela {
    pub fn este_pc(&self, largura: Pixels, cx: &mut Context<Self>) -> AnyElement {
        let c = self.cores;
        let e = &self.local;
        let margem = px(if grande(largura) { 16. } else { 12. });
        let corpo = v_flex().flex_1().min_h(px(0.)).px(margem).pt(px(4.)).pb(px(12.)).gap(px(12.));
        match e.parte {
            Parte::Processos => corpo.children(e.diagnostico.as_ref().and_then(|d| self.recado_do_pc(d, largura, cx))).child(self.faixa(largura, cx))
                .child(cartao(&c).flex_1().min_h(px(0.)).flex_row().child(self.tabela(largura, cx)).when(e.com_painel(largura), |d| d.child(self.lado(largura, cx)))),
            Parte::Desempenho => corpo.child(self.desempenho(largura, cx)),
            Parte::Inicializacao => self.inicializacao(corpo, largura, cx),
            Parte::Historico => self.historico(corpo, largura, cx),
            Parte::Componentes => corpo.child(self.componentes(largura, cx)),
            Parte::Configuracoes => corpo.child(self.configuracoes(cx)),
            Parte::Sobre => corpo.child(self.sobre(cx)),
        }.into_any_element()
    }

    pub fn ver_parte(&mut self, p: Parte, cx: &mut Context<Self>) {
        self.local.parte = p;
        (self.falha, self.mira, self.local.peca, self.local.secao) = (None, None, None, Secao::Pecas);
        if p == Parte::Inicializacao { self.ler_inicio(cx); }
        if p == Parte::Configuracoes { self.reler_ajustes(cx); }
        cx.notify();
    }

    /// Esc fecha o que estiver aberto no painel.
    pub fn soltar(&mut self, largura: Pixels, cx: &mut Context<Self>) {
        self.local.voltar(largura);
        cx.notify();
    }

    // ---------- O recado ----------
    /// A primeira coisa da tela, só quando há problema. Com tudo certo, o rodapé já diz.
    fn recado_do_pc(&self, d: &Diagnostico, largura: Pixels, cx: &mut Context<Self>) -> Option<Div> {
        let c = self.cores;
        let p = d.problemas.first()?;
        let (s, quantos, g) = (situacao(&d.problemas, MINIMO), d.problemas.len(), grande(largura));
        let texto = StyledText::new(format!("{}. {}", p.titulo, p.simples)).with_highlights([(0..p.titulo.len() + 1, HighlightStyle { color: Some(c.tinta), ..Default::default() })]);
        Some(cartao(&c).flex_row().flex_shrink_0().items_center().gap(px(18.)).px(px(if g { 18. } else { 14. })).py(px(if g { 12. } else { 7. }))
            .child(lince(&c, s, quantos, if g { 64. } else { 46. }))
            .child(v_flex().flex_1().min_w(px(0.)).child(titulo(if s == Situacao::Problema { "Seu PC está com problema" } else { "Seu PC pede atenção" }, if g { 21. } else { 17. }))
                .child(div().mt(px(2.)).text_color(c.suave).text_size(px(if g { 14. } else { 13. })).line_clamp(2).child(texto)))
            .child(botao(&c, "resolver", if quantos > 1 { format!("Resolver os {quantos} problemas") } else { "Resolver".into() }, true).h(px(36.)).on_click(cx.listener(|t, _, w, cx| t.ver_problemas(w, cx)))))
    }

    pub fn ver_problemas(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.limpar_busca(window, cx);
        self.ver_parte(Parte::Processos, cx);
        (self.local.problemas, self.local.escolhido, self.local.pergunta, self.local.painel) = (true, None, Pergunta::Nenhuma, Some(true));
    }

    // ---------- Os medidores ----------
    fn faixa(&self, largura: Pixels, cx: &mut Context<Self>) -> Div {
        let (c, e, g) = (self.cores, &self.local, grande(largura));
        let ajudas = [COLUNAS[1].ajuda, COLUNAS[2].ajuda, "Quanto o disco está trabalhando", "Uso da internet e da rede", COLUNAS[5].ajuda];
        cartao(&c).flex_row().flex_shrink_0().h(px(if larga(largura) { 130. } else if g { 128. } else { 96. })).children(c.recursos().into_iter().zip(ajudas).enumerate().map(|(i, ((nome, cor), ajuda))| {
            let nota = if i == 3 { if e.agora(3).is_some() { "Entrada e saída" } else { "Não medido" } } else { em_palavras(e.recente(i)) };
            let (valor, unidade) = e.valor(i);
            let canto = match i { 1 if e.maquina.mem_mb > 0 => format!("{} GB", virgula(e.maquina.mem_mb as f64 / 1024.)), 3 => format!("{:.0} MB/s", e.teto(3)), _ => "100%".into() };
            let desenho = (e.curvas[i].iter().flatten().count() > 1).then(|| curva(nome, e.curvas[i].iter().map(|v| v.unwrap_or(0.)), e.teto(i), PONTOS, cor));
            medidor(&c, Medidor { nome, cor, canto, valor, unidade, nota: nota.into(), limite: nota == "No limite", curva: desenho, de: if i > 2 { 0.58 } else { 0.44 }, escolhido: false }, g)
                .when(i > 0, |d| d.border_l_1().border_color(c.linha)).tooltip(move |w, cx| Tooltip::new(ajuda).build(w, cx))
                .on_click(cx.listener(move |t, _, w, cx| { t.limpar_busca(w, cx); t.local.recurso = i; t.ver_parte(Parte::Desempenho, cx); }))
        }))
    }

    // ---------- A tabela ----------
    /// O que passa pela busca, com os processos do Windows só se a pessoa quiser.
    fn itens(&self, cx: &App) -> Vec<&Item> {
        let procura = sem_acento(self.busca.read(cx).value().trim());
        let e = &self.local;
        let mut l: Vec<&Item> = e.itens.iter().filter(|x| !(e.sem_windows && x.grupo == Grupo::Windows)).filter(|x| sem_acento(&format!("{} {}", x.nome, x.exe)).contains(&procura) || x.ids.iter().any(|i| i.0.to_string() == procura)).collect();
        l.sort_by(|a, b| {
            let o = match e.ordem {
                Nome => sem_acento(&a.nome).cmp(&sem_acento(&b.nome)),
                Pid => a.ids.iter().map(|x| x.0).min().cmp(&b.ids.iter().map(|x| x.0).min()),
                k => k.valor(&a.uso).unwrap_or(-1.).total_cmp(&k.valor(&b.uso).unwrap_or(-1.)),
            };
            (if e.sobe { o } else { o.reverse() }).then_with(|| a.chave.cmp(&b.chave))
        });
        l
    }

    /// Quantas vezes o programa travou ou fechou com erro em 7 dias.
    fn travou(&self, x: &Item) -> usize {
        let comeco = agora() - 7 * 86400;
        self.local.diagnostico.as_ref().map_or(0, |d| d.linha_do_tempo.iter().filter(|f| f.t >= comeco && f.explicacao.titulo.strip_prefix(x.nome_nas_falhas.as_str()).is_some_and(|r| r.starts_with(' '))).count())
    }

    fn tabela(&self, largura: Pixels, cx: &mut Context<Self>) -> Div {
        let (c, e, g) = (self.cores, &self.local, grande(largura));
        let (tecnico, aperto) = (self.nucleo.central.is_some(), e.com_painel(largura) && !g);
        let folga = if larga(largura) { 1.18 } else { 1. };
        let altura = px(if larga(largura) { 30. } else if g { 36. } else { 29. });
        let cols: Vec<&Desc> = COLUNAS.iter().filter(|x| (!x.so_larga || larga(largura) && tecnico) && (!aperto || matches!(x.coluna, Cpu | Memoria))).collect();
        let lista = self.itens(cx);
        let maior: Vec<f64> = cols.iter().map(|x| lista.iter().filter_map(|i| x.coluna.valor(&i.uso)).fold(x.coluna.piso(), f64::max)).collect();
        let num = |x: &Desc| h_flex().w(px((x.largura * folga).round())).h_full().flex_shrink_0().pr(px(14.)).justify_end().items_center().whitespace_nowrap();
        let celulas = |u: &Consumo, pid: Option<u32>, calor: bool| -> Vec<Div> {
            cols.iter().zip(&maior).map(|(x, maior)| {
                let k = x.coluna;
                // O fundo só aparece em quem pesa.
                let f = if calor && !x.so_larga { (k.valor(u).unwrap_or(0.) / maior * 1.3 - 0.3).max(0.) as f32 } else { 0. };
                num(x).when(f > 0., |d| d.bg(c.calor.opacity(f * 0.48))).when(k.some(u), |d| d.text_color(c.suave)).child(if k == Pid { pid.map_or(String::new(), |p| p.to_string()) } else { k.texto(u) })
            }).collect()
        };
        let seta = |k: Coluna| (e.ordem == k).then(|| icone(if e.sobe { "chevron-up" } else { "chevron-down" }).xsmall());
        let tudo = total(lista.iter().map(|x| &x.uso));
        let processos: usize = lista.iter().map(|x| x.ids.len()).sum();
        let cabeca = h_flex().flex_shrink_0().h(px(if g { 58. } else { 50. })).pl(px(16.)).border_b_1().border_color(c.linha).text_size(px(13.)).text_color(c.suave)
            .child(v_flex().id("ordem-nome").role(Role::Button).aria_label("Ordenar por nome").tab_index(0).flex_1().min_w(px(0.)).cursor_pointer().hover(|s| s.text_color(c.tinta)).focus_visible(|s| s.underline())
                .on_click(cx.listener(|t, _, _, cx| t.ordenar(Nome, cx)))
                .child(h_flex().gap(px(6.)).items_baseline().child(div().text_size(px(16.)).text_color(c.tinta).whitespace_nowrap().child(n(processos as i64, "processo", "processos"))).child(corta(format!("· {}", n(lista.len() as i64, "programa", "programas"))).text_size(px(12.))))
                .child(h_flex().gap_1().items_center().when(e.ordem == Nome, |d| d.text_color(c.tinta)).child("Nome").children(seta(Nome))))
            .children(cols.iter().map(|x| {
                let (k, ajuda) = (x.coluna, x.ajuda);
                // O id é outro que o dos medidores: com o mesmo nome, um engole o clique do outro.
                // CPU, memória e GPU do PC inteiro são os dos medidores: a soma dos programas não conta tudo.
                let soma = match k { Pid => " ".into(), Cpu => pct(e.agora(0)), Memoria => pct(e.agora(1)), Gpu => pct(e.agora(4)), k => k.texto(&tudo) };
                num(x).id(SharedString::from(format!("ordem-{}", x.nome))).role(Role::Button).aria_label(format!("Ordenar por {}", x.nome)).tab_index(0).cursor_pointer().hover(|s| s.text_color(c.tinta)).focus_visible(|s| s.underline())
                    .tooltip(move |w, cx| Tooltip::new(ajuda).build(w, cx)).on_click(cx.listener(move |t, _, _, cx| t.ordenar(k, cx)))
                    .child(v_flex().items_end().child(div().text_size(px(16.)).text_color(c.tinta).child(soma))
                        .child(h_flex().gap_1().items_center().when(e.ordem == k, |d| d.text_color(c.tinta)).child(x.nome).children(seta(k))))
            }));
        let abre = |id: String, aberto: bool, nome: String| div().id(SharedString::from(id)).role(Role::Button).aria_label(nome).aria_expanded(aberto).tab_index(0).flex().items_center().justify_center().size(px(20.)).flex_shrink_0().ml(px(-6.)).rounded(px(4.)).cursor_pointer()
            .text_color(c.suave).hover(|s| s.text_color(c.tinta).bg(c.calmo)).focus_visible(|s| s.border_1().border_color(c.acento)).child(icone(if aberto { "chevron-down" } else { "chevron-right" }).small());
        let fileira = |x: &Item, cx: &mut Context<Self>| -> Vec<AnyElement> {
            let (atual, aberto, travou) = (e.escolhido.as_ref() == Some(&x.chave), e.abertos.contains(&x.chave), self.travou(x));
            let (chave, outra) = (x.chave.clone(), x.chave.clone());
            let mut v = vec![h_flex().id(SharedString::from(format!("prog-{}", x.chave))).role(Role::Button).aria_label(x.nome.clone()).aria_selected(atual).tab_index(0).relative().h(altura).flex_shrink_0().pl(px(16.)).items_center().cursor_pointer()
                .when(atual, |d| d.bg(c.acento.opacity(0.10)).child(div().absolute().left_0().top_0().bottom_0().w(px(3.)).bg(c.acento))).when(!atual, |d| d.hover(|s| s.bg(c.calmo.opacity(0.35)))).focus_visible(|s| s.border_1().border_color(c.acento))
                .on_click(cx.listener(move |t, _, w, cx| t.escolher_programa(Some(chave.clone()), w.viewport_size().width, cx)))
                .child(h_flex().flex_1().min_w(px(0.)).pr(px(8.)).gap(px(10.)).items_center().overflow_hidden()
                    .child(if x.partes.len() > 1 {
                        abre(format!("abre-{}", x.chave), aberto, format!("O que há dentro de {}", x.nome)).on_click(cx.listener(move |t, _, _, cx| {
                            cx.stop_propagation();
                            if !t.local.abertos.remove(&outra) { t.local.abertos.insert(outra.clone()); }
                            cx.notify();
                        })).into_any_element()
                    } else { div().w(px(14.)).flex_shrink_0().into_any_element() })
                    .child(self.logo(x, 20.)).child(corta(x.nome.clone()).flex_shrink_1())
                    .when(x.ids.len() > 1, |d| d.child(pilula(&c, x.ids.len().to_string())))
                    .when(g && sem_acento(&x.nome) != sem_acento(&x.exe), |d| { let mut exe = corta(x.exe.clone()).text_color(c.suave); exe.style().flex_shrink = Some(4.); d.child(exe) })
                    .when(travou > 2, |d| d.child(div().flex_shrink_0().px(px(9.)).rounded(px(10.)).border_1().border_color(c.ruim).text_color(c.ruim).text_size(px(12.)).line_height(px(18.)).child(format!("travou {travou}×")))))
                .children(celulas(&x.uso, (x.ids.len() == 1).then(|| x.ids[0].0), true)).into_any_element()];
            if aberto && x.partes.len() > 1 {
                v.extend(x.partes.iter().map(|p| h_flex().h(altura).flex_shrink_0().pl(px(60.)).items_center()
                    .child(h_flex().flex_1().min_w(px(0.)).gap(px(10.)).text_color(c.suave).child(corta(p.nome)).when(p.quantos > 1, |d| d.child(pilula(&c, p.quantos.to_string()))))
                    .children(celulas(&p.uso, None, false)).into_any_element()));
            }
            v
        };
        let mut corpo: Vec<AnyElement> = vec![];
        if e.ordem == Nome {
            for (grupo, nome) in GRUPOS {
                let deste: Vec<&Item> = lista.iter().copied().filter(|x| x.grupo == grupo).collect();
                if deste.is_empty() { continue; }
                let aberto = !e.fechados.contains(&grupo);
                corpo.push(h_flex().h(px(if g { 34. } else { 28. })).flex_shrink_0().pl(px(16.)).items_center().bg(c.calmo.opacity(0.28)).text_color(c.suave)
                    .child(h_flex().flex_1().min_w(px(0.)).gap(px(10.)).items_center().child(abre(format!("grupo-{nome}"), aberto, nome.into()).on_click(cx.listener(move |t, _, _, cx| {
                        if !t.local.fechados.remove(&grupo) { t.local.fechados.insert(grupo); }
                        cx.notify();
                    }))).child(div().text_color(c.tinta).child(nome)).child(pilula(&c, n(deste.iter().map(|x| x.ids.len()).sum::<usize>() as i64, "processo", "processos")).text_color(c.tinta)))
                    .children(celulas(&total(deste.iter().map(|x| &x.uso)), None, false)).into_any_element());
                if aberto { for x in deste { corpo.extend(fileira(x, cx)); } }
            }
        } else {
            for x in &lista { corpo.extend(fileira(x, cx)); }
        }
        if corpo.is_empty() {
            corpo.push(h_flex().p(px(24.)).justify_center().text_color(c.suave).child(if e.itens.is_empty() { "Lendo os programas abertos…" } else { "Nenhum programa com esse nome." }).into_any_element());
        }
        v_flex().flex_1().min_w(px(0.)).h_full().child(cabeca)
            .child(div().id("processos").role(Role::List).aria_label("Programas abertos").flex_1().min_h(px(0.)).child(v_flex().size_full().overflow_y_scrollbar().children(corpo)))
    }

    /// O ícone do próprio programa. Sem ele, uma janela em branco.
    pub fn logo(&self, x: &Item, lado: f32) -> AnyElement {
        self.logo_de(&x.exe, x.icone.as_ref(), lado)
    }
    pub fn logo_de(&self, exe: &str, icone_dele: Option<&std::sync::Arc<RenderImage>>, lado: f32) -> AnyElement {
        match icone_dele {
            _ if exe.eq_ignore_ascii_case("lince.exe") => lince(&self.cores, Situacao::Atencao, 0, lado).into_any_element(),
            Some(i) => img(ImageSource::Render(i.clone())).size(px(lado)).flex_shrink_0().into_any_element(),
            None => icone("app-window").size(px(lado)).flex_shrink_0().text_color(self.cores.suave).into_any_element(),
        }
    }

    fn ordenar(&mut self, k: Coluna, cx: &mut Context<Self>) {
        let e = &mut self.local;
        // Nome começa do A; número, do maior.
        e.sobe = if e.ordem == k { !e.sobe } else { k == Nome };
        e.ordem = k;
        cx.notify();
    }

    fn escolher_programa(&mut self, chave: Option<String>, largura: Pixels, cx: &mut Context<Self>) {
        let e = &mut self.local;
        // No meio do fechamento, o painel ainda precisa dizer como terminou.
        if e.pergunta == Pergunta::Fechando { return; }
        if chave.is_none() || e.escolhido == chave { e.voltar(largura); } else { (e.escolhido, e.problemas, e.pergunta, e.painel) = (chave, false, Pergunta::Nenhuma, Some(true)); }
        cx.notify();
    }

    pub fn abrir_painel(&mut self, largura: Pixels, cx: &mut Context<Self>) {
        let aberto = self.local.com_painel(largura);
        self.local.voltar(largura);
        self.local.painel = Some(!aberto);
        cx.notify();
    }

    // ---------- O painel ----------
    fn lado(&self, largura: Pixels, cx: &mut Context<Self>) -> Stateful<Div> {
        let (c, e) = (self.cores, &self.local);
        let (chave, nome, dentro) = match (e.problemas, &e.diagnostico, e.item()) {
            (true, Some(d), _) => ("problemas".into(), "O que está acontecendo", self.lado_problemas(d, cx)),
            (_, _, Some(x)) => (format!("p-{}", x.chave), "Programa escolhido", self.lado_programa(x, cx)),
            _ => ("pc".to_string(), "Este PC", self.lado_pc()),
        };
        div().id("lado").role(Role::Complementary).aria_label(nome).w(px(if grande(largura) { 340. } else { 300. })).h_full().flex_shrink_0().border_l_1().border_color(c.linha)
            // A chave faz cada assunto começar do topo.
            .child(div().id(SharedString::from(chave)).size_full().child(v_flex().size_full().overflow_y_scrollbar().child(dentro)))
    }

    pub fn topo_do_lado(&self, figura: AnyElement, nome: String, sub: Vec<String>, fecha: bool, cx: Option<&mut Context<Self>>) -> Div {
        let c = self.cores;
        h_flex().p(px(18.)).gap(px(14.)).items_center().child(figura)
            .child(v_flex().flex_1().min_w(px(0.)).child(titulo(nome, 19.)).children(sub.into_iter().filter(|x| !x.is_empty()).map(|x| corta(x).text_size(px(12.)).text_color(c.suave))))
            .when_some(cx.filter(|_| fecha), |d, cx| d.child(div().id("fechar-lado").role(Role::Button).aria_label("Fechar").tab_index(0).size(px(28.)).flex().flex_shrink_0().items_center().justify_center().self_start().rounded(px(6.)).cursor_pointer()
                .text_color(c.suave).hover(|s| s.bg(c.calmo).text_color(c.tinta)).focus_visible(|s| s.border_1().border_color(c.acento)).child(icone("x").small()).on_click(cx.listener(|t, _, w, cx| t.soltar(w.viewport_size().width, cx)))))
    }

    /// As peças, em uma olhada. A saúde delas está em Componentes.
    fn lado_pc(&self) -> Div {
        let (c, e) = (self.cores, &self.local);
        let (m, d) = (&e.maquina, e.diagnostico.as_deref());
        let falta = || if d.is_some() { "Não informado".to_string() } else { "Lendo…".into() };
        let saude = d.and_then(|d| d.saude.as_ref());
        let memoria = d.and_then(|d| num(&d.sinais, "memoria_gb").map(|g| format!("{g} GB{}", match d.sinais.get("memoria_padrao") { Some(Valor::Texto(p)) => format!(" {p}"), _ => String::new() })));
        let disco = saude.and_then(|s| s.discos.iter().find(|x| x.windows == Some(true)).or(s.discos.first()));
        let c_ = saude.and_then(|s| s.volumes.iter().find(|v| v.letra == 'C'));
        let itens: [(&str, Hsla, &str, String, String); 6] = [
            ("cpu", c.cpu, "Processador", m.processador.clone().unwrap_or_else(falta), if m.nucleos > 0 { n(m.nucleos as i64, "núcleo lógico", "núcleos lógicos") } else { String::new() }),
            ("memory-stick", c.mem, "Memória", memoria.unwrap_or_else(|| if m.mem_mb > 0 { tamanho(m.mem_mb) } else { falta() }), d.and_then(|d| num(&d.sinais, "encaixes_livres")).map_or(String::new(), |x| n(x, "encaixe livre", "encaixes livres"))),
            ("hard-drive", c.disco, "Armazenamento", disco.map_or_else(falta, |x| x.nome.clone()), disco.map_or(String::new(), |x| [x.ssd.map(|s| if s { "SSD".into() } else { "HD".to_string() }), x.temperatura.map(|t| format!("{t} °C"))].into_iter().flatten().collect::<Vec<_>>().join(", "))),
            ("folder", c.disco, "Espaço em C:", c_.map_or_else(falta, |v| format!("{} GB livres", v.livre_gb)), c_.map_or(String::new(), |v| format!("de {} GB", v.total_gb))),
            ("monitor", c.gpu, "Gráficos", m.video.clone().unwrap_or_else(falta), String::new()),
            ("network", c.rede, "Rede", m.rede.clone().unwrap_or_else(|| "Sem conexão".into()), String::new()),
        ];
        v_flex().pb(px(12.)).child(self.topo_do_lado(icone("monitor").size(px(28.)).flex_shrink_0().into_any_element(), "Este PC".into(), vec![m.nome.clone()], false, None))
            .children(itens.into_iter().map(|(desenho, cor, nome, valor, sub)| h_flex().px(px(18.)).py(px(9.)).gap(px(14.)).items_center()
                .child(quadro(desenho, cor))
                .child(v_flex().flex_1().min_w(px(0.)).child(div().text_size(px(12.)).text_color(c.suave).child(nome)).child(valor).when(!sub.is_empty(), |d| d.child(div().text_size(px(12.)).text_color(c.suave).child(sub))))))
    }

    fn lado_problemas(&self, d: &Diagnostico, cx: &mut Context<Self>) -> Div {
        let c = self.cores;
        let s = situacao(&d.problemas, MINIMO);
        v_flex().child(self.topo_do_lado(lince(&c, s, 0, 40.).into_any_element(), "O que está acontecendo".into(), vec![], true, Some(cx)))
            .children(d.problemas.iter().map(|p| self.problema(p, true, cx)))
    }

    /// Um problema explicado, com os passos do conserto.
    pub fn problema(&self, p: &Problema, com_titulo: bool, cx: &mut Context<Self>) -> Div {
        let c = self.cores;
        let s = if p.nivel == Nivel::Problema { Situacao::Problema } else { Situacao::Atencao };
        let passos = solucoes(p, &self.local.itens);
        let sem_passos = passos.is_empty();
        let com_recado = passos.iter().any(|x| matches!(x.botao, Some((_, Faz::CopiarRecado))));
        let id = format!("{}-{}", p.regra, p.alvo);
        let outro = p.clone();
        v_flex().px(px(18.)).py(px(14.)).gap(px(10.)).border_t_1().border_color(c.linha)
            .child(h_flex().items_start().child(sinal(&c, s).pt(px(5.))).child(titulo(p.titulo.clone(), 16.).flex_1().min_w(px(0.))).when(!com_titulo, |d| d.text_color(c.ruim)))
            .child(div().child(p.simples.clone()))
            .when(!passos.is_empty(), |v| v.child(v_flex().gap(px(12.)).child(titulo("Como resolver", 15.)).children(passos.into_iter().enumerate().map(|(i, x)| self.passo(p, &id, i, x, cx)))))
            .when(sem_passos, |v| v.children(p.faca.clone().map(|f| v_flex().gap(px(4.)).child(titulo("O que fazer", 15.)).child(f))))
            .when(!com_recado, |v| v.child(h_flex().child(botao(&c, SharedString::from(format!("recado-{id}")), "Copiar recado para o técnico", false).on_click(cx.listener(move |t, _, _, cx| t.copiar_recado(&outro, cx))))))
            .child(self.detalhes(format!("tec-{id}"), &p.titulo, || v_flex().gap(px(6.)).text_size(px(13.)).child(format!("{}{}", confianca(p.confianca), p.porque))
                .children(p.passos.iter().enumerate().map(|(i, x)| h_flex().items_start().gap_2().child(format!("{}.", i + 1)).child(div().flex_1().min_w(px(0.)).child(x.clone())))), cx))
    }

    fn passo(&self, p: &Problema, id: &str, i: usize, x: Passo, cx: &mut Context<Self>) -> Div {
        let c = self.cores;
        let p = p.clone();
        h_flex().gap(px(10.)).items_center()
            .child(div().w(px(10.)).flex_shrink_0().self_start().text_size(px(12.)).line_height(px(22.)).text_color(c.suave).child(format!("{}", i + 1)))
            .child(v_flex().flex_1().min_w(px(0.)).child(x.titulo).child(div().text_size(px(12.)).text_color(c.suave).child(x.porque)))
            .children(x.botao.map(|(texto, faz)| botao(&c, SharedString::from(format!("passo-{id}-{i}")), texto, i == 0).h(px(30.)).px(px(12.)).text_size(px(13.)).on_click(cx.listener(move |t, _, w, cx| match &faz {
                Faz::Fechar(chave) => {
                    t.ver_parte(Parte::Processos, cx);
                    t.escolher_programa(None, w.viewport_size().width, cx);
                    t.escolher_programa(Some(chave.clone()), w.viewport_size().width, cx);
                    t.local.pergunta = Pergunta::Fechar;
                }
                Faz::Configuracoes(tela) => if t.nucleo.exemplo { t.dizer("Nos dados de exemplo, nada é aberto.", cx) } else if !abrir_configuracoes(tela) { t.dizer("Não consegui abrir as Configurações do Windows.", cx) },
                Faz::Inicializacao => { t.limpar_busca(w, cx); t.ver_parte(Parte::Inicializacao, cx) }
                Faz::CopiarRecado => t.copiar_recado(&p, cx),
            }))))
    }

    fn copiar_recado(&mut self, p: &Problema, cx: &mut Context<Self>) {
        let fazer = if p.passos.is_empty() { String::new() } else { format!(" O que fazer: {}", p.passos.join(" ")) };
        cx.write_to_clipboard(ClipboardItem::new_string(format!("PC {}: {}. {} {}{}{fazer}", self.local.maquina.nome, p.titulo, p.simples, confianca(p.confianca), p.porque)));
        self.dizer("Recado copiado. Agora cole no WhatsApp ou no e-mail do técnico.", cx);
    }

    fn lado_programa(&self, x: &Item, cx: &mut Context<Self>) -> Div {
        let (c, e) = (self.cores, &self.local);
        let vazio = VecDeque::new();
        let antes = e.por_item.get(&x.chave).unwrap_or(&vazio);
        let mini = |nome: &'static str, id: &'static str, cor: Hsla, valor: String, l: Vec<f64>, piso: f64| {
            let teto = l.iter().fold(piso, |a, b| a.max(*b)) * 1.15;
            v_flex().flex_1().min_w(px(0.)).rounded(px(6.)).border_1().border_color(c.linha).overflow_hidden().child(v_flex().px(px(12.)).pt(px(8.)).child(div().text_size(px(12.)).text_color(c.suave).child(nome)).child(div().text_size(px(20.)).font_weight(FontWeight::LIGHT).child(valor)))
                .child(div().h(px(34.)).w_full().when(l.len() > 1, |d| d.child(curva(id, l, teto, PONTOS, cor))))
        };
        let problema = e.diagnostico.as_ref().and_then(|d| d.problemas.iter().find(|p| p.regra.starts_with("programa-") && p.alvo == x.nome_nas_falhas));
        let tecnico = self.nucleo.central.is_some();
        let mut fatos = vec![("Aberto", x.aberto().map_or("Não medido".into(), |t| hora(t, agora(), fuso())))];
        if tecnico {
            fatos.extend([(if x.ids.len() == 1 { "PID" } else { "Processos" }, if x.ids.len() == 1 { x.ids[0].0.to_string() } else { x.ids.len().to_string() }), ("Threads", x.uso.threads.to_string()), ("Identificadores", x.uso.identificadores.to_string())]);
        }
        let nome = x.nome.clone();
        let acoes = v_flex().px(px(18.)).py(px(14.)).gap(px(12.)).border_t_1().border_color(c.linha);
        let cancela = |cx: &mut Context<Self>| botao(&c, "nao", "Cancelar", false).on_click(cx.listener(|t, _, _, cx| { t.local.pergunta = Pergunta::Nenhuma; cx.notify(); }));
        let acoes = match (x.deixe_aberto(), e.pergunta) {
            (Some(porque), _) => acoes.child(div().text_color(c.suave).child(porque)),
            (_, Pergunta::Nenhuma) => acoes.child(botao(&c, "fechar", format!("Fechar {nome}"), true).w_full().overflow_hidden().on_click(cx.listener(|t, _, _, cx| { t.local.pergunta = Pergunta::Fechar; cx.notify(); }))),
            (_, Pergunta::Fechar) => acoes.child(format!("Fechar {nome}? Salve antes o que estiver fazendo nele. Depois você pode abrir de novo."))
                .child(h_flex().gap(px(8.)).child(botao(&c, "sim", "Fechar", true).flex_1().on_click(cx.listener(|t, _, _, cx| t.fechar_programa(false, cx)))).child(cancela(cx))),
            (_, Pergunta::Fechando) => acoes.child(div().text_color(c.suave).child(format!("Fechando {nome}…"))),
            (_, Pergunta::Insistir) => acoes.child(format!("{nome} continua aberto. Ele pode estar salvando ou perguntando algo, como salvar um arquivo."))
                .child(h_flex().flex_wrap().gap(px(8.)).child(botao(&c, "forcar", "Fechar sem salvar", false).on_click(cx.listener(|t, _, _, cx| t.fechar_programa(true, cx)))).child(cancela(cx))),
        };
        v_flex().child(self.topo_do_lado(self.logo(x, 32.), x.nome.clone(), vec![x.exe.clone(), x.editora.clone().unwrap_or_else(|| "Editora não informada".into())], true, Some(cx)))
            .child(h_flex().px(px(18.)).pb(px(14.)).gap(px(10.))
                .child(mini("CPU", "mini-cpu", c.cpu, Cpu.texto(&x.uso), antes.iter().map(|v| v.0).collect(), 10.)).child(mini("Memória", "mini-mem", c.mem, Memoria.texto(&x.uso), antes.iter().map(|v| v.1).collect(), 50.)))
            .child(acoes)
            .children(problema.map(|p| self.problema(p, false, cx)))
            .child(v_flex().px(px(18.)).py(px(14.)).gap(px(8.)).border_t_1().border_color(c.linha).text_size(px(13.)).children(fatos.into_iter().map(|(a, b)| h_flex().justify_between().child(div().text_color(c.suave).child(a)).child(b))))
    }

    fn fechar_programa(&mut self, forcar: bool, cx: &mut Context<Self>) {
        let Some(x) = self.local.item() else { return };
        if x.deixe_aberto().is_some() { return; }
        let (chave, nome, mb, ids, exemplo) = (x.chave.clone(), x.nome.clone(), x.uso.mem_mb.round() as u32, x.ids.clone(), self.nucleo.exemplo);
        self.local.pergunta = Pergunta::Fechando;
        cx.notify();
        // Demora alguns segundos: fora da linha da janela, para ela não congelar.
        let fecha = cx.background_executor().spawn(async move { if exemplo { Fechou::Sim } else { fechar(&ids, forcar) } });
        cx.spawn(async move |this, cx| {
            let r = fecha.await;
            let _ = this.update(cx, |t, cx| {
                t.local.pergunta = Pergunta::Nenhuma;
                match r {
                    Fechou::Sim => {
                        t.local.itens.retain(|x| x.chave != chave);
                        t.local.escolhido = None;
                        t.dizer(format!("{nome} fechado. Liberou {} de memória. Pode abrir de novo quando quiser.", tamanho(mb)), cx);
                    }
                    Fechou::Esperando => t.local.pergunta = Pergunta::Insistir,
                    Fechou::Negado => t.dizer(format!("O Windows não deixou fechar tudo de {nome}. Ele pode ter sido aberto como administrador."), cx),
                }
                cx.notify();
            });
        }).detach();
    }

    /// Uma frase no pé da janela, que some sozinha.
    pub fn dizer(&mut self, texto: impl Into<String>, cx: &mut Context<Self>) {
        self.frase.0 += 1;
        self.frase.1 = texto.into();
        let vez = self.frase.0;
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(Duration::from_secs(6)).await;
            let _ = this.update(cx, |t, cx| if t.frase.0 == vez { t.frase.1.clear(); cx.notify(); });
        }).detach();
        cx.notify();
    }

    pub fn rodape_do_pc(&self, base: Div, cx: &mut Context<Self>) -> Div {
        let (c, e) = (self.cores, &self.local);
        let fato = |nome: &'static str, valor: String| h_flex().gap_1().child(nome).child(div().text_color(c.tinta).child(valor));
        let m = &e.maquina;
        let base = base.when(m.desde > 0, |d| d.child(fato("Tempo de atividade", duracao(agora() - m.desde))))
            .when_some(e.agora(1).filter(|_| m.mem_mb > 0), |d, v| d.child(fato("Memória disponível", format!("{} GB", virgula(m.mem_mb as f64 / 1024. * (1. - v / 100.))))));
        let Some(d) = &e.diagnostico else { return base.child("Procurando problemas…") };
        let (s, q) = (situacao(&d.problemas, d.minutos_medidos), d.problemas.len());
        if q == 0 {
            // Os problemas contam a semana. O aperto de agora também precisa aparecer.
            let cheios: Vec<&str> = [(1, "memória"), (2, "disco"), (0, "CPU")].into_iter().filter(|(i, _)| e.recente(*i).is_some_and(|v| v > 90)).map(|x| x.1).collect();
            let (s, texto) = if !cheios.is_empty() { (Situacao::Atencao, format!("No limite agora: {}", cheios.join(", "))) } else if s == Situacao::Juntando { (s, "Nenhum problema até aqui, ainda medindo".into()) } else { (s, "Seu PC está bem".into()) };
            return base.child(h_flex().items_center().child(sinal(&c, s)).child(texto));
        }
        base.child(h_flex().id("ver-problemas").role(Role::Button).aria_label("Ver os problemas").tab_index(0).items_center().cursor_pointer().hover(|s| s.underline()).focus_visible(|s| s.underline())
            .child(sinal(&c, s)).child(div().font_weight(FontWeight::SEMIBOLD).child(n(q as i64, "problema", "problemas"))).on_click(cx.listener(|t, _, w, cx| t.ver_problemas(w, cx))))
    }
}

pub fn pct(v: Option<f64>) -> String {
    v.map_or("–".into(), |v| format!("{v:.0}%"))
}
pub fn duracao(s: i64) -> String {
    match s { ..3600 => format!("{} min", s / 60), ..172_800 => format!("{} h", s / 3600), _ => format!("{} dias", s / 86400) }
}
