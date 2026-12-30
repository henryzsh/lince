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

// ---------- Início ----------
async function inicio(e) {
  const ruins = e.pcs.filter(p => p.problemas.length);
  const bons = e.pcs.filter(p => !p.problemas.length && p.minutos_medidos >= MINIMO);
  const novos = e.pcs.filter(p => !p.problemas.length && p.minutos_medidos < MINIMO);
  const graves = ruins.filter(p => p.problemas[0].nivel === 'problema').length;
  const total = e.pcs.length;
  if (!total) {
    return [
      el('h1', {}, e.aguardando.length ? 'Falta aprovar o primeiro PC' : 'Nenhum PC ainda'),
      el('p.lide', {}, e.aguardando.length
        ? `${n(e.aguardando.length, 'PC já pediu', 'PCs já pediram')} para entrar. Confira o código e aprove.`
        : 'Instale o agente em um PC e ele aparece aqui para você aprovar.'),
      el('p.lide', {}, el('a', { href: '#/adicionar' }, e.aguardando.length ? 'Ver quem está esperando' : 'Adicionar um PC')),
    ];
  }
  const frase = graves ? `${graves} de ${n(total, 'PC', 'PCs')} com problema`
    : ruins.length ? `Nada grave. ${ruins.length} de ${n(total, 'PC pede', 'PCs pedem')} atenção`
    : !bons.length ? 'Ainda juntando dados'
    : novos.length ? 'Nenhum problema até agora'
    : total === 1 ? 'Tudo certo no seu PC' : `Tudo certo nos ${total} PCs`;
  const primeiro = ruins[0];
  const acao = primeiro?.problemas.find(p => p.acao)?.acao;
  return [
    el('h1', {}, frase),
    primeiro && el('p.lide', {}, 'Comece por ', el('a', { href: `#/pc/${primeiro.id}` }, primeiro.nome), acao ? `: ${acao[0].toLowerCase()}${acao.slice(1)}.` : '.'),
    ruins.length > 0 && plano(ruins),
    ruins.length > 0 && el('h2', {}, 'Precisam de você'),
    ruins.length > 0 && lista(ruins, e.agora),
    novos.length > 0 && el('h2', {}, 'Ainda juntando dados'),
    novos.length > 0 && lista(novos, e.agora),
    bons.length > 0 && el('h2', {}, 'Sem problemas'),
    bons.length > 0 && lista(bons, e.agora),
  ];
}

function plano(ruins) {
  const colunas = [['hoje', 'Fazer hoje', 'Nada urgente.'], ['sem_gastar', 'Resolver sem gastar', 'Nada pendente.'], ['comprar', 'Vale comprar', 'Nenhuma compra necessária.']];
  return el('section.plano.papel', { ariaLabel: 'Plano de ação' }, colunas.map(([quando, titulo, nada]) => {
    const acoes = new Map();
    for (const pc of ruins) for (const p of pc.problemas) {
      if (p.quando === quando && p.acao) acoes.set(p.acao, (acoes.get(p.acao) ?? new Set()).add(pc.nome));
    }
    const itens = [...acoes].sort((a, b) => b[1].size - a[1].size);
    return el(`div.${quando}`, {}, el('h2', {}, titulo), itens.length
      ? el('ul', {}, itens.map(([a, nomes]) => el('li', {}, el('strong', {}, a), el('span', {}, [...nomes].join(', ')))))
      : el('p.calmo', {}, nada));
  }));
}

function lista(pcs, agora) {
  return el('ul.pcs.papel', {}, pcs.map(p => {
    const [classe, nome] = situacao(p, p.problemas, p.minutos_medidos);
    const oque = p.problemas.length ? p.problemas.map(x => x.titulo).join(' · ') : classe === 'juntando' ? `${n(p.minutos_medidos, 'minuto medido', 'minutos medidos')} de ${MINIMO}` : nome;
    return el('li', {}, el(`a.${classe}`, { href: `#/pc/${p.id}`, id: `pc-${p.id}` }, sinal(),
      el('span.nome', {}, p.nome), el('span.oque', {}, p.problemas.length > 0 && el('span.so-leitor', {}, `${nome}: `), oque),
      el('span.visto', {}, parado(agora, p) ? `sem enviar ${ha(agora - p.visto)}` : '')));
  }));
}

// ---------- PC ----------
const CONFIANCA = { confirmado: 'Confirmado pelo Windows.', provavel: 'Causa provável.', sem_causa_clara: 'Sem causa clara.' };
let todasAsFalhas = false;

async function umPc(_, id) {
  const d = await chamar('pc', { id });
  const voltar = el('a.volta', { href: '#/' }, '← Todos os PCs');
  if (!d) return [voltar, el('h1', {}, 'Este PC não está mais na lista'), el('p.lide', {}, 'Ele foi removido.')];
  const { pc, agora, comeco, diagnostico: { problemas, linha_do_tempo: falhas, minutos_medidos: minutos, sinais: s, saude, faixa, ultimo } } = d;
  const [classe, nome] = situacao(pc, problemas, minutos);
  return [
    voltar,
    el('h1', {}, pc.nome),
    el(`p.situacao.${classe}`, {}, sinal(), el('b', {}, nome), el('span.calmo', {}, parado(agora, pc) ? `sem enviar ${ha(agora - pc.visto)}` : `último contato ${ha(agora - pc.visto)}`)),
    parado(agora, pc) && el('p.calmo', {}, 'O PC pode estar desligado ou fora da rede. O que ele medir enquanto isso chega quando voltar, até 14 dias.'),
    minutos < MINIMO && el('p.calmo', {}, `${n(minutos, 'minuto medido', 'minutos medidos')} nos últimos 7 dias. Com 1 hora já dá para apontar falta de memória, disco ou processador no limite.`),
    el('h2', {}, 'O que está acontecendo'),
    problemas.length ? problemas.map(causa) : el('p.papel.vazio', {}, minutos < MINIMO ? 'Nada encontrado até agora.' : 'Nenhum problema em 7 dias.'),
    el('h2', {}, 'Componentes'),
    componentes(s, saude, ultimo),
    el('h2', {}, 'Últimos 7 dias'),
    semana(faixa, falhas, comeco),
    el('h2', {}, 'Falhas em 30 dias'),
    linhaDoTempo(falhas),
    el('p.fim', {}, el('button.perigo', { id: 'remover', onclick: () => remover(pc) }, 'Remover este PC')),
  ];
}

function causa(p) {
  const chave = `tec-${p.regra}-${p.alvo}`;
  return el(`article.causa.papel.${p.nivel}`, {},
    el('div.camada', {},
      el('div', {}, el('h3', {}, p.titulo), el('p', {}, p.simples)),
      p.faca && el('div', {}, el('b', {}, 'O que fazer'), el('p', {}, p.faca))),
    detalhes(chave, ['Detalhes técnicos', el('span.so-leitor', {}, ` de ${p.titulo}`)],
      el('div.tecnico', {}, el('p', {}, el('span.confianca', {}, CONFIANCA[p.confianca]), ' ', p.porque),
        p.passos.length > 0 && el('ol', {}, p.passos.map(x => el('li', {}, x))))));
}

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
  return el('dl.pecas.papel', {}, linhas.map(([k, v]) => el('div', {}, el('dt', {}, k), el('dd', {}, v.join(', ')))));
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
  return el('div.semana.papel', {},
    el('div.legenda', {}, chave('a', 'folgado'), chave('b', '70 a 90%'), chave('c', 'acima de 90%'), chave('t', 'falha'), el('span', {}, 'em branco: desligado ou sem medição')),
    el('div.grade', {},
      el('div.dias', {}, Array.from({ length: 7 }, (_, i) => el('span', {}, diaCurto.format((comeco + i * 86400) * 1000).replace('., ', ' ')))),
      el('div.recursos', { ariaHidden: 'true' }, ['Memória', 'Disco', 'Processador'].map(x => el('span', {}, x))), svg));
}

function linhaDoTempo(falhas) {
  if (!falhas.length) return el('p.papel.vazio', {}, 'Nenhuma falha registrada pelo Windows.');
  const quantas = todasAsFalhas ? falhas.length : 5;
  return el('div.papel', {},
    el('ol.falhas', {}, falhas.slice(0, quantas).map((f, i) => el('li', {},
      el('time', { dateTime: new Date(f.t * 1000).toISOString() }, data.format(f.t * 1000), f.aproximado && el('small', {}, 'horário aproximado')),
      el('div', {}, el('h3', {}, f.explicacao.titulo), el('p', {}, f.explicacao.simples),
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
  return [
    el('h1', {}, 'Adicionar um PC'),
    e.aguardando.length > 0 && el('h2', {}, 'Esperando sua aprovação'),
    e.aguardando.length > 0 && el('ul.espera.papel', {}, e.aguardando.map(p => el('li', {},
      el('div', {}, el('p.nome', {}, p.nome), el('p.calmo', {}, 'Código ', el('span.codigo', {}, p.codigo), `, último contato ${ha(e.agora - p.visto)}`)),
      el('button.principal', { id: `aprovar-${p.id}`, onclick: () => aprovar(p) }, 'Aprovar', el('span.so-leitor', {}, ` ${p.nome}`)),
      el('button', { id: `recusar-${p.id}`, onclick: () => recusar(p) }, 'Tirar da lista', el('span.so-leitor', {}, `: ${p.nome}`))))),
    e.aguardando.length > 0 && el('p.calmo.nota', {}, 'Aprove só se o código for o mesmo que apareceu na instalação. Antes disso, nenhuma medição é enviada.'),
    el('h2', {}, 'Instalar o agente'),
    el('ol.passos.papel', {},
      el('li', {}, el('div', {}, 'No PC que você quer acompanhar, copie o arquivo ', el('span.codigo', {}, 'destoa-agente.exe'), ' para uma pasta.')),
      el('li', {}, el('div', {}, 'Abra o Terminal como administrador nessa pasta e cole este comando:',
        el('div.comando', {}, el('code', {}, comando), el('button', { id: 'copiar', onclick: ev => copiar(ev.currentTarget, comando) }, 'Copiar')))),
      el('li', {}, el('div', {}, 'O PC mostra um código e aparece nesta tela em até 1 minuto. Confira e aprove.'))),
    el('p.calmo.nota', {}, 'As pessoas que usam o PC devem saber que o agente está lá. Ele não coleta sites, títulos de janelas, arquivos, teclas nem a tela.'),
  ];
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
  return [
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
  ];
}

// ---------- Casca ----------
const abertos = new Set();
function detalhes(chave, titulo, corpo) {
  const d = el('details', { open: abertos.has(chave) }, el('summary', { id: chave }, titulo), corpo);
  d.addEventListener('toggle', () => (d.open ? abertos.add(chave) : abertos.delete(chave)));
  return d;
}

function avisar(texto) { document.getElementById('aviso').textContent = texto; }

const ROTAS = [[/^#\/pc\/(\d+)$/, umPc, 'Início'], [/^#\/adicionar$/, adicionar, 'Adicionar PC'], [/^#\/ajustes$/, ajustes, 'Ajustes'], [/^/, inicio, 'Início']];
let vez = 0;

async function desenhar(novaTela = false) {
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
    partes = [el('h1', {}, 'Não consegui abrir esta tela'), el('p.lide', {}, String(erro)), el('p.lide', {}, el('button', { id: 'de-novo', onclick: () => desenhar(true) }, 'Tentar de novo'))];
  }
  const foco = document.activeElement?.id;
  tela.replaceChildren(...partes);
  document.title = `${tela.querySelector('h1').textContent} - Destoa`;
  if (novaTela) {
    scrollTo(0, 0);
    const h1 = tela.querySelector('h1');
    h1.tabIndex = -1;
    h1.focus();
  } else if (foco) {
    document.getElementById(foco)?.focus({ preventScroll: true }); // a atualização não tira a pessoa do lugar
  }
}

function casca(e, atual) {
  for (const a of document.querySelectorAll('nav a')) {
    if (a.firstChild.textContent === atual) a.setAttribute('aria-current', 'page'); else a.removeAttribute('aria-current');
  }
  const conta = document.getElementById('espera');
  conta.hidden = !e.aguardando.length;
  conta.replaceChildren(String(e.aguardando.length), el('span.so-leitor', {}, ' esperando aprovação'));
  document.getElementById('faixas').replaceChildren(...[
    e.exemplo && el('p.faixa-aviso', {}, 'Dados de exemplo. Estes PCs não existem.'),
    e.sem_porta && el('p.faixa-aviso', { role: 'alert' }, `${e.sem_porta}. Enquanto isso, nenhum PC consegue enviar. Feche o outro programa e abra o Destoa de novo.`),
  ].filter(Boolean));
}

addEventListener('hashchange', () => { todasAsFalhas = false; respostaDoTeste = ''; desenhar(true); });
document.addEventListener('visibilitychange', () => { if (!document.hidden) desenhar(); });
setInterval(() => { if (!document.hidden && !document.querySelector('dialog[open]')) desenhar(); }, ATUALIZAR);
desenhar(true);
