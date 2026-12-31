# Como colaborar

Obrigado pelo interesse. O Lince é aberto, e toda sugestão é bem-vinda, com ou sem código. O projeto é todo em português simples: código, commits e textos de tela.

## Antes de começar

- **Mudança pequena** (texto, regra, correção com teste): pode abrir o pull request direto.
- **Tela nova, dado novo coletado ou mudança na rede:** conte antes em [Ideias](https://github.com/henryzsh/lince/discussions/categories/ideas), para não perder trabalho.
- O Lince não coleta sites, títulos de janelas, arquivos, teclas nem a tela. Isso não muda.

## Enviar uma mudança

1. Faça um fork do projeto e crie uma branch com um nome que diga o que a mudança faz.
2. Mude, teste e abra o pull request para a `main`, contando o que muda para quem usa.
3. O Henry revisa e decide se entra.

O que você enviar fica sob a mesma licença do projeto, a [MIT](LICENSE).

## Rodar sem mexer no Lince instalado

Precisa do Rust 1.92 ou mais novo e das Build Tools da Microsoft com C++.

O jeito mais seguro é `cargo run -p lince -- --exemplo`: dados inventados, sem fechar programas nem mudar ajustes.

Com o Lince instalado e aberto, `cargo run -p lince` só chama a janela dele e sai. Para abrir uma cópia separada:

```powershell
$env:USERNAME = "dev"                        # deixa abrir ao lado do instalado
$env:LINCE_DADOS = "$env:TEMP\lince-dev"     # outra pasta de dados
$env:LINCE_TECNICO = "1"                     # abre como PC do técnico (opcional)
$env:LINCE_ESCUTA = "127.0.0.1:4781"         # outra porta, só neste PC
cargo run -p lince
```

Feche esse terminal depois, para as variáveis não ficarem valendo. A cópia ainda divide com o instalado os ajustes da conta (`HKCU\Software\Lince`) e o clique nos avisos do Windows passa a abrir a cópia, até o Lince instalado ser aberto de novo.

Para testar o envio sem instalar o serviço: `cargo run -p lince-agente -- testar PASTA 60 127.0.0.1:4781 CHAVE`. A chave é a segunda parte do convite, na tela Adicionar PC.

## Onde fica cada coisa

| Quero mudar | Onde |
| --- | --- |
| Quando um problema aparece e o que ele diz | `regras`, com o guia em [`regras/LEIA-ME.md`](regras/LEIA-ME.md) |
| O que é medido em cada PC e o envio | `crates/agente` |
| O formato do que é enviado e a cifra | `crates/comum` |
| O que o técnico recebe, guarda e diagnostica | `crates/central` |
| As telas, os avisos e a atualização | `app` |

Uma medição sai do agente (`ciclo.rs`), vai para um arquivo do dia (`fila.rs`), é enviada (`envio.rs`), entra no banco do técnico (`central/src/lib.rs`), vira sinais (`sinais.rs`), passa pelas regras (`regras.rs`) e chega às telas por `app/src/dados.rs`.

**Regra nova:** diga também a peça dela em `peca_da_regra` (`app/src/telas/componentes.rs`), senão um teste avisa. Os passos com botão, que são opcionais, ficam em `app/src/telas/solucoes.rs`.

**Dado novo enviado:** se um app antigo não entender o registro, suba `VERSAO` em `crates/comum/src/lib.rs`. Um teste lembra.

## Textos e telas

- **Primeiro o simples:** o problema, o efeito e o que fazer, em palavras de quem não é da área. Causa, números e passos do conserto ficam em "Detalhes técnicos".
- **Só tema claro** por enquanto. As cores ficam em `cores()`, em `app/src/telas/pecas.rs`.
- **Cor tem sentido:** vermelho é problema, verde é certo ou escolhido, laranja claro é quem mais usa. Cada estado leva também um texto, nunca só a cor.
- **O lince** não muda na logo, no ícone nem no topo. Só no aviso de problema os olhos mudam. Os desenhos ficam em `docs/marca`, e os ícones das telas são do Lucide.
- **Quem fecha ou muda algo é a pessoa:** o que pode atrapalhar o PC pergunta antes.

## Antes de enviar

- `cargo test --workspace --locked` precisa passar. O teste `le_este_pc` pede memória e disco informados pelo Windows e pode falhar em máquina virtual.
- Lógica nova leva um teste.
- **Não rode o `rustfmt`:** as telas usam linhas longas de propósito, e ele mudaria quase tudo.
- O que não foi medido é `None` e aparece como "Não medido", nunca como zero nem como "bom".

O GitHub testa e gera o instalador a cada envio, em cerca de 30 minutos.
