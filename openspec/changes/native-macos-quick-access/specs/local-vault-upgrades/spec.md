## Purpose

Evitar pedidos repetidos de senha por perda de confiança entre builds e permitir migrar o cofre ad hoc preservando contas e contadores atuais.

## ADDED Requirements

### Requirement: Stable owner in the default login Keychain

Atualizações MUST verificar o dono exigido pela partição dos itens no Keychain login; requisitos designados iguais MUST NOT bastar como prova. Com certificado local sem Team ID, o app MUST usar helper de armazenamento com CDHash fixo entre builds da UI. O build MUST preservar esse artefato por arquitetura e recusar substituição/regeneração silenciosa. Ausência/troca do helper MUST falhar sem ler credenciais, fallback direto ou solicitação de senha do Keychain.

#### Scenario: Update the interface while the helper stays fixed

- **WHEN** dois builds diferentes e legitimamente assinados acessam o mesmo item sintético no login pelo helper fixo
- **THEN** leitura/atualização e retorno ao primeiro build funcionam sem UI do Keychain, com CDHash e partição do helper preservados

#### Scenario: Replace the helper

- **WHEN** o helper ou a identidade registrada diverge do artefato fixado
- **THEN** build/validação recusam a atualização normal e não tentam abrir o cofre como se fosse compatível

### Requirement: Private bounded native storage transport

O helper MUST aceitar só um socket anônimo herdado do pai e validar a identidade do cliente pelo audit token do socket, certificado local e identificador do projeto, revalidando antes das operações. O core MUST validar o filho pelo requisito/CDHash fixado antes de enviar material sensível. O namespace MUST derivar da identidade validada, nunca de parâmetro de serviço.

#### Scenario: Another client or unsigned parent

- **WHEN** um cliente de outro namespace ou sem a assinatura exigida tenta ler um UUID sintético
- **THEN** não recebe o valor do outro cliente; o processo sem assinatura autorizada é recusado antes do acesso ao Keychain

#### Scenario: Broken transport or stale session

- **WHEN** o helper morre, o protocolo excede os limites ou a sessão é revogada durante uma operação
- **THEN** o cofre é bloqueado, respostas antigas são descartadas e não ocorre reconexão/autenticação automática

### Requirement: Bounded storage protocol and core authorization

O protocolo MUST oferecer somente CRUD de um UUID, limitar valores a 32 KiB e encerrar em transporte inválido/timeout. MUST NOT haver porta, socket nomeado, comando de shell, caminho arbitrário ou API web nesse canal. Sessão/época e biometria MUST permanecer no core/ator existentes; o helper não representa proteção biométrica independente do item.

#### Scenario: Reject an out-of-contract storage operation

- **WHEN** uma solicitação excede 32 KiB ou tenta uma operação fora do CRUD de um UUID
- **THEN** o protocolo não executa a operação e encerra o transporte inválido; a autorização por sessão/época e a biometria continuam no core

### Requirement: Preserve the direct vault during owner migration

A passagem do dono direto ao helper MUST usar novo serviço/manifesto, preservando o cofre direto intacto e utilizável pela versão anterior. A transferência MUST estar disponível pela importação normal escolhida pelo usuário, sem detecção que force uma janela ou restrinja o primeiro acesso. O agente MUST NOT ler os valores pessoais nem automatizar a exclusão. A mesma transferência MUST NOT ser exigida em atualizações normais da interface com helper fixo.

#### Scenario: Cancel the transfer

- **WHEN** o usuário cancela a importação para o novo dono
- **THEN** nenhum item antigo é alterado e o usuário pode escolher livremente outra ação no menu

### Requirement: Persistent local signing identity

Builds locais para instalação MUST reutilizar identidade de assinatura persistente no Keychain, sem exigir conta Apple ou alterar configurações globais de confiança. A chave privada MUST NOT integrar repositório, bundle ou artefatos distribuídos. Identidade ausente/expirada MUST interromper o build, sem recriar silenciosamente outra.

#### Scenario: Two different builds with the same identity

- **WHEN** dois binários diferentes usam o mesmo identificador e certificado local, conservando o helper fixo
- **THEN** o segundo lê e atualiza os itens sintéticos pelo helper sem UI do Keychain, e outro identificador assinado pelo mesmo certificado não recebe os itens desse namespace

#### Scenario: Identity is unavailable

- **WHEN** a identidade registrada não está disponível no Keychain
- **THEN** o build para com instrução recuperável e não cria outra chave automaticamente

### Requirement: Upgrade qualification in the default login Keychain

Atualizações normais MUST passar na avaliação de requisitos designados nos dois sentidos, na preservação do dono fixo e em teste sintético de acesso ao Keychain login padrão entre builds. Um chaveiro descartável selecionado explicitamente MUST NOT ser a única qualificação. Builds ad hoc de CI MUST ser identificados como insuficientes para continuidade do cofre.

#### Scenario: Qualify a normal update

- **WHEN** dois builds são avaliados para atualizar a mesma instalação
- **THEN** a qualificação verifica requisitos nos dois sentidos, dono fixo e acesso sintético no login padrão; um chaveiro descartável ou build ad hoc de CI não basta para comprovar continuidade

### Requirement: No storage authentication loop

O armazenamento MUST operar sem UI própria de Keychain. Recusa de confiança ou necessidade de interação MUST retornar erro distinto, revogar a sessão e impedir novas leituras automáticas. O diálogo explícito de LocalAuthentication MUST permanecer disponível com a política existente. Falha MUST NOT ampliar ACLs, substituir autenticação por um booleano ou salvar seeds fora do Keychain.

#### Scenario: Keychain denies a visible refresh

- **WHEN** uma leitura autorizada falha por acesso recusado
- **THEN** a sessão é revogada, apresentações/prévias são limpas e ticks seguintes não repetem leituras ou prompts

### Requirement: User initiated backup transfer

A transferência escolhida pelo usuário MUST usar o fluxo normal de importação de backups claros ou criptografados suportados. A nova identidade MUST usar cofre separado e MUST NOT ler/apagar/reescrever itens antigos. Primeiro acesso MUST mostrar painel nativo vazio, sem onboarding obrigatório; cadastro manual e scanner MUST continuar disponíveis sem importar. Cancelamento ou falha MUST preservar o cofre antigo e permitir outra ação.

#### Scenario: Import the latest encrypted stable backup

- **WHEN** o usuário escolhe o arquivo, fornece sua senha e confirma as contas
- **THEN** o commit grava somente o novo cofre e mantém parâmetros, favoritos, ordem e contadores atuais; o cofre antigo continua preservado

#### Scenario: Cancel or fail before commit

- **WHEN** seleção, senha ou gravação não é concluída
- **THEN** nenhum sucesso é declarado, os cofres confirmados permanecem preservados e as ações normais continuam disponíveis

#### Scenario: HOTP after the export

- **WHEN** o usuário prepara a migração
- **THEN** os contadores do arquivo são preservados sem consumir códigos; as orientações de recuperação explicam usar o backup mais recente e não consumir novos códigos na versão antiga depois de exportar, pois os cofres não sincronizam contadores

### Requirement: Transient backup credentials and transfer fidelity

Senha de backup, quando necessária, MUST ser fornecida somente no app, transitoriamente. Prévia e commit MUST preservar ordem, favoritos, parâmetros e próximo contador HOTP do arquivo, sem consumir códigos.

#### Scenario: Review and commit a supported transfer

- **WHEN** o usuário informa a senha necessária e confirma entradas de um backup suportado
- **THEN** a senha é transitória no app e a prévia/commit preservam ordem, favoritos, parâmetros e próximo contador HOTP sem consumir códigos
