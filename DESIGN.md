# Lince: guia de design

## Produto
App de TI que acompanha PCs Windows escolhidos, mostra a saúde deles e explica por que travam. Código aberto.

## Público e voz
Dois públicos na mesma tela: quem usa o PC e quem conserta.
- **Camada simples, sempre visível:** o problema, o efeito e "O que fazer". Sem porcentagem, sigla de peça ou nome de arquivo (Word, não WINWORD). Em "Uso agora" há números, sempre com a palavra embaixo.
- **Detalhes técnicos, fechados:** confiança, números e passos do conserto.
- Português simples e direto. "Não medido" quando não há dado, nunca "saudável".

## Marca
- Nome: Lince. Símbolo: a cabeça do bicho, sem fundo atrás. Arquivos em `docs/marca`; até 32 px, usar `lince-pequeno.svg`. Ícones do Windows: `app/icons/gerar.py`.
- Verde dos olhos: só na marca, nunca nas telas.
- Cores: `cores()` em `app/src/telas/pecas.rs`, claras e escuras. Títulos em Bahnschrift, texto em Segoe UI.
- O vermelho e o amarelo só marcam problema. Memória, disco, processador e rede têm cor própria.
- Ícones: Lucide, em `app/icons/lucide`.
- A janela nunca rola inteira: rolam a lista, o painel e as folhas de Adicionar e Ajustes.
- Estado sempre com forma e texto além da cor: losango = problema, quadrado = atenção, círculo = tudo certo, círculo vazado = juntando dados.

## Referências
- Plugged: janela própria, como um app.
- Argus: a estrutura da janela. Barra de título com busca, medidores com curva, tabela densa em grupos com células coloridas, painel à direita, barra de estado. Evitar: as cores e a marca dele, e qualquer código (AGPL-3.0).

## Decisões
- 2026-12-30: logo "Fora da fila" e duas camadas na mesma tela, escolhidos pelo dono.
- 2026-12-30: a lista mostra só os títulos dos problemas; as duas camadas ficam no painel do PC (escolha do Claude).
- 2026-12-30: tema escuro, conforme o Windows (escolha do Claude).
- 2026-12-30: estrutura de janela inspirada no Argus, no lugar de páginas com menu no topo. O dono achou que parecia página web.
- 2026-12-30: sem PC escolhido, o painel mostra o plano de ação (escolha do Claude).
- 2026-12-30: nome Lince e o bicho como símbolo, sem fundo, escolhidos pelo dono. Substitui "Fora da fila".
- 2026-12-30: telas em Rust no lugar de HTML, pedido do dono por causa da memória (176 MB para cerca de 45 MB).
- 2026-12-30: "Este PC" para todos, "Todos os PCs" só para o técnico, pedido do dono.
- 2026-12-30: cartão de problema sem contorno colorido; a forma ao lado do título já diz a gravidade (escolha do Claude).
- 2026-12-30: "Este PC" dividido em Resumo, Uso agora, Peças e Falhas. O dono achou que tudo junto assustaria quem não é da área. O Resumo não tem porcentagem: Tranquilo, Alto (70% ou mais) e No limite (acima de 90%).
- 2026-12-31: "Este PC" sem Resumo, só Uso agora, Peças e Falhas, abrindo em Uso agora. Pedido do dono. Substitui a divisão de 2026-12-30.
- 2026-12-31: "Uso agora" segue a estrutura do Argus, com números, ícone e disco de cada programa e os dados da máquina. A palavra (Tranquilo, Alto, No limite) fica embaixo do número, e o aviso com "O que fazer" abre o painel.
- 2026-12-31: a aba "Este PC" aparece só para o técnico. Para os outros, as partes ficam na barra de título. O nome da máquina vai para o painel.
- 2026-12-31: protótipo em `docs/prototipo/este-pc.html`, com as medidas e o que falta ler.

## Em aberto
- O que evitar no visual?
