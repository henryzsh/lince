# Etapa 4: o aplicativo e as telas

> **For agentic workers:** execução nativa (superpowers:executing-plans), tarefa a tarefa.

**Goal:** o app do técnico: recebe os agentes, mostra a situação geral, explica cada PC em duas camadas e aprova PCs novos.
**Architecture:** `app/` é um programa Tauri que abre a `Central` e expõe poucos comandos. As telas são HTML, CSS e JS puros em `app/telas/`, sem etapa de compilação. `central::exemplo` cria os 13 PCs inventados.
**Tech Stack:** Tauri 2 (a 3 ainda é alfa), plugins single-instance e autostart.
**Spec:** `docs/superpowers/specs/2026-12-30-destoa-design.md`

## Global Constraints
- Camada simples sempre visível, "Detalhes técnicos" fechados.
- "Não medido" nunca vira "saudável".
- Estado sempre com forma e texto além da cor: losango = problema, quadrado = atenção, círculo = tudo certo.
- Todo texto que veio de um PC entra como texto, nunca como HTML. CSP sem nada de fora nem embutido.
- Fechar a janela deixa o app perto do relógio, recebendo.

## Decisões
- A lista mostra os títulos dos problemas; as duas camadas ficam na tela do PC. Com 13 PCs, repetir tudo na lista a deixaria longa demais.
- Tema claro e escuro, conforme o Windows.
- Ajustes não mostra opções de aviso ainda: elas chegam com os avisos, na etapa 5.
- `destoa --exemplo` abre com os PCs inventados, sem rede e sem tocar nos dados de verdade.

## Estados
- **Início:** carregando, erro, nenhum PC, só aguardando, tudo certo, com problemas, juntando dados, sem enviar, porta ocupada.
- **PC:** com problemas, sem problemas, juntando dados, sem enviar, sem falhas, componente não medido, removido enquanto a tela estava aberta.
- **Adicionar:** ninguém esperando, alguém esperando, comando copiado.
- **Ajustes:** ligado, desligado, falha ao mudar.

## Review Focus
1. Nome de PC ou programa com HTML: aparece como texto.
2. Lista atualiza enquanto a pessoa lê: detalhes abertos, foco e rolagem continuam.
3. Porta 4780 ocupada: o app avisa em vez de parecer que ninguém envia.
4. App aberto duas vezes: a segunda só mostra a primeira.
5. Remover PC pede confirmação, com "Cancelar" em foco.

## Tarefas
### 1. Dados das telas e PCs inventados: `central/src/lib.rs`, `central/src/exemplo.rs`
- [x] `Diagnostico` ganha `sinais`, `saude`, `faixa` (168 horas) e `ultimo`. Teste: os 13 PCs dão os diagnósticos esperados.
### 2. App: `app/src/main.rs`, `app/tauri.conf.json`, ícones
- [x] Comandos `estado`, `pc`, `aprovar`, `remover`, `convite`, `abre_com_windows`, `mudar_abertura`.
### 3. Telas: `app/telas/`
- [x] Rodar, fotografar claro, escuro e estreito, revisar e corrigir.
### 4. Conferir com o agente de verdade neste PC

## Verificado em 2026-12-30, no programa compilado
- [x] 51 testes; os 13 PCs inventados dão o diagnóstico esperado.
- [x] Claro, escuro e 480 px. Atualizar mantém detalhes abertos e foco. Remover pede confirmação, com foco em "Cancelar".
- [x] Agente real: instalar, conferir código, aprovar pela tela e ver o diagnóstico.
- [x] Fechar esconde e continua recebendo; abrir de novo mostra a mesma janela; porta ocupada avisa; "Abrir com o Windows" liga e desliga sem sobras.
- [x] Escondido, sem janela criada: 2,8 MB de memória própria.

## Pendente
- [ ] Clique no ícone perto do relógio e no menu dele: conferir à mão.
- [ ] Nome de PC com HTML: garantido pelo código (só textContent) e pela CSP, sem teste próprio.
- [ ] Ajustes dos avisos: etapa 5. Botão para pegar o `destoa-agente.exe`: etapa 6.
