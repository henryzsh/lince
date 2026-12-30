# Etapa 3: regras de diagnóstico

> **For agentic workers:** execução nativa (superpowers:executing-plans), tarefa a tarefa.

**Goal:** transformar as medições de um PC em problemas explicados, com causa, confiança e o que fazer.
**Architecture:** `sinais.rs` resume o histórico em sinais com nome ("memoria_cheia_pct = 35"). `regras.rs` lê `regras/*.toml` e compara sinais com condições. Nenhum dos dois conhece banco nem rede; `lib.rs` junta tudo em `Central::diagnosticar`.
**Tech Stack:** o da etapa 2, mais toml.
**Spec:** `docs/superpowers/specs/2026-12-30-destoa-design.md`

## Global Constraints
- Sinal não medido nunca satisfaz uma condição, exceto `nao_medido`, e nunca vira "saudável".
- Confiança: "confirmado" só quando o próprio Windows aponta o componente; "provavel" para cruzamento de sinais; "sem_causa_clara" sem evidência.
- Camada simples sem números técnicos nem jargão. Números ficam em `porque`.
- Problemas olham 7 dias; a linha do tempo, 30.
- "% do tempo" só com pelo menos 1 hora medida.

## Decisões
- Regras embutidas no executável. Quem quer mudar edita o TOML e recompila; o app não executa regra vinda de fora.
- Cada regra traz `dispara` e `nao_dispara`, exigidos por teste.
- `cede_para`: a regra se cala se outra mais específica disparou.
- Queda e tela azul são registradas ao religar: o contexto e o horário vêm da última medição antes disso.
- Temperatura: SSD a partir de 70 °C, HD a partir de 55 °C (o painel antigo usava 60 °C para todos; SSD NVMe chega a isso em uso normal).
- Erros de hardware já corrigidos pelo próprio PC (WHEA 17, 19 e 47) só contam a partir de 10: são comuns e inofensivos em muitos notebooks.

## Review Focus
1. Travamento sem medição perto: não culpa nem o programa nem a memória.
2. Tela azul que gera dois registros: conta uma vez.
3. Nome de programa com chaves ou colchetes: não quebra o texto.
4. PC recém-instalado, sem 1 hora de dados: nenhuma regra de "% do tempo".
5. Regra com sinal digitado errado: erro com o nome da regra, não silêncio.

## Tarefas
### 1. Motor de regras: `crates/central/src/regras.rs`
`Regras::embutidas() -> Result<Regras, String>`, `Regras::ler(&[&str])`, `problemas(&[(Alvo, Sinais)])`, `explicar(&Sinais)`.
- [x] Testes: condições, textos opcionais, plural, erros de digitação, `cede_para`, exemplos de todas as regras.
### 2. Sinais: `crates/central/src/sinais.rs`
`Historico`, `resumir(&Historico, agora, fuso, &nomes)`, `do_evento(...)`.
- [x] Testes para cada item do Review Focus.
### 3. Regras e guia: `regras/*.toml`, `regras/LEIA-ME.md`
- [x] Todo sinal citado no guia; todo arquivo da pasta embutido.
### 4. Ligar ao banco e conferir com os dados reais deste PC
`Central::historico(pc, agora)`, `Central::diagnosticar(pc, agora, fuso)`; `central BANCO diagnostico ID` no exemplo.
- [x] Rodar com os dados deste PC.

## Verificado em 2026-12-30
- [x] 49 testes. Cada regra tem exemplos em que dispara e em que não dispara, no próprio arquivo.
- [x] Dados reais deste PC: 8 dias sem reiniciar e 6 falhas antigas na linha do tempo, todas "sem causa clara", porque são de antes de o agente existir.

## Pendente
- [ ] Simulador com 13 PCs inventados: fica na etapa 4, junto das telas que vão usá-lo.
- [ ] Dois discos do mesmo modelo no mesmo PC têm o mesmo nome de alvo: resolver na etapa 5, antes dos avisos.
- [ ] Calibrar os limites (20% do tempo, 3 falhas, 70 °C) com o piloto.
