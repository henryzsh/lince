# Destoa: desenho da primeira versão

Status: aprovado pelo dono em 2026-12-30. "(minha escolha)" marca o que o Claude decidiu e o dono ainda pode mudar.

## Para que serve
Quem cuida da TI descobre que um PC está ruim quando alguém reclama, e aí não sabe o motivo. O Destoa acompanha os PCs escolhidos, avisa quando um deles sai do normal e diz a causa provável, com as evidências.

É um projeto pessoal, de código aberto e para portfólio. O primeiro uso são os PCs do trabalho do dono: notebooks Windows com 8 GB de RAM, já muito usados, todos na mesma rede.

## Objetivos
1. Mostrar a saúde dos componentes de cada PC.
2. Explicar por que um PC trava, cai ou fica lento.
3. Avisar o técnico sem que ele precise abrir o app.
4. Pesar quase nada no PC monitorado.

## Fora da primeira versão
- Acesso fora da rede local, servidor na internet, contas de usuário, venda.
- Consertar ou controlar PCs à distância.
- Linux e macOS. Atualização automática do agente.

## O que faria o projeto fracassar
- O agente deixar o PC mais lento.
- Afirmar uma causa sem evidência, ou mostrar como saudável algo que não foi medido.
- Tantos avisos que o técnico passa a ignorar.
- Virar ferramenta de vigiar pessoas.

## Caminhos considerados
| Caminho | Troca | Decisão |
|---|---|---|
| Melhorar os scripts PowerShell | Rápido, mas até 193 MB por coleta e sem alerta | Não |
| App e agente em C# | Mais fácil no Windows, agente mais pesado | Não |
| **App e agente em Rust** | Mais trabalho, agente muito leve | **Escolhido pelo dono** |
| Painel na internet | Acesso de qualquer lugar, exige servidor e login | Talvez no futuro |

Medição de 2026-12-30, com um agente descartável: 1,3 MB de memória própria, 12 MB com partes compartilhadas, 220 KB de arquivo.

## As duas partes

### Agente (em cada PC monitorado)
Um executável sem tela, instalado como serviço do Windows.

| Quando | O que lê |
|---|---|
| A cada 1 minuto | Uso de memória, processador e disco |
| A cada 5 minutos | Programas que mais usam memória e processador; registros novos de travamento |
| A cada 6 horas e ao ligar | Saúde dos discos, espaço livre, bateria, pentes de memória, programas que abrem com o Windows |

- Lê só registros novos, a partir de onde parou. Na primeira vez, lê os últimos 30 dias.
- Grava cada medição no próprio PC antes de enviar. Assim, depois de um congelamento total, ainda há o minuto anterior à queda.
- Sem contato com o app, guarda até 14 dias ou 20 MB, descartando o mais antigo, e envia quando voltar à rede.
- Só faz conexões de saída. Não abre porta e não aceita comandos.

**Limites de peso:** até 5 MB de memória própria e, em média, até 1 s de processador a cada 5 minutos, contando os serviços do Windows que ele aciona. Passou disso, é defeito.

### App (na máquina do técnico)
Feito com Tauri. Fica perto do relógio, abre com o Windows e recebe os dados na porta 4780 (minha escolha). O instalador do app libera essa porta só na rede privada ou de domínio.

- Guarda 90 dias em SQLite.
- Faz o diagnóstico. As regras ficam no app para poderem melhorar sem reinstalar os agentes.
- Se estiver fechado, nada se perde, mas os avisos só chegam quando ele abrir.

## Ligar um PC ao app
1. O app mostra um comando pronto para copiar, com o endereço e a chave pública dele.
2. O técnico roda o comando como administrador no PC. O agente se instala e cria a própria chave.
3. O PC aparece no app como "aguardando aprovação".
4. O técnico confere o nome e o código curto, que a instalação também mostra, e aprova. Antes disso, nenhum dado é guardado.

A conversa é cifrada com o protocolo Noise (padrão IK, minha escolha): cada PC tem a sua identidade, um não se passa por outro, e o agente só fala com o app da chave que recebeu. O app limita o tamanho das mensagens e trata tudo o que chega como não confiável.

O comando `destoa-agente remover` apaga o serviço, os arquivos e os dados.

## Saúde dos componentes
| Componente | O que dá para saber |
|---|---|
| Disco | Saúde, desgaste, temperatura, erros de leitura, espaço |
| Memória | Uso, esgotamento, tamanho, encaixes livres, erros que o hardware relatar |
| Processador | Uso, programa que mais usa, erros que o hardware relatar |
| Bateria | Capacidade atual comparada com a de fábrica |
| Vídeo | Quantas vezes o driver falhou e reiniciou |
| Energia | Quedas sem desligamento normal |

O que o PC não informar aparece como **"não medido"**, nunca como saudável. Temperatura do processador, saúde da fonte e da placa de vídeo ficam de fora: exigem driver extra ou não são informadas pelo Windows.

## Como ele explica um travamento
Para cada evento, o app junta o que aconteceu nos 10 minutos anteriores e compara com as regras.

| Sinal do Windows | Causa que ajuda a apontar |
|---|---|
| Programa parou de responder (Application Hang 1002) ou fechou com erro (Application Error 1000) | O programa, ou falta de memória se ela estava acima de 90% |
| Memória esgotada (Resource-Exhaustion 2004) | Falta de memória, com os programas envolvidos |
| Tela azul (WER 1001) | Driver ou hardware, com o código do erro |
| Erro de hardware (WHEA) | Processador, memória ou placa |
| Driver de vídeo reiniciou (Display 4101) | Vídeo ou driver |
| Erros de disco (disk, stornvme, storahci) | Disco ou cabo |
| Queda (Kernel-Power 41) | Energia, congelamento total ou botão segurado |

Todo diagnóstico tem:
- **Confiança:** "confirmado" quando o próprio Windows aponta o componente; "provável" quando é cruzamento de sinais; "sem causa clara" quando não há evidência.
- **Camada simples:** o problema, o efeito e o que fazer, sem jargão.
- **Detalhes técnicos:** números, horários, eventos e passos do conserto.

As regras ficam em `regras/*.toml`: condições (sinal, comparação, valor), textos e passos. Dá para corrigir uma regra sem saber Rust. As regras e os textos atuais de `monitor-escritorio/painel.ps1` são o ponto de partida.

## Avisos
Na primeira versão, notificação do Windows. Clicar abre o PC no app. Telegram ou e-mail ficam para depois, porque mandam dados para fora da empresa.

- **Avisa na hora:** disco com defeito, tela azul, erro de hardware, espaço abaixo de 10%.
- **Avisa quando vira padrão:** 3 travamentos do mesmo programa em 7 dias; memória acima de 90% em mais de 20% do tempo; 2 quedas em 7 dias.
- O mesmo problema no mesmo PC não avisa de novo por 7 dias, a menos que piore.
- Registros antigos, lidos na instalação, aparecem na lista e não geram aviso.
- PC desligado ou fora da rede não gera aviso, porque notebook sai do escritório. A lista mostra desde quando ele não envia.

## Telas
Mesmo visual do painel atual e do `DESIGN.md`:
1. **Início:** frase com a situação geral, por onde começar e a lista dos PCs, piores primeiro.
2. **PC:** problemas em duas camadas, saúde dos componentes, linha do tempo com os travamentos.
3. **Adicionar PC:** comando para copiar e PCs aguardando aprovação.
4. **Ajustes:** quais avisos receber e abrir com o Windows.

Estados a cobrir: nenhum PC, aguardando aprovação, sem dados suficientes, sem enviar, tudo certo.

## Privacidade
O agente envia nome do PC, nomes de programas, uso de recursos e eventos de falha. **Não coleta** sites, títulos de janela, arquivos, teclas nem tela. De um evento de travamento, guarda o nome do programa, nunca o caminho do arquivo. O README traz essa lista completa.

Antes de instalar no trabalho, o dono precisa da autorização da empresa, e as pessoas devem saber que o agente está lá.

## Organização do código
```
destoa/
  crates/comum/    formato das mensagens e cifra
  crates/agente/   serviço
  crates/central/  recebe, aprova e guarda (usada pelo app)
  app/             Tauri e telas
  regras/          diagnósticos em TOML
```
Licença MIT (minha escolha): qualquer um usa e melhora. Nenhum código do Argus entra, porque a licença dele é AGPL-3.0.

## Como saber que funciona
- Teste para cada regra, com casos que devem e que não devem disparar.
- Um simulador com 13 PCs inventados, para testes e imagens do portfólio.
- Testes de falha: app fechado, rede caindo no meio do envio, mensagem inválida, PC não aprovado.
- Medição de peso do agente por 1 hora.
- Piloto: este PC, depois 1 notebook de 8 GB por alguns dias, e só então os outros.

## Ordem de construção
1. Agente como serviço, medindo e gravando no PC.
2. Conexão cifrada, aprovação e reenvio.
3. Regras de diagnóstico.
4. Telas.
5. Avisos.
6. Instalação, README e piloto.

## Riscos
- Sem assinatura digital, o antivírus ou o Windows pode desconfiar do executável.
- Se o endereço do PC do técnico mudar, os agentes perdem contato. O comando usa o nome do PC em vez do IP.
- Desgaste e temperatura de disco dependem do modelo. Lidos com sucesso em um SSD SATA e um NVMe.
