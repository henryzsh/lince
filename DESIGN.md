# Lince: guia de design

## Produto
App de TI que acompanha PCs Windows escolhidos, mostra a saúde deles e explica por que travam. Código aberto.

## Público e voz
Dois públicos na mesma tela: quem usa o PC e quem conserta.
- **Camada simples, sempre visível:** o problema, o efeito e "O que fazer". Sem porcentagem, sigla de peça ou nome de arquivo (Word, não WINWORD). Na tela do próprio PC há números, CPU, GPU e o nome do .exe em letra menor, pedido do dono.
- **Detalhes técnicos, fechados:** confiança, números e passos do conserto.
- Português simples e direto. "Não medido" quando não há dado, nunca "saudável".

## Marca
- Nome: Lince. Símbolo: a cabeça do bicho, sem fundo atrás. Arquivos em `docs/marca`; o ícone do Windows, em todos os tamanhos, é o mesmo lince do topo do app, `lince-atencao.svg` (pedido do dono). No topo e em Sobre ela nunca muda; só no recado os olhos mostram o estado do PC. Ícones do Windows: `app/icons/gerar.py`.
- Verde dos olhos: na marca e, nas telas, só no que está escolhido, ligado ou certo. No claro ele é mais escuro (`#47760f`), para dar leitura.
- Cores: `cores()` em `app/src/telas/pecas.rs`, só claras por enquanto. Tudo em Segoe UI, sem negrito nos títulos; números grandes na versão leve.
- O vermelho só marca problema. O laranja claro no fundo de um número marca quem mais usa. Memória, disco, processador, rede e GPU têm cor própria.
- Ícones: Lucide, em `app/icons/lucide`.
- A janela nunca rola inteira: rolam a lista, o painel e as folhas de Adicionar, Componentes, Configurações e Sobre.
- Estado sempre com texto além da cor: bolinha vermelha = problema ou atenção, verde = tudo certo, vazada = juntando dados. No lince, a bolinha vermelha é uma notificação.

## Referências
- Plugged: janela própria, como um app.
- Argus: a estrutura da janela. Barra de título com busca, medidores com curva, tabela densa em grupos com células coloridas, painel à direita, barra de estado. O dono pediu o jeito dele também: tema claro neutro e limpo. Evitar: a marca, os textos e qualquer código (AGPL-3.0).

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
- 2026-12-31: a tela do próprio PC segue a organização do Argus, bem minimalista, pedido do dono. Substitui as três decisões de hoje sobre Uso agora, Peças e Falhas. Busca no meio do topo e, embaixo, links simples: Processos, Desempenho, Serviços, Inicialização, Conexões, Histórico, Componentes, Configurações e Sobre.
- 2026-12-31: Processos mostra a logo do próprio programa e as colunas CPU, Memória, Leitura, Gravação, Rede e GPU. A setinha abre as partes do programa.
- 2026-12-31: explicação só no clique. O problema aparece em uma linha no painel e no rodapé (escolha do Claude).
- 2026-12-31: Componentes mostra a saúde das peças, e Histórico junta as falhas (escolha do Claude).
- 2026-12-31: tema claro no padrão do Argus (cinza bem claro, azul só no escolhido, letras sem negrito), pedido do dono. Substitui as cores e a Bahnschrift nesta tela; `cores()` muda quando for para o Rust. Primeiro fica no padrão, depois melhoramos os detalhes.
- 2026-12-31: verde no lugar do azul, com o fundo branco mantido, para o dono ver como fica. Substitui "azul só no escolhido".
- 2026-12-31: o lince e a explicação vêm antes dos números, em Processos, e os olhos dele mostram como está o PC. Pedido do dono: o app é para pessoas não técnicas.
- 2026-12-31: depois do teste com dois agentes no papel de leigos: todo problema termina em uma ação, fechar um programa dá resposta, e o que pode atrapalhar o PC pergunta antes (escolha do Claude).
- 2026-12-31: MVP mais enxuto, pedido do dono: nem o técnico olha tudo. Saem Serviços, Conexões, o botão de grupo ou lista única, licença e diagnóstico em Sobre. Ficam sete telas: Processos, Desempenho, Inicialização, Histórico, Componentes, Configurações e Sobre.
- 2026-12-31: só tema claro por enquanto, pedido do dono. Substitui "tema escuro, conforme o Windows". A tela atualiza a cada 1 segundo e o histórico guarda 30 dias, sem ajuste.
- 2026-12-31: Sobre diz que está em beta, o ano, o site (em breve) e o repositório. Sem guia de boas-vindas por enquanto.
- 2026-12-31: bolinha vermelha em cima do lince e no rodapé, como notificação, pedido do dono: o quadradinho laranja não se entendia. Substitui losango e quadrado.
- 2026-12-31: cada problema conhecido traz "Como resolver", com passos e botão, pedido do dono. Depois do conserto, o Lince acompanha 7 dias antes de dizer se resolveu (escolha do Claude).
- 2026-12-31: Inicialização mostra todos os programas do PC, com uma chave em cada, pedido do dono: repetir o Gerenciador de Tarefas não justificava a tela.
- 2026-12-31: o lince padrão é o de "Seu PC pede atenção" (olhos meio abertos). No topo, em Sobre e nas perguntas é ele, sem bolinha e sem mudar; só o do recado muda com o problema. Pedido do dono.
- 2026-12-31: Sobre mostra site e GitHub em dois cartões com três atalhos cada, como o Argus, pedido do dono.
- 2026-12-31: com tudo certo, o recado não aparece em Processos; o rodapé já diz que o PC está bem. Pedido do dono.
- 2026-12-31: em Todos os PCs, cada cartão abre a lista dele, e o clique em um PC abre uma tela só daquele PC (uso, falhas, peças e conserto), pedido do dono. Só com o que o agente já envia (escolha do Claude).
- 2026-12-31: Processos em Rust, a primeira tela do protótipo. Os links mostram só o que já existe: Processos, Histórico (as falhas) e Componentes (as peças). Os outros entram um por vez.
- 2026-12-31: sem a coluna Rede por programa: o Windows só informa isso a quem é administrador. As colunas se chamam Leitura e Gravação, sem "de disco", porque o Windows conta junto o que não é disco (escolha do Claude).
- 2026-12-31: fechar um programa pergunta antes, pede como o X da janela e só força se a pessoa confirmar de novo. Peças do Windows, o antivírus da Microsoft e o Lince não têm o botão (escolha do Claude).
- 2026-12-31: os botões de "Como resolver" só fecham um programa, abrem uma tela das Configurações do Windows ou copiam o recado para o técnico. Reparar o Office e acompanhar 7 dias ficam para depois de testar em um Windows de verdade (escolha do Claude).
- 2026-12-31: as sete telas e Todos os PCs em Rust, pedido do dono: fazer tudo e ele testa na máquina dele. Os links mostram todas. Ajustes do técnico virou parte de Configurações.
- 2026-12-31: o histórico deste PC guarda uma medida por minuto por 7 dias, em um arquivo só dele, e as falhas vêm de 30 dias. O arquivo do agente só abre para administradores (escolha do Claude).
- 2026-12-31: Componentes completo, pedido do dono: Saúde das peças, Monitores, Bandeja do sistema e Limites. Os monitores vêm desligados, atualizam a cada 2 segundos e somem quando algo ocupa a tela inteira. O resumo do ícone usa a dica do próprio Windows (escolha do Claude).
- 2026-12-31: Inicialização desativa como o Gerenciador de Tarefas, sem apagar nada. Desativar o Lince ou a Segurança do Windows pergunta antes (escolha do Claude).
- 2026-12-31: Todos os PCs sem nenhum PC mostra o lince e os passos de Adicionar PC, com o convite, no lugar de uma mensagem com botão (pedido do dono; desenho do Claude).
- 2026-12-31: versão nova aparece em uma faixa em cima de qualquer tela, com Depois e Atualizar, e em um aviso do Windows por versão. Atualizar sempre pede um clique: o instalador ainda não tem assinatura digital (pedido do dono; desenho do Claude).
- 2026-12-31: depois do teste com dois clientes simulados e um colaborador: a busca acha o PC mesmo com um filtro ligado, o disco com defeito entra em Vale comprar sem sair de Fazer hoje, o Histórico diz em uma frase se o uso foi muito, e o plano de ação pode ser copiado (escolha do Claude).

## Em aberto
- O que evitar no visual?
