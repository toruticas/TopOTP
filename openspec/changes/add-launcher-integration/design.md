# Design

## Context

O shell já usa o plugin single-instance primeiro e trata `RunEvent::Reopen`. Seu método de abertura posiciona o painel em pontos AppKit e dá foco. A implementação macOS do plugin 2.5.3 usa um socket criado assincronamente e não impede todo segundo escritor em caso de corrida/falha de bind. Veja [proposal.md](proposal.md) para motivação.

## Goals / Non-Goals

**Goals:**

- Abrir o painel existente sem alterar autorização do cofre e sem permitir dois escritores por identidade/usuário.
- Preferências pequenas, não secretas e nativas, com falhas de registro/persistência visíveis e comportamento testável por adaptadores.
- Respeitar escolhas do usuário em Itens de Início de Sessão, sem reativação automática.

**Non-Goals:**

- Capturar teclado de forma genérica, executar comandos arbitrários ou oferecer atalhos globais de cópia/exportação.
- Autenticar automaticamente, iniciar antes do login, instalar daemon privilegiado ou habilitar login no sistema do desenvolvedor durante testes.
- Gerar/publicar novos DMGs, alterar seeds/contadores/importações ou encerrar processos pessoais para validar a funcionalidade.

## Decisions

### Invocação e exclusão por processo

Substituir o plugin single-instance pelo lease exclusivo com `File::try_lock` em diretório de dados por usuário/identificador, antes de Core/Keychain/tray. O arquivo de lease não é removido para evitar troca de inode entre escritores. Um canal Unix local privado, criado sincronamente pelo proprietário, encaminha somente um pedido fixo de abertura com confirmação. Remover o plugin também elimina seu socket global em `/tmp`, que podia encaminhar a outro usuário antes de verificar o lease. Pedidos anteriores à criação do painel são retidos e consumidos quando ele estiver pronto. Falha em obter/verificar exclusão impede criar outro cofre; encerramento/crash libera o lease pelo sistema. Dev e E2E usam identidades distintas, não múltiplos escritores do mesmo cofre.

Atalho, menu, `Reopen` e handoff convergem na mesma abertura. A operação mostra/foca, sem alternar para ocultar e sem disparar LocalAuthentication. Quando o painel já está visível, não reinicia a restauração. Todos os acessos AppKit permanecem na thread principal.

### Atalho e preferências

Usar `tauri-plugin-global-shortcut` somente pelo Rust, registrando teclas normais com modificadores. O padrão é ⌃⌥⌘T em produção; dev começa desativado para não tomar o atalho do app instalado. E2E usa registro sintético. Registrar o novo atalho antes de retirar o anterior e preservar/restaurar a configuração anterior em erro de registro/persistência. Falha ao registrar no startup não encerra o app: Configurações informa indisponibilidade e permite trocar/remover.

Aceitar letras físicas `KeyA`–`KeyZ` com pelo menos dois modificadores, incluindo Control ou Command. Recusar combinações de sistema conhecidas e entradas fora desse contrato no backend. A captura usa `KeyboardEvent.code`, não caracteres alterados por Option/layout, e não captura composição/modificadores isolados/repetição. Escape cancela captura sem ocultar o painel; Tab mantém navegação.

O caso de uso de preferências depende de portas pequenas para registro do atalho, estado de login e arquivo. Persistir somente versão e atalho opcional, atomicamente em arquivo separado do cofre. O estado de login vem do sistema, nunca de um booleano persistido como fonte autoritativa. O renderer recebe DTO gerado, acessa apenas comandos específicos de ler preferências/alterar atalho/alterar login e não ganha filesystem, shell ou permissões genéricas de registro.

### Login nativo e tela de configurações

Usar `SMAppService.mainAppService` via `objc2-service-management`, disponível no macOS mínimo 13, em vez de LaunchAgent/AppleScript. Consultar `enabled`, `notRegistered`, `requiresApproval` e indisponibilidade; registrar/desregistrar somente por escolha explícita. Se o sistema exigir aprovação ou recusar a operação, exibir o estado real e orientação para Ajustes do Sistema. Builds dev/sem bundle não registram login; E2E substitui a porta e não altera o sistema.

Configurações é uma tela não secreta independente do estado de sessão, disponível no cabeçalho bloqueado/desbloqueado. Reabrir a tela relê estado nativo; ao reabrir o painel com ela ativa, atualizar também as preferências. Campos de captura pendentes são cancelados ao ocultar. Login inicia o app em segundo plano com painel oculto e cofre bloqueado, conforme o bootstrap existente.

### Segurança e referências

Keychain tradicional, ACL do aplicativo e autorização privada por LocalAuthentication/Touch ID/senha permanecem inalterados. Atalho e preferências nunca leem seeds; bloqueio/suspensão/expiração continuam revogando operações e HOTP só avança por ação explícita após persistência. Não copiar código upstream; novas dependências mantêm atribuição no inventário de licenças.

Fontes primárias consultadas: [plugin de atalho](https://v2.tauri.app/plugin/global-shortcut/), [plugin single-instance](https://v2.tauri.app/plugin/single-instance/), [SMAppService Apple](https://developer.apple.com/documentation/servicemanagement/smappservice), [bindings](https://docs.rs/objc2-service-management/latest/objc2_service_management/struct.SMAppService.html) e [atalhos macOS](https://support.apple.com/en-us/102650). A ausência do padrão escolhido na lista da Apple é uma inferência de baixo conflito, não uma garantia universal.

## Risks / Trade-offs

- [Outro app usa a combinação global/local] → Padrão conservador, configuração removível e erro de registro sem perder o anterior; conflitos locais não são integralmente detectáveis.
- [Assinatura ad hoc ou política do sistema recusa login] → Consultar estado real, reportar falha/aprovação e deixar verificação no `.app` instalado documentada.
- [Inicialização simultânea perde pedido ou cria escritor duplicado] → Lease síncrono, canal fixo e pedido retido; testar processos concorrentes e recuperação após término.
- [Mock passa sem validar macOS] → Separar testes sintéticos das verificações reais de hotkey entre apps, Spotlight, aprovação e novo login; não habilitar login pessoal nos testes.

## Migration Plan

Ao substituir uma versão anterior, encerrá-la pelo menu Sair antes de abrir o novo bundle: o executável antigo não participa do lease novo. Nenhum dado de conta é migrado. O arquivo de preferências é novo e não inclui seeds; remover/desativar o atalho ou o início de sessão usa as ações específicas de Configurações. Não remover o arquivo de lease manualmente enquanto houver processos.
