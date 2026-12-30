# Destoa: guia de design

## Produto
App de TI que acompanha PCs Windows escolhidos, mostra a saúde deles e explica por que travam. Código aberto.

## Público e voz
Dois públicos na mesma tela: quem usa o PC e quem conserta.
- **Camada simples, sempre visível:** o problema, o efeito e "O que fazer". Sem porcentagem, sigla de peça ou nome de arquivo (Word, não WINWORD).
- **Detalhes técnicos, fechados:** confiança, números e passos do conserto.
- Português simples e direto. "Não medido" quando não há dado, nunca "saudável".

## Marca
- Logo "Fora da fila": oito peças alinhadas e uma que saiu do lugar. Até 24 px, a versão de 4 peças. Ícones: `app/icons/gerar.ps1`.
- Cores e fontes: variáveis no `:root` de `app/telas/estilo.css`, claras e escuras. Títulos em Bahnschrift, texto em Segoe UI.
- O vermelho só marca problema.
- Estado sempre com forma e texto além da cor: losango = problema, quadrado = atenção, círculo = tudo certo, círculo vazado = juntando dados.

## Referências
- Plugged: janela própria, como um app.
- Argus: ideias de design. Não copiar código (AGPL-3.0).

## Decisões
- 2026-12-30: logo "Fora da fila" e duas camadas na mesma tela, escolhidos pelo dono.
- 2026-12-30: a lista mostra só os títulos dos problemas; as duas camadas ficam na tela do PC (escolha do Claude).
- 2026-12-30: tema escuro, conforme o Windows (escolha do Claude).

## Em aberto
- O que evitar no visual?
