# Proposal

## Why

TopOTP precisa estar disponível sem procurar o ícone da barra de menus e poder iniciar quando o usuário entra no macOS. Uma nova abertura deve trazer o processo existente, inclusive quando duas aberturas acontecem simultaneamente.

## What Changes

- Adicionar atalho global configurável/desativável, com padrão `Control+Alt+Super+KeyT` (⌃⌥⌘T) e erro visível quando o registro não for possível.
- Centralizar a abertura pelo atalho, Spotlight, menu e segunda execução, sem iniciar autenticação ou alternar para oculto quando o painel já estiver aberto.
- Reforçar a instância única por usuário/identidade do app antes de acessar o cofre, preservando isolamento entre produção, desenvolvimento e E2E.
- Adicionar Configurações acessíveis bloqueado, com captura do atalho e opção de iniciar ao entrar no macOS, desativada por padrão.
- Usar o estado real do macOS para mostrar ativação, desativação, necessidade de aprovação e indisponibilidade do início automático.

## Capabilities

### New Capabilities

- `launcher-integration`: invocação global, encaminhamento à instância existente e início de sessão configurável.

### Modified Capabilities

Nenhuma especificação principal arquivada existe. Os requisitos complementam o shell da mudança inicial e preservam a navegação de contas já implementada. Não há alteração de formatos de backup ou promessa de paridade integral com a extensão.

## Impact

Afeta o bootstrap Tauri, adaptadores macOS, casos de uso/contratos de preferências não secretas e apresentação Vue. Adiciona o plugin Rust oficial de atalho global e bindings ServiceManagement, e substitui o plugin de instância única por lease/canal privado, sem permissões genéricas no renderer. Não altera versão, Keychain, formato de contas ou publicação. A combinação padrão evita atalhos comuns documentados, mas não garante ausência de conflitos com todos os aplicativos/configurações locais.
