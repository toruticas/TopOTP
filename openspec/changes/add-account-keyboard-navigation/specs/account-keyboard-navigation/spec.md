# Spec Delta

## Purpose

Permitir localizar, selecionar e copiar códigos das contas pelo teclado, com uma seleção previsível e as mesmas garantias nativas das ações de cópia da interface.

## ADDED Requirements

### Requirement: Predictable highlighted result

A lista MUST destacar o primeiro resultado ao abrir/reabrir, retornar à lista ou alterar o filtro. Atualizações comuns MUST preservar a conta selecionada se ela continuar presente; removê-la MUST selecionar o primeiro resultado. Sem resultados MUST não haver conta selecionada. O destaque MUST ter indicação visual e acessível.

#### Scenario: Single search result
- **WHEN** o filtro passa a ter uma única conta correspondente
- **THEN** essa conta fica destacada e Enter copia seu código atual

#### Scenario: Updated list and reopened panel
- **WHEN** códigos são atualizados após selecionar outra conta
- **THEN** a seleção permanece nessa conta; após ocultar/reabrir, volta ao primeiro resultado preservando busca, rolagem e foco dos controles; se o próprio cartão tinha foco, este acompanha o primeiro resultado

#### Scenario: No matching accounts
- **WHEN** a busca não encontra nenhuma conta
- **THEN** nenhuma conta fica destacada e Enter/Shift+Enter não executam cópia nem geração

### Requirement: Arrow navigation and current copy

Na busca ou em um cartão focado, ↑/↓ MUST selecionar a conta anterior/seguinte na ordem visível, parando nas extremidades e mantendo o resultado visível. Enter MUST executar a cópia atual da conta selecionada, com o mesmo comportamento do botão Copiar. Navegação, filtro e cópia atual MUST NOT consumir HOTP.

#### Scenario: Multiple ordered results
- **WHEN** o usuário pressiona ↓ na busca com várias contas, incluindo contas fixadas
- **THEN** o destaque avança na ordem apresentada, o foco continua na busca e Enter copia somente a conta destacada

#### Scenario: HOTP without an issued code
- **WHEN** a conta selecionada é HOTP e nenhum código foi emitido na sessão
- **THEN** Enter não gera nem copia um código; a ação explícita de próximo permanece disponível

### Requirement: Explicit next code copy

Shift+Enter na busca/cartão ou Shift+clique em Copiar MUST copiar o próximo código da mesma conta. Para TOTP, MUST usar o período seguinte ao instante nativo da cópia. Para HOTP, MUST persistir exatamente um incremento antes de copiar. Falha de armazenamento MUST não copiar um novo código. O comando MUST retornar somente status, sem seed ou código.

#### Scenario: Next TOTP with custom period
- **WHEN** Shift+Enter é acionado para TOTP com período personalizado
- **THEN** o clipboard recebe o código do próximo período calculado no core, sem alterar o código atual apresentado

#### Scenario: Next HOTP and storage failure
- **WHEN** a persistência do incremento falha durante a cópia do próximo HOTP
- **THEN** nenhum novo código é copiado e o contador persistido permanece inalterado

#### Scenario: Copy next by mouse
- **WHEN** o usuário mantém Shift e clica em Copiar
- **THEN** a mesma operação de próximo código é executada para aquela conta

### Requirement: Scoped and authorized shortcuts

Os atalhos MUST atuar somente na lista revelada e desbloqueada, sem operação pendente. MUST ignorar composição, Ctrl/Alt/Meta e repetição de Enter, preservando ações de botões e formulários. A cópia MUST exigir autorização nativa válida antes do clipboard, inclusive após persistência. Revogação MUST impedir cópia de respostas antigas e manter a limpeza condicional existente.

#### Scenario: Hidden locked or restoring panel
- **WHEN** Enter ou Shift+Enter é recebido com painel oculto, sessão bloqueada ou restauração pendente
- **THEN** nenhuma cópia ou geração é iniciada

#### Scenario: Button or form keeps its action
- **WHEN** Enter é pressionado em um botão de edição/fixação ou em um formulário
- **THEN** a ação original permanece disponível e o atalho da lista não copia outra conta

#### Scenario: Authorization revoked during next generation
- **WHEN** a sessão é revogada durante a persistência do próximo HOTP
- **THEN** nenhum código antigo é escrito no clipboard e um incremento já confirmado não é revertido
