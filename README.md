<img src="docs/marca/lince.svg" width="96" alt="">

# Lince

Monitor de PCs Windows para quem cuida da TI. Mostra a saúde de cada máquina, explica por que ela trava e avisa quando aparece um problema.

![Tela do próprio PC: o lince avisa que o Word trava muito e, embaixo, os programas abertos com o que cada um usa](docs/imagens/este-pc.png)

![Todos os PCs do técnico, agrupados por gravidade, com cartões no topo que abrem listas e o plano de ação ao lado](docs/imagens/inicio.png)

![Um PC aberto pelo técnico: o uso de memória em 24 horas e, ao lado, a causa e o conserto](docs/imagens/pc.png)

As imagens usam dados inventados. Para ver o app assim: `lince.exe --exemplo`.

## O que ele faz
- **Cada um vê o que é seu.** Quem usa o PC abre o Lince e vê só a própria máquina, ao vivo, com os programas abertos e o que cada um usa. O técnico vê todas.
- **Explica em duas camadas.** O problema e o que fazer, em português simples. A causa, os números e os passos do conserto ficam em "Detalhes técnicos".
- **Ajuda a resolver.** Cada problema conhecido traz os passos do conserto. Antes de fechar um programa, o Lince pergunta, e ele nunca oferece fechar o Windows nem o antivírus da Microsoft.
- **Diz o que não sabe.** Cada causa vem marcada como confirmada, provável ou sem causa clara. O que não foi medido aparece como "não medido".
- **Controla o que abre com o PC.** Uma lista com todos os programas e uma chave em cada um. Desativar não desinstala.
- **Mostra o histórico.** Uso das últimas 24 horas ou dos últimos 7 dias, e as falhas de 30 dias.
- **Fica à vista, se você quiser.** Uma janelinha na área de trabalho ou ao lado do relógio mostra CPU e memória sem abrir o Lince.
- **Avisa pelo Windows.** Disco com defeito, tela azul, pouco espaço, programa que trava sempre, memória no limite. O mesmo problema não repete por 7 dias.
- **Pesa pouco.** Nos testes, o agente usou cerca de 2 MB de memória própria. Ele mede uma vez por minuto.
- **Fica na sua rede.** Não há nuvem, conta nem telemetria.

## Como funciona
Um agente roda como serviço em cada PC e envia as medições, cifradas, para o app no PC do técnico. O app só aceita os PCs que o técnico aprovou. Se o app estiver fechado, cada PC guarda até 14 dias de medições e envia depois.

## Instalar
É o mesmo `Lince_x.y.z_x64-setup.exe` em todos os PCs. Ele pede administrador.

1. **No PC do técnico:** marque "Este é o PC do técnico". Ele libera a porta 4780 só em redes privadas e de domínio.
2. **Nos outros PCs:** cole o convite que aparece em **Adicionar PC**, no Lince do técnico. Confira o código e aprove.

Se a rede do PC do técnico estiver marcada como **Pública**, o Windows bloqueia os outros PCs. Na rede da empresa, mude para **Particular** em Configurações > Rede e Internet.

Sem convite, o Lince só mostra os dados do próprio PC e não envia nada.

Ao fechar a janela, o Lince continua aberto perto do relógio, para guardar o histórico e avisar. Dá para desligar isso em **Configurações**.

Para instalar sem janelas: `/S /TECNICO=1` ou `/S /CONVITE="NOME CHAVE"`. O código do PC fica em `C:\Program Files\Lince\instalacao.txt`.

O instalador não tem assinatura digital. O Windows pode mostrar um aviso, e um PC com o Controle Inteligente de Aplicativos ligado pode bloquear o Lince.

Para remover, use Aplicativos instalados, nas Configurações do Windows. Isso apaga também o agente e as medições guardadas naquele PC.

Funciona em Windows 11 de 64 bits. No Windows 10 deve funcionar, mas ainda não foi testado.

## Privacidade
**Coleta:** uso de memória, disco e processador; nomes dos programas que mais consomem, que travam e que abrem com o Windows; saúde das peças; falhas registradas pelo Windows; nome do PC.

**Fica só no PC:** a lista completa de programas abertos, lida só com a janela do Lince aberta; a lista de programas instalados; e o uso do PC, incluindo rede e placa de vídeo, guardado a cada minuto por 7 dias.

**Não coleta:** sites, títulos de janelas, arquivos, teclas nem a tela.

Instale só com a autorização da empresa, e avise quem usa o PC.

## Melhorar as regras
Os diagnósticos ficam em arquivos de texto na pasta [`regras`](regras/LEIA-ME.md). Dá para criar ou corrigir uma regra sem saber Rust. Cada uma traz exemplos de quando deve e não deve disparar, e os testes conferem.

## Compilar
Precisa de [Rust](https://rustup.rs), das Build Tools da Microsoft com C++ e, só para o instalador, do [NSIS 3](https://nsis.sourceforge.io).

```
cargo test --workspace
cargo run -p lince -- --exemplo
.\instalador.cmd
```

## Situação
Versão 0.1.0. Testado em um PC só. Os limites das regras ainda precisam de ajuste com máquinas reais.

## Licença
[MIT](LICENSE)
