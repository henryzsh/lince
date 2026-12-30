# Etapa 6: janela no estilo do Argus e instalador

**Goal:** o app parece um programa, não uma página, e se instala com um arquivo só.
**Spec:** `docs/superpowers/specs/2026-12-30-destoa-design.md`; visual em `DESIGN.md`.

## Estados da janela
Sem PC; só PCs esperando; com problema; tudo certo; juntando dados; PC sem enviar; PC removido; busca sem resultado; porta ocupada; erro ao carregar; exemplo; claro e escuro; 900 e 1280 px.

## Tarefas
- [x] Barra de título própria, busca (Ctrl+F), medidores, lista em grupos, painel, barra de estado.
- [x] Setas movem a escolha, Esc fecha o painel, atalhos de navegador desligados.
- [x] `instalador.cmd`: app e agente em um instalador NSIS, em português, para todos os usuários.
- [x] Firewall: porta 4780, só para o `destoa.exe`, só em redes privadas e de domínio. Desinstalar apaga a regra e os registros.
- [x] Agente mudou para `Arquivos de Programas\Destoa Agente`: na pasta do app, `remover` apagaria o app.
- [x] README e licença MIT.

## Verificado em 2026-12-30
- 58 testes. Telas fotografadas no programa real, claro, escuro e 900 px.
- Botões de minimizar, maximizar e fechar; busca, setas e foco.
- Instalador gerado (2,6 MB). Ciclo completo neste PC: instalar, abrir, agente entra e sai sem apagar o app, instalar por cima, desinstalar. Saem firewall, atalho e registros; os dados do app ficam.
- Fechar no X avisa uma única vez que o app continua aberto. "Sair" no ícone encerra (conferido pelo dono).

## Pendente
- [ ] Arrastar a janela pela barra e redimensionar pelas bordas: conferir à mão.
- [ ] Piloto com dois PCs na rede.
