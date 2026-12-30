// Telas do Destoa. Todo texto que vem de um PC entra por textContent, nunca como HTML.
const chamar = window.__TAURI__.core.invoke;
const tela = document.getElementById('tela');
const ATUALIZAR = 30_000;
const MINIMO = 60; // minutos medidos para falar em "% do tempo", igual a sinais.rs
const SEM_ENVIAR = 30 * 60; // o agente envia a cada minuto e, depois de uma falha, a cada 5

function el(tag, props, ...filhos) {
  const [nome, ...classes] = tag.split('.');
  const e = document.createElement(nome);
  e.classList.add(...classes);
  for (const [k, v] of Object.entries(props ?? {})) {
    if (k in e) e[k] = v; else e.setAttribute(k, v);
  }
  e.append(...filhos.flat().filter(f => f != null && f !== false));
  return e;
}
const n = (x, um, varios) => `${x} ${x === 1 ? um : varios}`;
const mede = (v, f) => (v == null ? 'não medido' : f(v));

function ha(segundos) {
  if (segundos < 90) return 'agora';
  if (segundos < 3600) return `há ${Math.round(segundos / 60)} min`;
  if (segundos < 48 * 3600) return `há ${Math.round(segundos / 3600)} h`;
  return `há ${Math.round(segundos / 86400)} dias`;
}
const data = new Intl.DateTimeFormat('pt-BR', { day: '2-digit', month: '2-digit', hour: '2-digit', minute: '2-digit' });
const diaCurto = new Intl.DateTimeFormat('pt-BR', { weekday: 'short', day: '2-digit' });

/** Classe e nome do estado de um PC. */
function situacao(pc, problemas, minutos) {
  if (problemas.length) return problemas[0].nivel === 'problema' ? ['problema', 'Problema'] : ['atencao', 'Atenção'];
  return minutos < MINIMO ? ['juntando', 'Ainda juntando dados'] : ['bom', 'Tudo certo'];
}
const sinal = () => el('i.sinal', { ariaHidden: 'true' });
const parado = (agora, pc) => agora - pc.visto > SEM_ENVIAR;

// ---------- PCs ----------
const svgNo = (nome, atributos, ...filhos) => {
  const e = document.createElementNS('http://www.w3.org/2000/svg', nome);
  for (const [k, v] of Object.entries(atributos)) e.setAttribute(k, v);
  e.append(...filhos);
  return e;
};
const semAcento = x => x.normalize('NFD').replace(/\p{M}/gu, '').toLowerCase();
const busca = document.getElementById('busca');

async function pcs(e, id) {
  if (!e.pcs.length) {
    const espera = e.aguardando.length;
    return [el('div.folha', {},
      el('h1', {}, espera ? 'Falta aprovar o primeiro PC' : 'Nenhum PC ainda'),
      el('p', {}, espera
        ? `${n(espera, 'PC já pediu', 'PCs já pediram')} para entrar. Confira o código e aprove.`
        : 'Instale o agente em um PC e ele aparece aqui para você aprovar.'),
      el('p', {}, el('a', { href: '#/adicionar' }, espera ? 'Ver quem está esperando' : 'Adicionar um PC')))];
  }
  const painel = id ? await umPc(id) : plano(e.pcs);
  return [medidores(e), el(`div.dividido${id ? '.escolhido' : ''}`, {}, tabela(e, id),
    el('aside.painel', { id: 'painel', tabIndex: 0, ariaLabel: id ? 'PC escolhido' : 'Plano de ação' }, painel.flat().filter(Boolean)))];
}

/** O conjunto dos PCs: média de agora e a curva de 7 dias. */
function medidores(e) {
  const nivel = x => e.pcs.filter(p => p.problemas[0]?.nivel === x).length;
  const enviando = e.pcs.filter(p => !parado(e.agora, p) && p.ultimo);
  const cartao = (classe, nome, canto, valor, unidade, nota, grafico) => el(`div.${classe}`, {},
    el('p.rotulo', {}, el('span', {}, nome), el('span', {}, canto)), grafico,
    el('p.valor', {}, valor, ' ', el('small', {}, unidade)), el('p.nota', {}, nota));
  const uso = (classe, nome, campo, i) => {
    const agora = enviando.map(p => p.ultimo[campo]).filter(v => v != null);
    const cheios = agora.filter(v => v > 90).length;
    return cartao(classe, nome, '7 dias', media(agora) ?? '–', agora.length ? '%' : '',
      agora.length ? `média · ${cheios ? `${cheios} acima de 90%` : 'nenhum no limite'}` : 'sem medição agora',
      curva(Array.from({ length: 168 }, (_, h) => media(e.pcs.map(p => p.faixa[h][i]).filter(v => v != null)))));
  };
  const porDia = Array(7).fill(0);
  for (const p of e.pcs) for (const f of p.falhas) porDia[Math.min(6, Math.floor((f - e.comeco) / 86400))]++;
  const parados = e.pcs.filter(p => parado(e.agora, p)).length;
  return el('section.medidores', { ariaLabel: 'Resumo dos PCs' },
    cartao(nivel('problema') ? 'grave' : 'geral', 'Com problema', '', nivel('problema'), `de ${n(e.pcs.length, 'PC', 'PCs')}`,
      [nivel('atencao') && `${nivel('atencao')} em atenção`, parados && `${parados} sem enviar`].filter(Boolean).join(' · ') || 'nenhum em atenção'),
    uso('mem', 'Memória', 'mem', 0), uso('disco', 'Disco', 'disco', 1), uso('cpu', 'Processador', 'cpu', 2),
    cartao('geral', 'Falhas', '7 dias', porDia.reduce((a, b) => a + b), '', `${porDia[6]} hoje`, barras(porDia)));
}

/** Só as horas medidas, em sequência: noites e fins de semana desligados não picotam a curva. */
function curva(todas) {
  const valores = todas.filter(v => v != null);
  if (valores.length < 2) return null;
  const y = v => 40 - v * 0.38;
  const fim = valores.length - 1, linha = valores.map((v, x) => `${x} ${y(v)}`).join('L');
  return svgNo('svg', { viewBox: `0 0 ${fim} 40`, preserveAspectRatio: 'none', 'aria-hidden': 'true' }, svgNo('path', { class: 'area', d: `M0 40L${linha}L${fim} 40Z` }), svgNo('path', { class: 'linha', d: `M${linha}` }));
}
function barras(v) {
  const maior = Math.max(1, ...v);
  return svgNo('svg', { viewBox: '0 0 70 40', preserveAspectRatio: 'none', 'aria-hidden': 'true' },
    ...v.map((x, i) => svgNo('rect', { x: i * 10 + 2, width: 6, y: 40 - 36 * x / maior, height: 36 * x / maior })));
}

const media = v => (v.length ? Math.round(v.reduce((a, b) => a + b, 0) / v.length) : null);
const COLUNAS = [['mem', 'Memória'], ['disco', 'Disco'], ['cpu', 'Processador']];

function tabela(e, id) {
  const procura = semAcento(busca.value.trim());
  const achados = e.pcs.filter(p => semAcento([p.nome, ...p.problemas.map(x => x.titulo)].join(' ')).includes(procura));
  const grupo = p => situacao(p, p.problemas, p.minutos_medidos)[0];
  const grupos = [['problema', 'Com problema'], ['atencao', 'Pedem atenção'], ['juntando', 'Ainda juntando dados'], ['bom', 'Sem problemas']]
    .map(([classe, nome]) => [classe, nome, achados.filter(p => grupo(p) === classe)]).filter(g => g[2].length);
  const valor = (p, campo) => (parado(e.agora, p) ? null : p.ultimo?.[campo]);
  const uso = (campo, v) => el(`td.num.col-${campo}${v > 90 ? '.cheio' : v >= 70 ? '.alto' : ''}`, {}, v == null ? '–' : `${v}%`);
  const linha = (p, classe) => el(`tr.${classe}${p.id === id ? '.atual' : ''}`, {},
    el('th', { scope: 'row' }, sinal(), el('a', { href: `#/pc/${p.id}`, id: `pc-${p.id}`, ariaCurrent: p.id === id ? 'true' : null }, p.nome)),
    el('td.oque', { title: p.problemas.map(x => x.titulo).join(' · ') }, p.problemas.map(x => x.titulo).join(' · ') || (classe === 'juntando' ? `${n(p.minutos_medidos, 'minuto medido', 'minutos medidos')} de ${MINIMO}` : 'Tudo certo')),
    COLUNAS.map(([c]) => uso(c, valor(p, c))),
    el(`td.num.col-falhas${p.falhas.length ? '' : '.zero'}`, {}, p.falhas.length),
    el(`td.num.col-contato.visto${parado(e.agora, p) ? '.parado' : ''}`, {}, ha(e.agora - p.visto)));
  const t = el('table', {},
    el('thead', {}, el('tr', {}, el('th', { scope: 'col' }, 'PC'), el('th', { scope: 'col' }, 'O que está acontecendo'),
      COLUNAS.map(([c, nome]) => el(`th.num.col-${c}`, { scope: 'col' }, nome)), el('th.num.col-falhas', { scope: 'col' }, 'Falhas'), el('th.num.col-contato', { scope: 'col' }, 'Contato'))),
    grupos.map(([classe, nome, lista]) => el('tbody', {},
      el(`tr.grupo.${classe}`, {}, el('th', { scope: 'rowgroup', colSpan: 2 }, nome, el('span.pilula', {}, n(lista.length, 'PC', 'PCs'))),
        COLUNAS.map(([c]) => { const m = media(lista.map(p => valor(p, c)).filter(v => v != null)); return el(`td.num.col-${c}`, {}, m == null ? '–' : `${m}%`); }),
        el('td.num.col-falhas', {}, lista.reduce((a, p) => a + p.falhas.length, 0)), el('td.col-contato')),
      lista.map(p => linha(p, classe)))));
  t.addEventListener('click', ev => ev.target.closest('tr')?.querySelector('a')?.click());
  t.addEventListener('keydown', ev => {
    const passo = { ArrowDown: 1, ArrowUp: -1 }[ev.key];
    if (!passo || ev.target.tagName !== 'A') return;
    ev.preventDefault();
    const links = [...t.querySelectorAll('a')], proximo = links[links.indexOf(ev.target) + passo];
    if (proximo) { proximo.focus(); proximo.click(); }
  });
  return el('section.lista', {},
    el('h1', {}, n(achados.length, 'PC', 'PCs'), procura && el('small', {}, ` com “${busca.value.trim()}”, de ${e.pcs.length}`)),
    el('div.rolagem', { id: 'lista', tabIndex: 0, role: 'region', ariaLabel: 'Lista de PCs' },
      achados.length ? t : el('p.vazio', {}, 'Nenhum PC com esse nome ou problema. ', el('button', { id: 'limpar', onclick: () => { busca.value = ''; desenhar(); } }, 'Limpar busca'))));
}

/** O painel sem nenhum PC escolhido. */
function plano(todos) {
  const ruins = todos.filter(p => p.problemas.length);
  if (!ruins.length) return [el('h2', {}, 'Nada para resolver'), el('p.calmo', {}, 'Escolha um PC na lista para ver a saúde dele.')];
  const partes = [['hoje', 'Fazer hoje'], ['sem_gastar', 'Resolver sem gastar'], ['comprar', 'Vale comprar']].map(([quando, titulo]) => {
    const acoes = new Map();
    for (const pc of ruins) for (const p of pc.problemas) {
      if (p.quando === quando && p.acao) acoes.set(p.acao, (acoes.get(p.acao) ?? new Map()).set(pc.id, pc.nome));
    }
    const itens = [...acoes].sort((a, b) => b[1].size - a[1].size);
    return itens.length > 0 && el(`section.plano.${quando}`, {}, el('h3', {}, titulo),
      el('ul', {}, itens.map(([a, quem]) => el('li', {}, el('strong', {}, a), el('span', {}, [...quem].flatMap(([id, nome], i) => [i ? ', ' : '', el('a', { href: `#/pc/${id}` }, nome)]))))));
  });
  return [el('h2', {}, 'Plano de ação'), el('p.calmo', {}, 'Escolha um PC na lista para ver a causa e o conserto.'), partes];
}

// ---------- PC ----------
const CONFIANCA = { confirmado: 'Confirmado pelo Windows.', provavel: 'Causa provável.', sem_causa_clara: 'Sem causa clara.' };
let todasAsFalhas = false;

async function umPc(id) {
  const d = await chamar('pc', { id });
  const topo = nome => el('div.topo', {}, el('h2', {}, nome), el('a.icone', { href: '#/', ariaLabel: 'Fechar e ver o plano de ação' }, '\uE711'));
  if (!d) return [topo('Este PC não está mais na lista'), el('p', {}, 'Ele foi removido.')];
  const { pc, agora, comeco, diagnostico: { problemas, linha_do_tempo: falhas, minutos_medidos: minutos, sinais: s, saude, faixa, ultimo } } = d;
  const [classe, nome] = situacao(pc, problemas, minutos);
  return [
    topo(pc.nome),
    el(`p.situacao.${classe}`, {}, sinal(), el('b', {}, nome), el('span.calmo', {}, parado(agora, pc) ? `sem enviar ${ha(agora - pc.visto)}` : `último contato ${ha(agora - pc.visto)}`)),
    parado(agora, pc) && el('p.calmo', {}, 'O PC pode estar desligado ou fora da rede. O que ele medir enquanto isso chega quando voltar, até 14 dias.'),
    minutos < MINIMO && el('p.calmo', {}, `${n(minutos, 'minuto medido', 'minutos medidos')} nos últimos 7 dias. Com 1 hora já dá para apontar falta de memória, disco ou processador no limite.`),
    el('h3.parte', {}, 'O que está acontecendo'),
    problemas.length ? problemas.map(causa) : el('p.vazio', {}, minutos < MINIMO ? 'Nada encontrado até agora.' : 'Nenhum problema em 7 dias.'),
    el('h3.parte', {}, 'Componentes'),
    componentes(s, saude, ultimo),
    el('h3.parte', {}, 'Últimos 7 dias'),
    semana(faixa, falhas, comeco),
    el('h3.parte', {}, 'Falhas em 30 dias'),
    linhaDoTempo(falhas),
    el('p.fim', {}, el('button.perigo', { id: 'remover', onclick: () => remover(pc) }, 'Remover este PC')),
  ];
}

function causa(p) {
  const chave = `tec-${p.regra}-${p.alvo}`;
  return el(`article.causa.${p.nivel}`, {},
    el('div.camada', {},
      el('div', {}, el('h4', {}, p.titulo), el('p', {}, p.simples)),
      p.faca && el('div', {}, el('b', {}, 'O que fazer'), el('p', {}, p.faca))),
    detalhes(chave, ['Detalhes técnicos', el('span.so-leitor', {}, ` de ${p.titulo}`)],
      el('div.tecnico', {}, el('p', {}, el('span.confianca', {}, CONFIANCA[p.confianca]), ' ', p.porque),
        p.passos.length > 0 && el('ol', {}, p.passos.map(x => el('li', {}, x))))));
}

// Desenhos da fonte de ícones do próprio Windows.
const ICONES = { Disco: '\uEDA2', Uso: '\uE9D9', Espaço: '\uE8B7', Memória: '\uE964', Processador: '\uE950', Bateria: '\uE83F', Vídeo: '\uE7F4', Peças: '\uE90F', Energia: '\uE945', Medição: '\uE916' };
function componentes(s, saude, ultimo) {
  const pct = (v, onde) => (v == null ? 'uso ainda sem 1 hora medida' : `${onde} acima de 90% em ${v}% do tempo`);
  const vezes = v => mede(v, x => (x ? `${n(x, 'vez', 'vezes')} em 7 dias` : 'nenhuma vez em 7 dias'));
  const linhas = [];
  for (const d of saude?.discos ?? []) {
    linhas.push([`Disco${d.windows ? ' do Windows' : ''}`, [
      d.nome, d.ssd == null ? 'tipo não medido' : d.ssd ? 'SSD' : 'HD',
      d.situacao ? { saudavel: 'saudável', alerta: 'em alerta', falha: 'com falha' }[d.situacao] : 'saúde não medida',
      d.desgaste == null ? 'desgaste não medido' : `${d.desgaste}% de desgaste`,
      d.temperatura == null ? 'temperatura não medida' : `${d.temperatura} °C`]]);
  }
  if (!saude?.discos.length) linhas.push(['Disco', ['não medido']]);
  linhas.push(['Uso do disco', [pct(s.disco_ocupado_pct, 'ocupado'), `erros de leitura: ${mede(s.erros_disco, x => (x ? `${x} em 7 dias` : 'nenhum em 7 dias'))}`]]);
  for (const v of saude?.volumes ?? []) linhas.push([`Espaço em ${v.letra}:`, [`${v.livre_gb} GB livres de ${v.total_gb} GB`]]);
  linhas.push(['Memória', [
    s.memoria_gb == null ? 'tamanho não medido' : `${s.memoria_gb} GB${s.memoria_padrao ? ` ${s.memoria_padrao}` : ''}`,
    s.encaixes_livres == null ? 'encaixes não medidos' : n(s.encaixes_livres, 'encaixe livre', 'encaixes livres'),
    pct(s.memoria_cheia_pct, 'uso'), `esgotou: ${vezes(s.memoria_esgotada)}`]]);
  linhas.push(['Processador', [pct(s.processador_alto_pct, 'uso')]]);
  linhas.push(['Bateria', [s.bateria_pct != null ? `guarda ${s.bateria_pct}% da carga de fábrica` : s.tem_bateria ? 'capacidade não medida' : 'não informada: PC de mesa ou não medida']]);
  linhas.push(['Vídeo', [`falhou e voltou: ${vezes(s.video_reiniciou)}`]]);
  linhas.push(['Peças internas', [`erros graves: ${mede(s.erros_hardware, x => (x ? `${x} em 7 dias` : 'nenhum em 7 dias'))}`, `telas azuis: ${vezes(s.telas_azuis)}`]]);
  linhas.push(['Energia', [`apagou sem desligar: ${vezes(s.quedas_sem_botao == null ? null : s.quedas_sem_botao + s.quedas_com_botao)}`]]);
  if (ultimo) linhas.push([`Medição de ${data.format(ultimo.t * 1000)}`, [['memória', ultimo.mem], ['disco', ultimo.disco], ['processador', ultimo.cpu]].map(([k, v]) => `${k}: ${mede(v, x => `${x}%`)}`)]);
  return el('dl.pecas', {}, linhas.map(([k, [principal, ...resto]]) => el('div', {}, el('dt', {}, el('span.icone', { ariaHidden: 'true' }, ICONES[k.split(' ')[0]]), k),
    el('dd', {}, principal), resto.length > 0 && el('dd.calmo', {}, resto.join(' · ')))));
}

function semana(faixa, falhas, comeco) {
  const svg = document.createElementNS('http://www.w3.org/2000/svg', 'svg');
  const ret = (classe, x, y, w, h) => {
    const r = document.createElementNS(svg.namespaceURI, 'rect');
    for (const [k, v] of Object.entries({ class: classe, x, y, width: w, height: h })) r.setAttribute(k, v);
    svg.append(r);
  };
  svg.setAttribute('viewBox', '0 0 168 57');
  svg.setAttribute('preserveAspectRatio', 'none');
  svg.setAttribute('role', 'img');
  const cheias = faixa.filter(h => h[0] > 90).length;
  faixa.forEach((hora, x) => hora.forEach((v, i) => {
    if (v != null) ret(v > 90 ? 'c' : v >= 70 ? 'b' : 'a', x, 9 + i * 16, 1.05, 14);
  }));
  const daSemana = falhas.filter(f => f.t >= comeco);
  for (const f of daSemana) ret('t', (f.t - comeco) / 3600, 0, .9, 7);
  svg.setAttribute('aria-label', `Uso por hora em 7 dias: memória acima de 90% em ${n(cheias, 'hora', 'horas')}, ${n(daSemana.length, 'falha', 'falhas')}.`);
  const chave = (c, t) => el('span', {}, el(`i.${c}`), t);
  return el('div.semana', {},
    el('div.legenda', {}, chave('a', 'folgado'), chave('b', '70 a 90%'), chave('c', 'acima de 90%'), chave('t', 'falha'), el('span', {}, 'em branco: desligado ou sem medição')),
    el('div.grade', {},
      el('div.dias', {}, Array.from({ length: 7 }, (_, i) => el('span', {}, diaCurto.format((comeco + i * 86400) * 1000).replace('., ', ' ')))),
      el('div.recursos', { ariaHidden: 'true' }, ['Memória', 'Disco', 'Processador'].map(x => el('span', {}, x))), svg));
}

function linhaDoTempo(falhas) {
  if (!falhas.length) return el('p.vazio', {}, 'Nenhuma falha registrada pelo Windows.');
  const quantas = todasAsFalhas ? falhas.length : 5;
  return el('div', {},
    el('ol.falhas', {}, falhas.slice(0, quantas).map((f, i) => el('li', {},
      el('time', { dateTime: new Date(f.t * 1000).toISOString() }, data.format(f.t * 1000), f.aproximado && el('small', {}, 'horário aproximado')),
      el('div', {}, el('h4', {}, f.explicacao.titulo), el('p', {}, f.explicacao.simples),
        detalhes(`falha-${f.t}-${i}`, ['Detalhes técnicos', el('span.so-leitor', {}, ` de ${f.explicacao.titulo}`)], el('p', {}, el('b', {}, CONFIANCA[f.explicacao.confianca]), ' ', f.explicacao.porque)))))),
    falhas.length > quantas && el('button.mais', { id: 'mais', onclick: () => { todasAsFalhas = true; desenhar(); } }, `Mostrar as ${falhas.length} falhas`));
}

async function remover(pc) {
  if (await confirmar(`Remover ${pc.nome}?`, 'Tudo o que ele já enviou será apagado. Se o agente continuar instalado, o PC volta a pedir aprovação.', 'Remover')) {
    await chamar('remover', { id: pc.id });
    location.hash = '#/';
  }
}

function confirmar(titulo, texto, sim) {
  const d = document.getElementById('confirmar');
  document.getElementById('confirmar-titulo').textContent = titulo;
  document.getElementById('confirmar-texto').textContent = texto;
  document.getElementById('confirmar-sim').textContent = sim;
  d.returnValue = '';
  d.showModal();
  return new Promise(r => d.addEventListener('close', () => r(d.returnValue === 'sim'), { once: true }));
}

// ---------- Adicionar ----------
async function adicionar(e) {
  const comando = await chamar('convite');
  const falhaDoArquivo = el('p', { role: 'alert' });
  const mostrarAgente = () => chamar('mostrar_agente').catch(erro => { falhaDoArquivo.textContent = String(erro); });
  return [el('div.folha', {},
    el('h1', {}, 'Adicionar um PC'),
    e.aguardando.length > 0 && el('h2', {}, 'Esperando sua aprovação'),
    e.aguardando.length > 0 && el('ul.espera.papel', {}, e.aguardando.map(p => el('li', {},
      el('div', {}, el('p.nome', {}, p.nome), el('p.calmo', {}, 'Código ', el('span.codigo', {}, p.codigo), `, último contato ${ha(e.agora - p.visto)}`)),
      el('button.principal', { id: `aprovar-${p.id}`, onclick: () => aprovar(p) }, 'Aprovar', el('span.so-leitor', {}, ` ${p.nome}`)),
      el('button', { id: `recusar-${p.id}`, onclick: () => recusar(p) }, 'Tirar da lista', el('span.so-leitor', {}, `: ${p.nome}`))))),
    e.aguardando.length > 0 && el('p.calmo.nota', {}, 'Aprove só se o código for o mesmo que apareceu na instalação. Antes disso, nenhuma medição é enviada.'),
    el('h2', {}, 'Instalar o agente'),
    el('ol.passos.papel', {},
      el('li', {}, el('div', {}, 'No PC que você quer acompanhar, copie o arquivo ', el('span.codigo', {}, 'destoa-agente.exe'), ' para uma pasta.', el('div', {}, el('button', { id: 'arquivo', onclick: mostrarAgente }, 'Mostrar o arquivo')), falhaDoArquivo)),
      el('li', {}, el('div', {}, 'Abra o Terminal como administrador nessa pasta e cole este comando:',
        el('div.comando', {}, el('code', {}, comando), el('button', { id: 'copiar', onclick: ev => copiar(ev.currentTarget, comando) }, 'Copiar')))),
      el('li', {}, el('div', {}, 'O PC mostra um código e aparece nesta tela em até 1 minuto. Confira e aprove.'))),
    el('p.calmo.nota', {}, 'As pessoas que usam o PC devem saber que o agente está lá. Ele não coleta sites, títulos de janelas, arquivos, teclas nem a tela.'),
  )];
}

async function aprovar(p) {
  await chamar('aprovar', { id: p.id });
  avisar(`${p.nome} aprovado. As medições chegam em até 1 minuto.`);
  await desenhar();
}
async function recusar(p) {
  await chamar('remover', { id: p.id });
  avisar(`${p.nome} saiu da lista.`);
  await desenhar();
}

async function copiar(botao, texto) {
  let ok = true;
  try { await navigator.clipboard.writeText(texto); } catch { ok = false; }
  botao.textContent = ok ? 'Copiado' : 'Não copiou';
  avisar(ok ? 'Comando copiado.' : 'Não consegui copiar. Selecione o comando e use Ctrl+C.');
  setTimeout(() => { botao.textContent = 'Copiar'; }, 2000);
}

// ---------- Ajustes ----------
function opcao({ id, nome, nota, ligada, travada = false, mudar }) {
  const caixa = el('input', { type: 'checkbox', id, checked: ligada, disabled: travada });
  const falhou = el('p', { role: 'alert' });
  caixa.addEventListener('change', async () => {
    falhou.textContent = '';
    try { avisar(await mudar(caixa.checked)); }
    catch (erro) { caixa.checked = !caixa.checked; falhou.textContent = `Não consegui mudar: ${erro}`; }
  });
  return el('div.ajuste', {}, caixa, el('div', {}, el('label', { htmlFor: id }, nome), nota && el('p.calmo', {}, nota), falhou));
}

let respostaDoTeste = ''; // fora da tela: a atualização a cada 30 s não a apaga
async function ajustes(e) {
  const tipos = await chamar('avisos');
  const resultado = el('p.calmo', { role: 'status' }, respostaDoTeste);
  const responder = texto => { resultado.textContent = respostaDoTeste = texto; };
  const teste = el('button', { id: 'testar-aviso', disabled: e.exemplo, onclick: async () => {
    try { await chamar('testar_aviso'); responder('Enviado. Se não apareceu, veja em Configurações do Windows > Sistema > Notificações se o Destoa está ligado e se o Não incomodar está desligado.'); }
    catch (erro) { responder(`Não consegui enviar: ${erro}`); }
  } }, 'Enviar um teste');
  return [el('div.folha', {},
    el('h1', {}, 'Ajustes'),
    el('h2', {}, 'Avisar quando aparecer'),
    el('div.papel', {}, ...tipos.map(t => opcao({ id: `aviso-${t.tipo}`, nome: t.nome, ligada: t.ligado, mudar: async ligar => {
      await chamar('ligar_aviso', { tipo: t.tipo, ligar });
      return `${t.nome}: aviso ${ligar ? 'ligado' : 'desligado'}.`;
    } })), el('div.ajuste', {}, teste, resultado)),
    el('p.calmo.nota', {}, e.exemplo ? 'Os dados de exemplo não enviam avisos.' : 'O mesmo problema no mesmo PC só avisa de novo depois de 7 dias, ou antes se piorar muito.'),
    el('h2', {}, 'Funcionamento'),
    el('div.papel', {},
      opcao({ id: 'abertura', nome: 'Abrir com o Windows', ligada: await chamar('abre_com_windows'), travada: e.exemplo,
        nota: e.exemplo ? 'Indisponível nos dados de exemplo.' : 'Abre sem janela, perto do relógio. Com o app fechado, os PCs guardam as medições por até 14 dias, mas nenhum aviso chega.',
        mudar: async ligar => { await chamar('mudar_abertura', { ligar }); return ligar ? 'O Destoa vai abrir com o Windows.' : 'O Destoa não abre mais com o Windows.'; } }),
      el('div.ajuste', {}, el('p.calmo', {}, 'Fechar a janela não encerra o Destoa: ele continua recebendo e avisando. Para encerrar, use o ícone perto do relógio.'))),
  )];
}

// ---------- Casca ----------
const abertos = new Set();
function detalhes(chave, titulo, corpo) {
  const d = el('details', { open: abertos.has(chave) }, el('summary', { id: chave }, titulo), corpo);
  d.addEventListener('toggle', () => (d.open ? abertos.add(chave) : abertos.delete(chave)));
  return d;
}

function avisar(texto) { document.getElementById('aviso').textContent = texto; }

const ROTAS = [[/^#\/adicionar$/, adicionar, 'Adicionar PC'], [/^#\/ajustes$/, ajustes, 'Ajustes'], [/^(?:#\/pc\/(\d+)$)?/, pcs, 'PCs']];
let vez = 0, naTela = null, noPainel = null;

async function desenhar() {
  const esta = ++vez;
  const rota = ROTAS.find(r => r[0].test(location.hash));
  const id = Number(rota[0].exec(location.hash)[1]);
  let partes;
  try {
    const e = await chamar('estado');
    partes = (await rota[1](e, id)).flat().filter(Boolean);
    if (esta !== vez) return; // a pessoa já foi para outra tela
    casca(e, rota[2]);
  } catch (erro) {
    if (esta !== vez) return;
    partes = [el('div.folha', {}, el('h1', {}, 'Não consegui abrir esta tela'), el('p', {}, String(erro)), el('p', {}, el('button', { id: 'de-novo', onclick: desenhar }, 'Tentar de novo')))];
  }
  const foco = document.activeElement?.id;
  const rolagem = ['lista', 'painel'].map(x => [x, document.getElementById(x)?.scrollTop]);
  tela.replaceChildren(...partes);
  const h1 = tela.querySelector('h1');
  document.title = `${h1.textContent} - Destoa`;
  if (naTela !== rota[2]) {
    if (naTela && document.activeElement !== busca) { h1.tabIndex = -1; h1.focus(); }
  } else {
    // A atualização não tira a pessoa do lugar. Só o painel de outro PC começa do topo.
    for (const [x, y] of rolagem) if (y && (x === 'lista' || noPainel === id)) document.getElementById(x)?.scrollTo(0, y);
    if (foco) document.getElementById(foco)?.focus({ preventScroll: true });
  }
  if (id && noPainel !== id) document.getElementById(`pc-${id}`)?.scrollIntoView({ block: 'nearest' });
  naTela = rota[2];
  noPainel = id;
}

function casca(e, atual) {
  for (const a of document.querySelectorAll('nav a')) {
    if (a.firstChild.textContent === atual) a.setAttribute('aria-current', 'page'); else a.removeAttribute('aria-current');
  }
  const conta = document.getElementById('espera');
  conta.hidden = !e.aguardando.length;
  conta.replaceChildren(String(e.aguardando.length), el('span.so-leitor', {}, ' esperando aprovação'));
  const ultimo = Math.max(...e.pcs.map(p => p.visto));
  document.getElementById('rodape').replaceChildren(...[
    el('span.pilula', {}, `v${e.versao}`),
    el('span', {}, 'PCs ', el('b', {}, e.pcs.length)),
    e.pcs.length > 0 && el('span', {}, 'Último envio ', el('b', {}, ha(e.agora - ultimo))),
    e.sem_porta ? el('span.erro', { role: 'alert' }, `${e.sem_porta}. Nenhum PC consegue enviar. Feche o outro programa e abra o Destoa de novo.`)
      : el('span.fim', {}, el('i.sinal', { ariaHidden: 'true' }), e.exemplo ? 'Dados de exemplo, estes PCs não existem' : 'Recebendo dos PCs'),
  ].filter(Boolean));
}

document.querySelector('.controles').addEventListener('click', ev => {
  const acao = ev.target.dataset.janela;
  if (acao) chamar('janela', { acao });
});
busca.addEventListener('input', () => {
  if (naTela === 'PCs') desenhar(); else location.hash = '#/';
});
addEventListener('keydown', ev => {
  if (ev.ctrlKey && ev.key.toLowerCase() === 'f') { ev.preventDefault(); busca.select(); }
  // Atalhos de navegador não fazem sentido em um programa.
  else if (ev.key === 'F5' || (ev.ctrlKey && /^[rpgju]$/i.test(ev.key))) ev.preventDefault();
  else if (ev.key === 'Escape' && document.activeElement === busca && busca.value) { ev.preventDefault(); busca.value = ''; desenhar(); }
  else if (ev.key === 'Escape' && noPainel && !document.querySelector('dialog[open]')) location.hash = '#/';
});
addEventListener('contextmenu', ev => { if (ev.target !== busca && !String(getSelection())) ev.preventDefault(); });
addEventListener('hashchange', () => { todasAsFalhas = false; respostaDoTeste = ''; desenhar(); });
document.addEventListener('visibilitychange', () => { if (!document.hidden) desenhar(); });
setInterval(() => { if (!document.hidden && !document.querySelector('dialog[open]')) desenhar(); }, ATUALIZAR);
desenhar();
