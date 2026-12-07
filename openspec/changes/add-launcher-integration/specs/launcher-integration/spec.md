# Spec Delta

## Purpose

Disponibilizar o TopOTP por atalho global e início de sessão, com encaminhamento previsível de aberturas para uma única instância do cofre por usuário e identidade do aplicativo.

## ADDED Requirements

### Requirement: Configurable global invocation

O aplicativo MUST oferecer atalho global configurável/desativável, padrão ⌃⌥⌘T em produção. O acionamento MUST mostrar e focar o painel existente, sem ocultá-lo se já visível, autenticar ou copiar códigos. Combinações inválidas/reservadas MUST ser recusadas; conflito/falha de persistência MUST preservar o atalho anterior ou informar explicitamente sua indisponibilidade.

#### Scenario: Invoke from another app
- **WHEN** o usuário aciona o atalho registrado com TopOTP em segundo plano
- **THEN** o painel recebe foco e apresenta o estado autorizado atual ou a tela bloqueada, sem autenticação automática

#### Scenario: Shortcut cannot be registered
- **WHEN** a nova combinação não pode ser registrada
- **THEN** o aplicativo informa o erro e mantém o atalho anterior, sem declarar a nova combinação ativa

#### Scenario: Startup shortcut conflict
- **WHEN** o atalho salvo está indisponível ao iniciar
- **THEN** TopOTP continua acessível pelo ícone/Spotlight e Configurações mostra o problema

### Requirement: One vault writer per identity

O aplicativo MUST adquirir exclusão por usuário/identidade antes de criar o cofre. Novas aberturas, inclusive simultâneas, MUST encaminhar um pedido de mostrar à instância existente e sair sem outro escritor/ícone. Erros ao verificar exclusão MUST impedir uma segunda inicialização. Dev/E2E MUST usar identidades/cofres separados da produção.

#### Scenario: Concurrent launch
- **WHEN** dois processos da mesma identidade iniciam simultaneamente
- **THEN** apenas um cria Core/cofre/tray e o pedido do segundo mostra seu painel, inclusive se chegou antes da criação da janela

#### Scenario: Open an already running app through Spotlight
- **WHEN** o usuário escolhe TopOTP no Spotlight com o app já aberto
- **THEN** o processo existente mostra e foca o painel sem criar outro escritor

#### Scenario: Owner terminates
- **WHEN** o processo proprietário termina ou sofre crash
- **THEN** uma próxima abertura pode adquirir a exclusão sem depender de apagar manualmente um PID/lock antigo

### Requirement: User controlled login startup

O aplicativo MUST permitir habilitar/desabilitar início ao entrar no macOS, sem habilitá-lo automaticamente na primeira execução. O estado MUST vir do sistema e distinguir ativo, inativo, aprovação pendente e indisponível. Falha MUST não aparecer como sucesso. Início automático MUST preservar painel oculto e cofre bloqueado, sem acessar credenciais.

#### Scenario: Enable or disable login startup
- **WHEN** o usuário altera Iniciar com o macOS
- **THEN** o backend registra/desregistra o app nativamente e a interface apresenta o estado confirmado pelo sistema

#### Scenario: System approval or rejection
- **WHEN** o macOS exige aprovação ou recusa o registro
- **THEN** a interface informa aprovação pendente/indisponibilidade e não marca início automático como ativo sem confirmação

#### Scenario: Login launches the app
- **WHEN** o macOS inicia TopOTP ao entrar na sessão
- **THEN** somente o ícone aparece, com painel oculto e cofre bloqueado

### Requirement: Safe non-secret settings

Configurações MUST estar disponível com o cofre bloqueado sem listar contas ou ler seeds. Captura de atalho MUST ignorar composição/repetição/modificadores isolados, usar a tecla física e permitir cancelar com Escape sem ocultar o painel. Preferências persistidas MUST conter somente dados não secretos, isolados por ambiente; o renderer MUST usar comandos específicos.

#### Scenario: Configure while locked
- **WHEN** o usuário abre Configurações com o cofre bloqueado
- **THEN** pode alterar atalho/login sem autenticar, listar contas ou revelar códigos

#### Scenario: Cancel shortcut capture
- **WHEN** Escape é pressionado durante a captura
- **THEN** somente a captura é cancelada, mantendo o painel visível e a configuração aplicada
