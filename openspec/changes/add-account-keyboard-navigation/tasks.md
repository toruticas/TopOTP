# Tasks

## 1. Cópia nativa do próximo código

- [x] 1.1 Estender o caso de uso/comando de cópia para próximo TOTP/HOTP e verificar vetores, período personalizado, falha de persistência, cópia atual e revogação antes do clipboard com testes Rust sintéticos.

## 2. Navegação e apresentação

- [x] 2.1 Implementar destaque inicial, reset de busca/abertura e navegação ↑/↓ com seleção acessível e foco preservado; verificar ordem, extremidades, ausência de resultados e atualizações nos testes Vue.
- [x] 2.2 Ligar Enter/Shift+Enter e Shift+clique às cópias atual/próxima, preservando botões/formulários e bloqueando composição/repetição/estado indisponível; verificar IDs, intenção e ausência de consumo HOTP passivo nos testes Vue.
- [x] 2.3 Documentar atalhos, próximo período TOTP e incremento HOTP no guia de uso e verificar consistência com os comportamentos testados.

## 3. Integração e evidências

- [x] 3.1 Executar typecheck, lint, formatação, suites frontend/Rust e validação OpenSpec estrita; registrar resultados e limites de verificação sem concluir pendências nativas da mudança inicial.

## Evidências

- Em 30/11/2026, passaram 100 testes: 61 unitários Rust, 1 de interoperabilidade, 32 frontend e 6 E2E no WKWebView. Foram acrescentados 11 testes Rust, 15 frontend e 1 E2E. Typecheck, ESLint, Prettier, rustfmt, Clippy com warnings negados, build frontend, `git diff --check` e validação OpenSpec estrita passaram.
- Regressões cobrem próximo TOTP com algoritmos/períodos e fronteiras de tempo, consumo HOTP único, falha/esgotamento de contador, revogação/expiração durante leitura/persistência, limpeza do clipboard e rejeição de pedidos antigos sem revogar a sessão nova. Testes de UI cobrem filtro, ordem/foco, reabertura, composição, modificadores, repetição de Enter, controles/formulários e operações pendentes.
- A primeira execução E2E encontrou uma limitação do provider embedded 1.5.0: seu `dispatch_key_event` omite os modificadores das teclas especiais. O harness envia um `KeyboardEvent` completo para Shift+Enter ao WKWebView, sem alterar o runtime. A suíte passou novamente após o ajuste e após os últimos ajustes visuais/de repetição. A captura sintética está em `.artifacts/e2e/keyboard-navigation.png`.
- Autenticação, armazenamento e clipboard E2E são sintéticos; os testes Rust de cópia também usam adaptadores simulados. Foi gerado somente o executável exclusivo de testes e o frontend. Não houve acesso ao cofre pessoal, pacote de distribuição ou publicação. As verificações de hardware/VoiceOver da mudança inicial continuam abertas; esta mudança permanece disponível para revisão, sem arquivamento automático.

## Workflow follow-up

- Arquivar esta mudança somente após a revisão do comportamento entregue. As verificações manuais de hardware da mudança inicial continuam independentes.
