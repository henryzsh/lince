# Regras de diagnóstico

Cada `[[regra]]` diz: **se** o PC mostra estes sinais, o problema é este. Dá para corrigir uma sem saber Rust. Regra nova precisa também de uma linha em `peca_da_regra` (`app/src/telas/componentes.rs`), que diz a peça; se não souber, peça ajuda no pull request, e rode `cargo test --workspace`. Depois de mudar, rode `cargo test -p lince-central`: o teste usa os exemplos da própria regra e diz o nome da que estiver errada.

```toml
[[regra]]
id = "falta-memoria"              # único, não muda depois de publicado
alvo = "pc"                       # pc, disco, volume, programa ou evento
nivel = "problema"                # problema ou atencao
quando = "comprar"                # hoje, sem_gastar ou comprar
confianca = "provavel"            # confirmado, provavel ou sem_causa_clara
se = ["memoria_cheia_pct > 20", "memoria_gb <= 8"]   # todas precisam valer
piora = ["memoria_cheia_pct > 60"]                   # opcional: vira "problema"
cede_para = ["outra-regra"]       # opcional: cala-se se a outra disparou no mesmo alvo
acao = "Pôr mais memória"         # opcional: entra no plano de ação
compra = "Pente de memória"        # opcional: com "hoje" ou "sem_gastar", põe isto também em Vale comprar
aviso = "memoria"                 # opcional: manda notificação. Tipos: disco, espaco, tela_azul, hardware, programas, memoria, quedas
avisa_se = ["minutos_medidos >= 480"]                # opcional: só avisa se isto também valer
gravidade = "memoria_cheia_pct"   # opcional: sinal ou número. Se dobrar, avisa de novo antes dos 7 dias
titulo = "Falta memória"
simples = "Para quem usa o PC, sem jargão nem números técnicos."
faca = "O que a pessoa pode fazer."                  # opcional
porque = "Para o técnico: passou de 90% em {memoria_cheia_pct}% do tempo[, pior {memoria_hora}]."
passos = ["Passo 1", "Passo 2"]
dispara = [{ memoria_cheia_pct = 35, memoria_gb = 8 }]       # exemplos em que deve valer
nao_dispara = [{ memoria_cheia_pct = 35, memoria_gb = 16 }]  # e em que não deve
```

- **Comparações:** `>`, `>=`, `<`, `<=`, `=`, `!=` e `sinal nao_medido`. Em sinais de sim ou não: `= sim` ou `= nao`.
- **Não medido:** um sinal que o PC não informou nunca satisfaz uma comparação. A regra simplesmente não dispara.
- **Textos:** `{sinal}` mostra o valor; `{sinal|vez|vezes}` mostra "1 vez" ou "3 vezes"; `[trecho {sinal}]` some se o sinal faltar.
- **Confiança:** use `confirmado` só quando o próprio Windows aponta o componente.
- **Linha do tempo** (`alvo = "evento"`): vale a primeira regra que servir. Não usa `nivel`, `quando`, `acao`, `faca` nem `passos`.
- Nomes de programas e códigos de tela azul ficam em `nomes.toml`.

## Sinais
Contagens e porcentagens são dos últimos 7 dias. "% do tempo" só existe com pelo menos 1 hora medida.

| pc | O que é |
|---|---|
| `memoria_cheia_pct`, `disco_ocupado_pct`, `processador_alto_pct` | % do tempo acima de 90% |
| `memoria_hora`, `disco_hora`, `processador_hora` | "por volta das 14h", quando mais acontece |
| `memoria_programa`, `processador_programa` | Quem mais usa nessas horas |
| `memoria_gb`, `memoria_padrao`, `encaixes_livres` | Tamanho, DDR4 ou DDR5, encaixes vazios |
| `memoria_esgotada`, `memoria_esgotada_quem` | Vezes que o Windows ficou sem memória e com quais programas |
| `windows_em_hd` | sim ou nao |
| `erros_disco`, `erros_disco_codigo` | Erros de leitura e o mais recente |
| `telas_azuis`, `tela_azul_codigo`, `tela_azul_nome`, `tela_azul_suspeito` | Quantidade e dados da mais recente |
| `erros_hardware`, `erros_hardware_codigo`, `erros_hardware_corrigidos` | Erros WHEA graves e os que o hardware corrigiu |
| `video_reiniciou` | Vezes que o driver de vídeo reiniciou |
| `quedas`, `quedas_com_botao`, `quedas_sem_botao` | Quedas sem desligamento normal e sem tela azul |
| `minutos_medidos` | Minutos com medição |
| `inicia_com_windows`, `inicia_lista` | Programas que abrem com o Windows |
| `ligado_dias` | Dias desde a última inicialização completa |
| `tem_bateria`, `bateria_pct` | sim, se for notebook; carga atual comparada com a de fábrica |

| disco | |
|---|---|
| `disco_nome`, `disco_ssd` | Modelo; sim ou nao |
| `disco_situacao`, `disco_gravidade` | saudavel, alerta ou falha; o mesmo em número: 0, 1 ou 2 |
| `disco_desgaste`, `disco_temperatura` | % da vida gasta; °C |

| volume | |
|---|---|
| `espaco_letra`, `espaco_livre_pct`, `espaco_livre_gb` | |

| programa | |
|---|---|
| `programa_nome`, `programa_modulo` | Nome; peça que mais falhou |
| `programa_falhas` | Vezes que travou ou fechou com erro |
| `programa_memoria_cheia_pct` | % das falhas medidas que tinham memória acima de 90% nos 10 minutos anteriores |

| evento | |
|---|---|
| `evento_tipo` | programa, memoria_esgotada, tela_azul, hardware, video, disco ou queda |
| `evento_programa`, `evento_verbo` | "Excel", "parou de responder" |
| `evento_codigo`, `evento_modulo`, `evento_botao` | Como o Windows registrou |
| `evento_memoria`, `evento_processador`, `evento_disco` | Pico em % nos 10 minutos anteriores |
| `evento_quem` | Quem mais ocupava memória |
| `evento_tela_nome`, `evento_tela_suspeito` | Dados do código da tela azul |
