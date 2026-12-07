# Proposal

## Why

Buscar e copiar uma conta ainda exige mover o foco até um botão. A seleção inicial e os atalhos de teclado tornam a consulta cotidiana mais rápida, incluindo a cópia explícita do próximo código da conta escolhida.

## What Changes

- Destacar o primeiro resultado ao abrir/reabrir a lista ou alterar o filtro; manter um destaque navegável com ↑/↓ na ordem visível, sem circular nas extremidades.
- Usar Enter na busca ou no cartão focado para executar a mesma cópia do botão Copiar, inclusive com um único resultado.
- Usar Shift+Enter ou Shift+clique em Copiar para copiar o próximo código da conta selecionada: próximo período TOTP ou geração HOTP com incremento persistido.
- Apresentar destaque, instruções e identificação acessível da seleção, preservando as ações de botões e formulários.
- Preservar os controles nativos de sessão, Keychain e clipboard. Esta mudança não amplia compatibilidade de backups nem afirma paridade integral com o upstream.

## Capabilities

### New Capabilities

- `account-keyboard-navigation`: seleção dos resultados, navegação por teclado e cópia atual/próxima da conta selecionada.

### Modified Capabilities

Nenhuma especificação principal arquivada existe neste repositório. Os novos requisitos complementam as capacidades da mudança inicial, que continua aberta para verificações nativas independentes.

## Impact

Afeta a apresentação Vue, o comando específico de cópia e seu caso de uso Rust, testes e guia de uso. Sem novas dependências, migração de dados ou alteração de versão/publicação. Cálculo OTP, persistência HOTP e escrita no clipboard continuam no backend; nenhum seed ou próximo código é devolvido pelo comando de cópia.
