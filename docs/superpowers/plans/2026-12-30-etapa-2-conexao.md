# Etapa 2: conexão cifrada, aprovação e reenvio

> **For agentic workers:** execução nativa (superpowers:executing-plans), tarefa a tarefa.

**Goal:** o agente entrega as medições ao app por conexão cifrada, só depois de o técnico aprovar o PC, sem perder nem duplicar nada quando a rede cai.
**Architecture:** `comum::canal` cifra qualquer conexão com Noise IK. `central` é a biblioteca que recebe, aprova e guarda em SQLite; o app da etapa 4 vai usá-la. No agente, `envio.rs` roda em uma linha de execução própria, para a rede lenta não atrasar as medições.
**Tech Stack:** o da etapa 1, mais snow (Noise) e rusqlite.
**Spec:** `docs/superpowers/specs/2026-12-30-destoa-design.md`

## Global Constraints
- Agente: só conexões de saída, nenhum comando remoto; até 5 MB de memória própria e 1 s de processador a cada 5 min.
- Noise IK: o agente só fala com a chave do app que recebeu; o app identifica cada PC pela chave.
- Antes da aprovação, o app guarda só chave, nome e horário do contato. O agente não envia medições.
- Porta 4780. Retenção no app: 90 dias.
- Tudo o que chega é não confiável: tamanho, tempo e quantidade limitados.

## Decisões
- O app guarda a posição (bytes) de cada arquivo de dia na mesma transação dos registros e a informa ao agente no início da conversa. Se o app perder o banco, recebe de novo tudo o que o agente ainda tem.
- Posição por arquivo, e não uma só: um PC com o relógio adiantado criaria um arquivo "do futuro" e travaria o envio dos dias seguintes.
- Uma conexão curta por minuto. Se falhar, nova tentativa em 5 minutos.
- Código curto do PC (início da chave) aparece na instalação e no app, para conferir que é o mesmo PC.
- Agente mais novo que o app não envia: os dados esperam o app ser atualizado.

## Review Focus
1. Conexão cai depois de o app gravar e antes de confirmar: não duplica.
2. App removeu o PC no meio do envio: nada mais é gravado.
3. Outro computador responde no lugar do app: o agente não envia nada.
4. Conexão que manda lixo, ou nada, é encerrada no prazo e não derruba o app.
5. Relógio do PC adiantado e corrigido: os dias seguintes continuam chegando.

## Tarefas
### 1. Canal cifrado
`crates/comum/src/canal.rs`: `gerar() -> Par`, `hex/de_hex`, `codigo(&[u8]) -> String`, `Conexao` (TCP com prazo total), `Canal::iniciar`, `Canal::aceitar`, `enviar`, `receber`.
- [x] Testes: ida e volta; chave errada do app falha; lixo falha; prazo vence.

### 2. Central
`crates/central/src/lib.rs`: `Central::abrir(arquivo)`, `chave_publica()`, `pcs()`, `aprovar(id)`, `remover(id)`, `limpar(agora)`, `escutar(Arc<Self>, TcpListener)`.
- [x] Testes: retenção; chave continua a mesma ao reabrir; limite de PCs aguardando.

### 3. Envio no agente
`crates/agente/src/envio.rs`: `Destino::ler/gravar`, `enviar(pasta, destino) -> Situacao`, `iniciar(pasta, intervalo)`. `fila.rs`: `trecho(dia, de)`.
- [x] Testes com a central real em 127.0.0.1: não aprovado não envia; aprovado entrega tudo; rede cortada em pontos variados sem perda nem repetição; chave errada; arquivo do futuro; PC removido.

### 4. Comandos
`instalar [ENDERECO CHAVE]`, `testar PASTA SEGUNDOS ENDERECO CHAVE`; `crates/central/examples/central.rs` para testar sem as telas.
- [x] Rodar os dois programas neste PC; medir peso; instalar como serviço com administrador.

## Verificado em 2026-12-30, tudo neste PC (127.0.0.1)
- [x] 31 testes, com a rede cortada em cerca de 175 pontos, inclusive entre gravar e confirmar.
- [x] Agente e central em processos separados, app fechado por 8 s no meio: 44 usos e 16 outros registros nos dois lados.
- [x] Como serviço: instalar, aprovar, receber dados, atualizar por cima com o mesmo código, remover sem sobras.
- [x] Peso em ritmo acelerado, enviando: 2,1 MB de memória própria no teste, 1,3 MB no serviço recém-iniciado.

## Pendente
- [ ] Entre dois PCs de verdade: nome do PC na rede e porta 4780 liberada no firewall (o instalador do app faz isso na etapa 6).
- [ ] O app precisa chamar `limpar` uma vez por dia (etapa 4).
- [ ] Peso por 1 hora em ritmo normal (vem da etapa 1).
