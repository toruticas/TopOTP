## Purpose

Oferecer consulta e cópia rápida de OTPs por uma lista nativa do macOS, com desbloqueio iniciado pelo clique no ícone e ações secundárias acessíveis sem sobrecarregar o painel.

## ADDED Requirements

### Requirement: Approved native visual baseline

A UI nativa da beta instalada aprovada MUST ser a referência de `v0.0.2`. A publicação MUST preservar o acesso AppKit e a janela Vue de gerenciamento, sem substituí-los por uma lista web ou migração React não solicitada. Fonte recuperada, origem do bundle, helper e limites de reconstrução MUST ser registrados. Uma versão numérica igual MUST NOT ser aceita como prova de equivalência visual ou de atualização do cofre.

#### Scenario: Recover after a release from the wrong branch

- **WHEN** o usuário rejeita uma distribuição e escolhe a beta nativa instalada como referência
- **THEN** o histórico/assets rejeitados são arquivados antes da retirada e somente a linha nativa validada pode ocupar a versão corrigida

#### Scenario: Validate the restored release

- **WHEN** o candidato `0.0.2` é preparado
- **THEN** manifesta a versão também em Geral, passa na inspeção nativa e preserva o helper da instalação aprovada; testes sintéticos não são declarados prova humana do cofre ou equivalência criptográfica da fonte antiga

### Requirement: First use through the normal native panel

Um cofre sem entradas MUST seguir o mesmo fluxo de autenticação/apresentação de um cofre existente: após desbloqueio explícito, mostrar o painel nativo vazio com Mais disponível. A presença de arquivos de versões anteriores MUST NOT abrir uma janela de migração nem restringir as ações. O usuário MUST poder escolher Nova entrada, Importar ou Escanear QR da tela como primeira ação. Nenhuma dessas operações MUST iniciar automaticamente ou criar contas antes de confirmação.

#### Scenario: Open an empty vault with older data preserved

- **WHEN** o usuário desbloqueia um cofre atual vazio, com ou sem manifesto de versão anterior
- **THEN** o painel aparece abaixo do ícone, sem linhas de OTP e sem janela automática, mantendo as ações de Mais disponíveis

#### Scenario: Cancel a first import and choose another action

- **WHEN** o usuário cancela a seleção ou revisão da primeira importação e escolhe Nova entrada ou Escanear QR da tela
- **THEN** a ação escolhida funciona normalmente, sem exigir migração ou adicionar uma conta automaticamente

### Requirement: Native quick access surface

O app MUST iniciar bloqueado, com um único ícone na barra de menus e sem janela de gerenciamento aberta. Acionar o ícone com sessão válida MUST apresentar controles nativos imediatamente abaixo dele, dentro da área disponível do monitor correspondente. A aparência MUST acompanhar tema e acessibilidade do sistema. Escape, novo clique no ícone ou clique fora MUST ocultar o painel; fechá-lo MUST manter o app em execução.

#### Scenario: One account and an overflowing list

- **WHEN** o painel apresenta uma conta e depois uma lista maior que a área disponível
- **THEN** a primeira apresentação é compacta; a segunda para na altura máxima e usa rolagem interna sem mover o cabeçalho/rodapé para fora do painel

#### Scenario: Startup without user interaction

- **WHEN** o app é iniciado sem o usuário acionar seu ícone
- **THEN** permanece bloqueado, sem solicitar autenticação nem exibir nomes ou códigos

#### Scenario: Open an authorized list on another display

- **WHEN** o ícone é acionado com sessão válida em um monitor de escala diferente
- **THEN** o painel aparece abaixo daquele ícone, dentro do monitor e sem primeiro aparecer no centro da tela

### Requirement: Adaptive anchored native panel size

A altura MUST acompanhar as linhas visíveis, inclusive após filtrar, até o máximo atual de 480 pontos. Poucas contas MUST NOT reservar a área de uma lista cheia. Acima do limite, só a lista MUST rolar, mantendo cabeçalho, busca, Mais, ações expandidas e Configurações acessíveis. Redimensionar MUST preservar ancoragem, foco/cursor e estado autorizado.

#### Scenario: Resize after filtering

- **WHEN** o número de resultados visíveis muda pelo filtro
- **THEN** a altura acompanha as linhas até o limite, com rolagem só na lista e sem perder ancoragem, foco/cursor ou estado autorizado

### Requirement: One authentication attempt per explicit activation

Acionar o ícone bloqueado MUST iniciar imediatamente Touch ID ou senha nativa do macOS, sem botão intermediário. MUST haver só uma tentativa ativa; cliques adicionais MUST NOT criar outro diálogo. Sucesso MUST mostrar a lista interativa. Cancelamento, recusa ou falha MUST manter o cofre bloqueado, sem ler credenciais ou repetir tentativa. Timers, atualização de códigos, foco, retorno de suspensão e eventos de estado MUST NOT autenticar automaticamente.

#### Scenario: Successful unlock from the icon

- **WHEN** o usuário aciona o ícone bloqueado e conclui a autenticação nativa
- **THEN** a lista é apresentada após o sucesso e permanece interativa até uma ação normal de fechamento ou bloqueio

#### Scenario: Cancel followed by background activity

- **WHEN** o usuário cancela o desbloqueio e depois ocorrem atualizações de estado ou foco
- **THEN** nenhuma nova solicitação aparece e nenhuma conta é revelada; outro clique explícito pode iniciar nova tentativa

#### Scenario: Repeated clicks and stale approval

- **WHEN** o usuário clica repetidamente durante uma autenticação, bloqueia o app e depois chega o sucesso daquela tentativa
- **THEN** houve no máximo um diálogo ativo e o sucesso antigo não desbloqueia nem reabre o painel

### Requirement: Compact account list and deliberate code actions

A lista MUST apresentar serviço, conta e código TOTP com validade textual, respeitando fixação/ordem já existentes. Acionar uma linha TOTP MUST copiar seu código atual e dar confirmação acessível. HOTP MUST oferecer geração explícita, persistir o incremento antes de entregar o código e permitir copiar o último código emitido na sessão. Abrir, filtrar, redesenhar ou reabrir a lista MUST NOT consumir HOTP. Falha de armazenamento MUST ser informada sem apresentar código ou sucesso não confirmado.

#### Scenario: Copy near a TOTP boundary

- **WHEN** o usuário aciona uma conta TOTP após a janela de validade do código anteriormente exibido
- **THEN** o app copia o código atual autorizado e informa a conclusão

#### Scenario: Filter a HOTP account

- **WHEN** uma conta HOTP é encontrada pela busca ou a lista é reaberta
- **THEN** seu contador permanece inalterado até uma ação explícita de geração

#### Scenario: HOTP persistence fails

- **WHEN** o armazenamento recusa o incremento solicitado
- **THEN** o app informa a falha e não entrega o novo código

### Requirement: Compact rows and quiet secondary controls

Linhas OTP MUST ter 44 pontos, preservando serviço/conta, código e ação HOTP sem sobreposição. Mais MUST usar fonte menor em negrito e cor terciária do sistema; as outras ações MUST manter contraste normal e respeitar tema/acessibilidade. A instrução permanente “Clique em um código para copiar.” MUST ser removida sem reservar linha vazia. Erros MUST continuar legíveis.

#### Scenario: Next code becomes current

- **WHEN** o relógio atravessa o fim do período TOTP
- **THEN** o próximo código antes exibido corresponde ao atual, a prévia avança um período e copiar usa o atual vigente

#### Scenario: Hover a TOTP or HOTP row

- **WHEN** o ponteiro entra e sai de uma linha, inclusive sobre seus controles
- **THEN** o destaque acompanha a linha sem invocar cópia, geração HOTP ou interação no core

#### Scenario: Feedback without a permanent copy instruction

- **WHEN** há contas sem feedback pendente
- **THEN** nenhuma instrução de cópia nem espaço dedicado a ela aparece; uma cópia por clique recebe confirmação pela cor durante dois segundos, sem linha de mensagem

### Requirement: Authorized copy confirmation

Cópia concluída e ainda autorizada MUST ter anúncio não visual de acessibilidade. Se a ação mantém o painel aberto, a linha MUST ficar verde (código atual) ou amarela (próximo) por dois segundos, sem mensagem visível ou redimensionamento. Nova confirmação por cor MUST reiniciar o prazo, inclusive ao trocar de conta; timers antigos MUST NOT retirar confirmação mais recente. Ocultar ou resetar MUST descartar o feedback.

#### Scenario: Copy again before feedback expires

- **WHEN** outra cópia por clique termina antes do feedback anterior expirar, inclusive para outra conta
- **THEN** o novo feedback dura dois segundos, é anunciado de forma não visual e não é removido pelo timer antigo nem redimensiona o painel

### Requirement: Passive native row hover

Passar o mouse MUST destacar a linha inteira com fundo arredondado nativo, inclusive sobre nome/código. Sair MUST retirar o hover; navegação por teclado MUST preservar seleção visível. Hover MUST NOT copiar, gerar códigos, ler o cofre nem renovar a sessão. Ocultar/resetar MUST limpar hover.

#### Scenario: Hide a hovered row

- **WHEN** o painel é ocultado ou resetado com hover numa linha
- **THEN** o hover é limpo sem copiar, gerar códigos, ler o cofre ou renovar a sessão

### Requirement: Authorized next TOTP preview

O próximo TOTP MUST aparecer abaixo do atual, com fonte menor e contraste secundário. MUST ser calculado só no snapshot nativo autorizado, com período/algoritmo/dígitos da conta e a mesma leitura do atual, sem leitura extra do Keychain nem inclusão no DTO IPC web comum. A cópia principal MUST recalcular o atual. Ocultar ou revogar MUST retirar ambos da apresentação. HOTP MUST NOT antecipar/consumir contador e MUST manter geração só por ação explícita.

#### Scenario: Prepare a native TOTP preview

- **WHEN** um snapshot nativo autorizado calcula o TOTP atual e o próximo
- **THEN** ambos usam os parâmetros da conta e a mesma leitura; a prévia não entra no DTO IPC web comum nem antecipa contadores HOTP

### Requirement: Native search and keyboard interaction

A busca MUST filtrar serviço e conta em tempo real, ignorando caso e acentos, sem histórico. Ao abrir ou editar, o primeiro resultado MUST ficar selecionado e visível. ↑/↓ MUST mover e revelar a seleção. Return e Shift+Return MUST copiar o TOTP atual e o próximo, respectivamente, e fechar o painel após o sucesso. Mais MUST ser acessível por teclado e leitor de tela. Cofre vazio e busca sem resultados MUST ter mensagens distintas. Rótulos importados MUST ser texto.

#### Scenario: Filter and activate from the keyboard

- **WHEN** o usuário digita parte de um serviço ou conta e pressiona Return (inclusive Enter numérico) ou Shift+Return
- **THEN** a cópia usa a primeira conta encontrada, ou outra selecionada pelas setas, mesmo quando só há um resultado; após o sucesso, o painel fecha como no Escape e o código fica no clipboard

#### Scenario: Copy a selected HOTP from the search field

- **WHEN** uma conta HOTP está selecionada e o usuário pressiona Return ou Shift+Return
- **THEN** se já existe um código emitido, a ação o copia e fecha o painel sem gerar outro

#### Scenario: Copy fails while the panel is open

- **WHEN** a cópia pelo teclado falha com a sessão ainda válida, inclusive se não há código HOTP emitido
- **THEN** o painel permanece aberto e informa a falha

#### Scenario: Copy completes after reopening the panel

- **WHEN** uma cópia pelo teclado termina depois que o usuário fecha e reabre o painel
- **THEN** a conclusão da ação anterior não fecha a nova abertura

#### Scenario: Copy shortcuts in quick succession

- **WHEN** outra cópia é solicitada no painel enquanto a primeira ainda está em andamento
- **THEN** a segunda solicitação não enfileira outra gravação no clipboard

#### Scenario: Tab through a selected HOTP

- **WHEN** a busca tem foco e a conta selecionada é HOTP
- **THEN** Tab pode focar Gerar próximo, e o Tab seguinte chega a Mais sem gerar um código

#### Scenario: Refresh the selected account

- **WHEN** a lista é atualizada ou reordenada enquanto uma conta está selecionada
- **THEN** a seleção acompanha essa conta enquanto ela continuar nos resultados e retorna ao primeiro resultado caso ela saia da lista

#### Scenario: Empty result with an imported label

- **WHEN** a busca não encontra uma conta, inclusive após importar rótulos contendo marcação
- **THEN** o app informa ausência de resultados, mantém o painel aberto com a busca editável e as ações do rodapé acessíveis, não copia com Return e não interpreta rótulos como conteúdo executável

### Requirement: Search availability for an empty vault

A busca MUST ficar desativada quando não há contas no cofre e voltar a ficar ativa após o primeiro cadastro/importação. Uma busca sem resultados num cofre com contas MUST continuar editável. Com busca desativada, o foco MUST poder alcançar Mais e Bloquear.

#### Scenario: Add the first account

- **WHEN** o cofre vazio recebe a primeira conta por cadastro ou importação
- **THEN** a busca antes desativada volta a ficar ativa; um filtro sem resultados continua editável, e Mais/Bloquear são alcançáveis mesmo quando a busca está desativada

### Requirement: Native More accordion and fixed Settings footer

Mais MUST expandir/recolher uma seção nativa no mesmo painel com Nova entrada, Escanear QR da tela, Importar, Exportar e Sair. MUST iniciar e reabrir recolhido, indicar estado por chevron e expô-lo à acessibilidade. As ações MUST seguir ordem visual, alinhar a margem esquerda a Mais e ser alcançáveis por teclado só quando expandidas. Recolher com foco numa ação MUST retorná-lo a Mais. Expandir/recolher MUST NOT fechar o painel, apagar busca ou consumir HOTP.

#### Scenario: Expand and choose an action

- **WHEN** o usuário aciona Mais e escolhe Importar
- **THEN** as ações aparecem no próprio painel e a janela de gerenciamento abre o fluxo de importação após a escolha

#### Scenario: Settings with More collapsed or expanded

- **WHEN** Mais está recolhido ou expandido, inclusive com muitas contas e após rolar a lista
- **THEN** Configurações continua como última opção visível fora da expansão e abre a janela de gerenciamento

#### Scenario: Collapse while an action has focus

- **WHEN** Mais é recolhido com foco em uma das ações internas
- **THEN** o foco volta para Mais e o teclado não alcança ações ocultas

#### Scenario: Lock without a responding management window

- **WHEN** a janela web não responde e o usuário aciona Bloquear no cabeçalho nativo
- **THEN** a sessão é revogada e o painel deixa de revelar contas e códigos

### Requirement: Fixed native Settings footer and expansion sizing

Configurações MUST ser a última opção visível, fora da expansão e da lista rolável, separada das demais ações e disponível com Mais recolhido ou expandido. Nenhuma ação MUST ter reticências. A altura MUST crescer quando houver espaço até 480 pontos; no limite, a lista OTP MUST reduzir sua viewport e continuar rolável sem ocultar ações ou Configurações.

#### Scenario: Expand an overflowing panel

- **WHEN** Mais é expandido com muitas contas e a altura chega ao limite
- **THEN** a lista reduz a viewport e continua rolável; ações e Configurações permanecem visíveis, sem reticências

### Requirement: Independent native security and management actions

Bloquear MUST ter cadeado e texto “Bloquear”, nome acessível, ícone junto ao texto e margens simétricas, alinhado à direita do cabeçalho acima da busca, sem duplicação em Mais. Bloquear e Sair MUST funcionar sem depender da janela web. Sair MUST revogar a sessão e encerrar o processo; ações de gerenciamento MUST direcionar à seção correspondente de uma única janela.

#### Scenario: Use native actions while management is unresponsive

- **WHEN** a janela web não responde e o usuário escolhe Bloquear ou Sair
- **THEN** a ação nativa revoga a sessão; Sair encerra o processo, sem depender da janela web

### Requirement: Short lived presentation and shared revocation

Busca, cursor e foco MUST ser mantidos só em memória por menos de 30 segundos oculto e na mesma sessão. Ao reabrir, a lista MUST voltar ao primeiro resultado. Ocultar MUST retirar códigos; reabrir MUST revalidar a sessão antes de recalculá-los, sem consumir HOTP. O prazo MUST NOT ser renovado por ocultação repetida. Bloqueio, expiração, suspensão ou 30 segundos oculto MUST descartar a retomada sem novo prompt.

#### Scenario: Reopen before the deadline

- **WHEN** o usuário reabre em menos de 30 segundos, com a mesma sessão ainda válida
- **THEN** a busca e o cursor são retomados com códigos atuais autorizados, e o primeiro resultado volta a ficar selecionado e visível
- **AND** se uma linha tinha foco ao fechar, o foco volta à busca

#### Scenario: Deadline or revocation

- **WHEN** passam 30 segundos oculto ou a sessão é revogada enquanto uma atualização está pendente
- **THEN** o estado anterior é descartado, respostas antigas não repovoam o painel e só uma ativação explícita inicia outro desbloqueio
