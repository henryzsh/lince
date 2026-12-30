# Etapa 1: agente medindo e gravando no PC

> **For agentic workers:** execução nativa (superpowers:executing-plans), tarefa a tarefa.

**Goal:** um executável que mede o PC, lê os registros de falha e grava tudo em disco, como serviço do Windows.
**Architecture:** `comum` define os registros; `agente` tem um módulo por fonte de dados, uma fila em arquivos por dia e um ciclo que decide o que ler em cada minuto.
**Tech Stack:** Rust 2021, windows-sys, wmi, windows-service, serde_json, roxmltree, time.
**Spec:** `docs/superpowers/specs/2026-12-30-destoa-design.md`

## Global Constraints
- Até 5 MB de memória própria; em média até 1 s de processador a cada 5 minutos, contando os serviços do Windows.
- 1 min: memória, processador, disco. 5 min: programas e eventos. 6 h e ao ligar: saúde.
- Fila local: 14 dias ou 20 MB, descartando o mais antigo.
- Valor não lido é `null`, nunca zero nem "saudável".
- De um evento, só o nome do arquivo do programa, nunca o caminho.
- Só conexões de saída, sem comandos remotos (não há rede nesta etapa).

## Review Focus
1. PC congela no meio da gravação: a linha cortada é ignorada e o resto do dia é lido.
2. Relógio adiantado e depois corrigido: a posição no futuro é trazida para agora, para não perder eventos.
3. Registro de eventos ilegível: a posição não avança.
4. PC volta da suspensão: não acumula leituras atrasadas.
5. PC sem bateria ou disco sem contador: `null` ou lista vazia, sem erro.

## Tarefas
### 1. Registros e fila
`crates/comum/src/lib.rs`: `Registro` (Uso, Programas, Evento, Saude), JSON com campo `tipo`.
`crates/agente/src/fila.rs`: `Fila::nova(pasta)`, `gravar(&[Registro])`, `ler_dia(&Path)`, `limpar(hoje)`.
- [x] Testes: ida e volta; linha cortada; descarte por idade; descarte por tamanho sem apagar o dia atual.

### 2. Uso e programas
`sistema.rs`: `Medidor::novo()`, `uso()`, `programas()`.
- [x] Testes: porcentagens entre 0 e 100; o próprio teste aparece entre os processos.

### 3. Eventos
`eventos.rs`: `interpretar(xml) -> Option<Evento>`, `ler_novos(&mut Posicao)`.
- [x] Testes com XML de cada tipo; caminho removido; posição no futuro corrigida.

### 4. Saúde
`saude.rs`: `ler() -> Saude`.
- [x] Teste: roda neste PC e acha o disco do Windows.

### 5. Ciclo, serviço e instalação
`ciclo.rs`: `tarefas(minuto) -> (bool, bool)`; `servico.rs`: `instalar`, `remover`, `rodar`; `main.rs`: `testar`, `instalar`, `remover`, `servico`.
- [x] Teste do agendamento; `testar` grava dados reais; medição de peso; instalação com administrador.

## Pendente (precisa de administrador)
- [ ] Repetir instalar e remover depois da correção: na primeira vez o remover falhou com "acesso negado" e deixou `C:\Program Files\Destoa`.
- [ ] Desgaste e temperatura vieram vazios mesmo como serviço. Comparar com `Get-StorageReliabilityCounter` e, se preciso, ler direto do disco.
- [ ] Medição de peso por 1 hora em ritmo normal.
