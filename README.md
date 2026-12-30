# Destoa

Monitor de PCs Windows para quem cuida da TI. Mostra a saúde de cada máquina, explica por que ela trava e avisa quando aparece um problema.

![Lista de PCs agrupada por gravidade, com medidores no topo e o plano de ação ao lado](docs/imagens/inicio.png)

![PC escolhido no tema escuro, com a causa em linguagem simples e os detalhes técnicos abertos](docs/imagens/pc-escuro.png)

As imagens usam dados inventados. Para ver o app assim: `destoa.exe --exemplo`.

## O que ele faz
- **Explica em duas camadas.** O problema e o que fazer, em português simples. A causa, os números e os passos do conserto ficam em "Detalhes técnicos".
- **Diz o que não sabe.** Cada causa vem marcada como confirmada, provável ou sem causa clara. O que não foi medido aparece como "não medido".
- **Avisa pelo Windows.** Disco com defeito, tela azul, pouco espaço, programa que trava sempre, memória no limite. O mesmo problema não repete por 7 dias.
- **Pesa pouco.** O agente usou cerca de 2 MB de memória própria nos testes. Ele mede uma vez por minuto.
- **Fica na sua rede.** Não há nuvem, conta nem telemetria.

## Como funciona
Um agente roda como serviço em cada PC e envia as medições, cifradas, para o app no PC do técnico. O app só aceita os PCs que o técnico aprovou. Se o app estiver fechado, cada PC guarda até 14 dias de medições e envia depois.

## Instalar
1. No PC do técnico, rode o `Destoa_x.y.z_x64-setup.exe`. Ele libera a porta 4780 só em redes privadas e de domínio.
2. No Destoa, abra **Adicionar PC** e siga os três passos em cada máquina.

O instalador não tem assinatura digital, então o Windows pode mostrar um aviso na primeira vez.

Para tirar o agente de um PC, use o mesmo arquivo `destoa-agente.exe` que você copiou. Na pasta dele, no Terminal como administrador:

```
.\destoa-agente.exe remover
```

Isso apaga o serviço e as medições guardadas naquele PC.

Funciona em Windows 11 de 64 bits. No Windows 10 deve funcionar, mas ainda não foi testado.

## Privacidade
**Coleta:** uso de memória, disco e processador; nomes dos programas que mais consomem, que travam e que abrem com o Windows; saúde das peças; falhas registradas pelo Windows; nome do PC.

**Não coleta:** sites, títulos de janelas, arquivos, teclas nem a tela.

Instale só com a autorização da empresa, e avise quem usa o PC.

## Melhorar as regras
Os diagnósticos ficam em arquivos de texto na pasta [`regras`](regras/LEIA-ME.md). Dá para criar ou corrigir uma regra sem saber Rust. Cada uma traz exemplos de quando deve e não deve disparar, e os testes conferem.

## Compilar
Precisa de [Rust](https://rustup.rs), das Build Tools da Microsoft com C++ e, só para o instalador, de Node.

```
cargo test --workspace
cargo run -p destoa -- --exemplo
.\instalador.cmd
```

| Pasta | O que tem |
|---|---|
| `crates/agente` | Serviço que mede e envia |
| `crates/central` | Recebe, guarda, diagnostica e decide os avisos |
| `crates/comum` | Formato dos dados e conexão cifrada |
| `app` | Aplicativo do técnico (Tauri) |
| `regras` | Diagnósticos |

## Situação
Versão 0.1.0. Testado em um PC só. Os limites das regras ainda precisam de ajuste com máquinas reais.

## Licença
[MIT](LICENSE)
