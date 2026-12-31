# Etapa 7: Lince, telas em Rust

**Meta:** trocar o nome para Lince, aposentar as telas em HTML e ter um instalador só para o técnico e para os outros PCs.

**Por quê:** a janela em HTML gasta 176 MB, quase tudo do navegador embutido. O protótipo em Rust gastou de 28 a 45 MB.

**Desenho**
- `app` vira um programa GPUI (`gpui-kit`, Apache-2.0). Sai o Tauri, o Node e o HTML.
- **Este PC:** todos veem. Medidas ao vivo, saúde das peças e o que travou, com as mesmas regras do diagnóstico. Só mede com a janela aberta e só lê a própria máquina.
- **Todos os PCs, Adicionar PC e Ajustes:** só no PC do técnico. Quem decide é o instalador (`HKLM\Software\Lince`, valor `Tecnico`), que precisa de administrador.
- No PC do técnico, fechar a janela a destrói e o programa segue perto do relógio. Nos outros, fechar encerra.
- **Instalador:** NSIS próprio. Marcado "PC do técnico": libera a porta 4780. Desmarcado: pede o convite e instala o agente.

**Não pode mudar:** aprovação por código, busca, plano de ação, aviso com clique, uso por teclado, tema claro e escuro, "não medido" quando falta dado, texto vindo de PC nunca vira comando.

**Tarefas**
- [x] Motor: `diagnosticar_historico`, e o agente também como biblioteca.
- [x] App: papel, instância única, bandeja, avisos, abrir com o Windows.
- [x] Telas.
- [x] Instalador.
- [x] Testes, fotos, README, DESIGN.

**Verificado em 2026-12-30, neste PC**
- 60 testes passam. Todas as telas fotografadas, claras e escuras, em 1280 e 900 px.
- Memória própria: 12 MB em segundo plano sem ter aberto a janela, de 36 a 49 MB com ela, 39 MB depois de fechar. Abrir e fechar 6 vezes não aumentou.
- Segunda abertura e endereço `lince:` caem no programa já aberto. Sem o papel de técnico, só existe "Este PC", e fechar encerra.
- Porta ocupada aparece no rodapé. Página do instalador vista numa cópia sem administrador.
- Ciclo real do instalador, sem janelas: técnico, por cima com o app aberto (recusa sem mexer em nada), convite errado, convite certo, aprovação, medições chegando em 10 s, atualização mantendo o código e a aprovação, desinstalação sem sobras. Agente: 2,2 MB.
- Rede marcada como Pública: o Windows pergunta se libera o Lince. Orientação no README.

**Pendente**
- Clicar pelas páginas do instalador até o fim; o ciclo foi sem janelas.
- Clicar numa notificação e no ícone perto do relógio, na versão nova.
- Leitor de tela e telas com escala acima de 100%.
- Controle Inteligente de Aplicativos: ligado neste PC, bloqueou uma peça da compilação de teste (`cargo check` em debug). Pode bloquear o Lince em outros PCs, porque ele não tem assinatura.
- Piloto com dois PCs.
