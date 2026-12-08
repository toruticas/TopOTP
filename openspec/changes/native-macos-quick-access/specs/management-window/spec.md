## Purpose

Separar tarefas de gerenciamento da consulta rápida de OTPs, oferecendo uma janela macOS independente e uma sessão coerente entre a janela e o painel nativo.

## ADDED Requirements

### Requirement: Explicit removal of the current vault

Configurações MUST oferecer “Remover todos os dados” só do cofre atual: contas, seeds no Keychain, contadores, ordem/favoritos e transientes. A confirmação MUST explicar que backups externos e cofre legado preservado não são apagados. O usuário MUST digitar `REMOVER` e aprovar autenticação nativa adicional; o backend MUST validar confirmação e sessão antes e depois dela. Cancelamento MUST NOT alterar dados.

#### Scenario: Confirm removal

- **WHEN** o usuário confirma a remoção e aprova autenticação com sessão ainda válida
- **THEN** o cofre atual fica vazio, os itens referenciados e pendentes são excluídos, a sessão é revogada e ambas as superfícies descartam dados anteriores

#### Scenario: Cancel or revoke authorization

- **WHEN** a confirmação está incorreta, a autenticação é cancelada ou a sessão muda durante a autorização
- **THEN** nenhuma remoção é iniciada e uma conclusão antiga não apaga dados

#### Scenario: Storage failure during removal

- **WHEN** uma exclusão de item ou limpeza do journal falha
- **THEN** o app informa que a remoção não foi concluída, mantém recuperação durável e bloqueia; nova tentativa depende de ação explícita

### Requirement: Authorized removal completion and recovery

Após iniciar a remoção, a operação MUST invalidar sessão, prévias, códigos e clipboard ainda pertencente ao app. MUST declarar sucesso só após excluir itens do Keychain e concluir a limpeza do journal. Falha parcial MUST preservar referências de recuperação, informar o resultado e bloquear sem retries ou prompts automáticos.

#### Scenario: Finish or interrupt an authorized removal

- **WHEN** a remoção autorizada começa e uma exclusão ou limpeza do journal falha
- **THEN** sessão, prévias, códigos e clipboard próprio são invalidados; o resultado informa a falha, preserva referências de recuperação e bloqueia sem repetir tentativas ou prompts automaticamente

### Requirement: User controlled management window lifetime

A janela de gerenciamento MUST permanecer visível ao perder foco ou trocar de aplicativo. Escape MUST NOT fechar a janela. Minimizar ou retornar à janela MUST NOT aplicar o prazo de retomada do popover nem descartar Configurações. Fechar pelo controle da janela MUST ocultá-la e limpar formulários. Bloqueio automático MUST continuar removendo dados sensíveis sem fechar a janela; Configurações MUST ser retomada após desbloqueio explícito. O popover nativo MUST continuar transitório.

#### Scenario: Work in another application

- **WHEN** Configurações está aberta e o usuário ativa outro aplicativo
- **THEN** a janela continua aberta, sem solicitação de autenticação causada pelo foco

#### Scenario: Session expires with settings open

- **WHEN** o prazo da sessão expira na janela de Configurações
- **THEN** a janela continua aberta com o cofre bloqueado e volta a Configurações após desbloqueio solicitado pelo usuário

### Requirement: Independent reusable management window

Configurações MUST abrir uma janela normal do macOS, com título, fechamento e redimensionamento adequados, sem ocultá-la ao clicar fora. A janela MUST fornecer navegação para contas, cadastro/edição e importação/exportação, além de informações da versão e das regras de sessão vigentes. Nova entrada, Importar e Exportar em Mais MUST abrir diretamente o fluxo correspondente na mesma janela. Ações repetidas MUST reutilizar a instância existente. Fechar a janela MUST manter o app na barra de menus.

#### Scenario: Open settings and switch applications

- **WHEN** o usuário abre Configurações e depois clica em outro aplicativo
- **THEN** a janela permanece aberta, sujeita aos limites de sessão, sem se comportar como o painel transitório

#### Scenario: Reuse a window for another action

- **WHEN** a janela já está aberta e o usuário escolhe Nova entrada em Mais
- **THEN** a mesma janela recebe foco e abre o cadastro, sem criar outra instância

### Requirement: One session across presentation surfaces

Painel e janela MUST compartilhar uma única autorização nativa e um único escritor do cofre. Abrir a janela com sessão válida MUST NOT pedir desbloqueio novamente. O limite de 30 segundos de sessão oculta MUST começar só quando nenhuma superfície autorizada estiver visível; o prazo de retomada do painel permanece independente.

#### Scenario: Handoff from the panel to management

- **WHEN** o painel fecha para abrir uma janela de gerenciamento autorizada
- **THEN** a transição não causa bloqueio por uma falsa ocultação prolongada nem outro diálogo de desbloqueio

#### Scenario: Expire while editing

- **WHEN** a sessão expira durante um formulário ou uma transferência
- **THEN** nomes, códigos, segredos digitados e prévias são retirados, e a janela solicita uma ação explícita para novo desbloqueio

### Requirement: Shared expiration and revocation

Limites de 120 segundos sem interação e 300 segundos totais MUST continuar aplicáveis; atualizações automáticas MUST NOT renová-los. Bloqueio, expiração ou suspensão MUST limpar ambas as apresentações, descartar operações antigas e manter o cofre bloqueado até nova ação explícita.

#### Scenario: Revoke a shared session

- **WHEN** a sessão compartilhada expira, é bloqueada ou o sistema entra em suspensão
- **THEN** ambas as apresentações são limpas, operações antigas são descartadas e o cofre permanece bloqueado até nova ação explícita

### Requirement: Restricted management operations

Somente a janela local de gerenciamento autorizada MUST poder executar suas operações web; janelas não autorizadas e origens remotas MUST ser recusadas. Listagem, eventos e prévias MUST NOT expor seeds existentes, URIs secretas, senhas ou backups descriptografados. Operações sensíveis MUST validar a sessão novamente após esperas e antes de liberar resultado ou confirmar efeitos. Ocultar/minimizar a janela MUST limpar campos secretos; fechar ou bloquear MUST descartar prévias pendentes.

#### Scenario: Unauthorized client

- **WHEN** uma janela ou origem não autorizada tenta listar contas ou solicitar uma transferência
- **THEN** o pedido é recusado sem leitura de credenciais

#### Scenario: Lock during a delayed operation

- **WHEN** o app é bloqueado antes de retornar uma prévia ou concluir uma autorização pendente
- **THEN** a resposta antiga não revela dados nem restabelece a sessão em qualquer superfície

### Requirement: Existing account and backup behavior

A janela MUST preservar cadastro manual/URI, edição com seed opcional, exclusão confirmada, fixação/ordem e importação/exportação de backups Authenticator claros/v3. A importação MUST manter prévia, senhas transitórias, escolha de entradas, mensagens de erro e política de duplicatas. Exportar MUST continuar exigindo autenticação nativa nova, escolha de destino e autorização vigente antes da gravação. Falhas MUST manter o estado previamente confirmado e não declarar sucesso.

#### Scenario: Unsupported or invalid backup entries

- **WHEN** um backup contém entradas inválidas ou não suportadas
- **THEN** a prévia identifica essas entradas e exige a confirmação aplicável para importar somente o subconjunto válido

#### Scenario: Cancel export authentication

- **WHEN** o usuário cancela ou recusa a autenticação adicional de exportação
- **THEN** nenhum backup é gravado e não ocorre nova tentativa automática

#### Scenario: Storage fails during account management

- **WHEN** uma gravação de conta ou importação falha no armazenamento
- **THEN** o app informa a falha, preserva o conjunto confirmado conforme a recuperação existente e não apresenta conclusão indevida
