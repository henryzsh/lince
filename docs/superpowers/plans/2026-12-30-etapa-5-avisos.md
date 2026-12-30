# Etapa 5: avisos

> **For agentic workers:** execução nativa (superpowers:executing-plans), tarefa a tarefa.

**Goal:** o técnico recebe uma notificação do Windows quando um PC tem um problema novo, sem repetição, e o clique abre o PC no app.
**Architecture:** a regra diz se avisa (`aviso`, `avisa_se`, `gravidade`). `Central::avisos` compara com o que já foi avisado e devolve só o que é novo. O app mostra a notificação.
**Tech Stack:** o da etapa 4, mais `windows` (já vinha com o Tauri) e `windows-registry`.
**Spec:** `docs/superpowers/specs/2026-12-30-destoa-design.md`, seção "Avisos".

## Global Constraints
- Avisa na hora: disco com defeito, tela azul, erro de hardware, espaço abaixo de 10%.
- Avisa quando vira padrão: 3 travamentos do mesmo programa em 7 dias; memória acima de 90% em mais de 20% do tempo; 2 quedas em 7 dias.
- O mesmo problema no mesmo PC não avisa de novo por 7 dias, a menos que piore.
- Registros de antes do primeiro contato não geram aviso. PC desligado ou fora da rede também não.

## Decisões
- "O mesmo problema" é PC + tipo de aviso + alvo, e não a regra: se o Excel passa de "trava muito" para "trava por falta de memória", não avisa duas vezes.
- "Piorou" = a gravidade pelo menos dobrou (de 1 para 2 telas azuis, de disco em alerta para com falha).
- Memória só avisa com 8 horas medidas: na primeira hora de uso, "20% do tempo" são 12 minutos.
- 3 ou mais erros de leitura de disco também avisam, junto com "disco com defeito".
- Mais de 3 avisos de uma vez viram um só, com o resumo.
- Tipo desligado não é marcado como avisado: ao ligar de novo, o que ainda vale avisa.

## Review Focus
1. Agente instalado em PC com 30 dias de falhas antigas: nenhum aviso por elas.
2. App fechado por dias: ao abrir, avisa uma vez só, resumido.
3. PC sumido há semanas com disco ruim: não repete aviso toda semana.
4. Dois discos do mesmo modelo: um aviso para cada.
5. Banco criado antes desta etapa: abre e ganha as colunas novas.

## Tarefas
### [x] 1. Regras: campos `aviso`, `avisa_se`, `gravidade`; regra `disco-quase-cheio`
### [x] 2. `Central::avisos(agora, fuso)`, `tipos_de_aviso()`, `ligar_aviso(tipo, bool)`
### [x] 3. App: notificação com clique, laço de 1 minuto, Ajustes com os 7 tipos e "Enviar um teste"

## Mudou no caminho
- O clique usa o endereço `destoa:pc/N` (ativação por protocolo), não o evento do pacote tauri-winrt-notification: o evento só vale com o app aberto e não disparou no teste. O endereço é público no Windows, então só aceita número de PC e telas fixas (tem teste).
- O app grava em `HKCU\Software\Classes`: `destoa` (o endereço) e `AppUserModelId\io.github.destoa` (nome e ícone). O desinstalador da etapa 6 precisa apagar os dois.

## Verificado em 2026-12-30
- [x] 58 testes, com os 5 itens de Review Focus menos o 2 de ponta a ponta (o resumo tem teste próprio).
- [x] Agente real, tela azul simulada no arquivo dele: uma notificação no Windows em até 1 minuto, sem repetir.
- [x] `destoa:pc/9` com o app aberto muda de tela. Desligar um tipo permanece depois de trocar de tela.

## Pendente
- [ ] Clique de verdade no balão, com o app aberto e fechado: conferir à mão.
- [ ] Calibrar no piloto: os limites podem avisar demais ou de menos.
