## Why

A beta atual funciona, mas concentra o acesso rápido a códigos e todos os formulários em um painel web. O próximo passo é oferecer uma interação própria do macOS, inspirada na lista de Wi-Fi: desbloquear pelo ícone, encontrar/copiar um OTP e acessar tarefas secundárias por “Mais”.

## What Changes

- Acrescentar remoção confirmada dos dados do cofre atual em Configurações e manter a janela de gerenciamento aberta ao perder foco, com fechamento controlado pelo usuário e bloqueio automático preservado.
- Manter o primeiro acesso no painel nativo vazio após autenticar, mesmo quando existe um cofre de versão anterior. Nova entrada, importação e captura de QR ficam disponíveis em Mais, sem janela de migração ou ação inicial obrigatória.
- Ajustar a altura à lista visível até o limite atual, expandir Mais no próprio painel, mostrar um botão com cadeado e texto Bloquear à direita do cabeçalho, desativar a busca no cofre vazio e fixar Configurações no final, fora da expansão e sem reticências.

- Compactar linhas e ações, usar Mais em negrito com menor contraste e ações sem recuo adicional, destacar a linha inteira sob o mouse e exibir o código do próximo período discretamente abaixo do OTP, removendo a instrução permanente de cópia.
- Não acrescentar duração configurável via Keychain: o prazo nativo se aplica ao chaveiro inteiro; manter a política de sessão do core e respeitar a condição de não criar contorno.

- Substituir a apresentação cotidiana do painel web por um painel AppKit ancorado no ícone, com controles nativos, lista compacta de contas, código/validade e aparência adaptada ao sistema.
- Ao clicar no ícone com o cofre bloqueado, solicitar imediatamente Touch ID/senha do macOS uma única vez; apresentar a lista após sucesso. Cancelamento, expiração, notificações e atualização de códigos não disparam novas tentativas automaticamente.
- Adicionar busca nativa por serviço/conta, com destaque inicial no primeiro resultado e navegação por setas. Return copia o código selecionado e Shift+Return copia o próximo TOTP; ambos fecham o painel após a cópia. Preservar geração HOTP explícita e incremento persistido antes de entregar o código.
- Disponibilizar “Mais” no rodapé, expandindo uma seção nativa com Nova entrada, Escanear QR da tela, Importar, Exportar e Sair; Configurações permanece no final do painel, fora da seção; Bloquear fica à direita do cabeçalho. Preservar busca e cursor em memória ao reabrir antes de 30 segundos na mesma sessão.
- Abrir uma janela de gerenciamento independente, com navegação para contas, cadastro/edição, transferências e configurações. Reaproveitar Vue e os formulários existentes nessa janela; clicar fora dela não a oculta.
- Introduzir leitura de QR por seleção de uma região da tela, conforme a escolha do usuário, com captura nativa e decodificação local. A conta passa por revisão antes da confirmação; imagem e URI secreta não são gravadas em arquivos temporários nem copiadas para o clipboard.
- Reutilizar o core Rust, Keychain tradicional e adaptador estável de LocalAuthentication. Coordenar autorização, visibilidade, bloqueio e respostas assíncronas entre as duas superfícies sem mudar a política de autenticação.
- Corrigir a continuidade com certificado local e dono fixo dos itens, sem conta Apple. Após comprovar que o login usa partições presas ao CDHash, acrescentar um helper imutável e transporte nativo privado; certificado sozinho não é prova de atualização compatível. A transferência entre donos usa backup pela UI e namespace próprio, preservando os anteriores. Recusas encerram a operação sem diálogos de senha do Keychain, reconexão ou leituras automáticas.
- Ampliar testes de coordenação nativa, busca, HOTP, integração da janela e QR com dados sintéticos, registrando separadamente as verificações reais de hardware/permissões.

- Confirmar a cópia autorizada por clique pela cor do OTP por dois segundos, sem mensagem visível nem mudança de altura; agrupar cadeado/texto em Bloquear com margens simétricas.

## Capabilities

### New Capabilities

- `native-otp-quick-access`: painel AppKit, desbloqueio iniciado pelo clique, busca/lista/cópia, seção Mais e retomada transitória.
- `management-window`: janela independente de gerenciamento, navegação para tarefas existentes e coordenação de sessão/permissões com o painel nativo.
- `screen-qr-enrollment`: seleção de área da tela, captura/decodificação local de QR OTP, revisão e gravação autorizada.
- `local-vault-upgrades`: assinatura local persistente, validação de atualizações e migração inicial por backup com preservação do cofre anterior.

### Modified Capabilities

Nenhuma especificação foi publicada em `openspec/specs/`. A mudança original `create-macos-menu-bar-authenticator` permanece aberta com suas pendências manuais; esta mudança acrescenta os contratos das novas superfícies e substitui sua apresentação cotidiana, preservando os contratos de cofre, OTP e backups já implementados.

## Impact

Afeta `src-tauri/src/lib.rs`, a coordenação de sessão em `application/`, os adaptadores em `platform/macos/`, comandos/capabilities, `src/app/` e testes/documentação. O domínio OTP e o codec de backups claros/v3, inclusive enums numéricos compatíveis, permanecem a referência de comportamento.

AppKit será acessado pelos bindings `objc2` já adotados. A captura e a leitura de QR acrescentam integrações com ScreenCaptureKit e Vision, com dependências selecionadas e fixadas na implementação. Manter macOS 13 como mínimo exige um caminho compatível para captura, sem usar incondicionalmente APIs mais recentes. A permissão de gravação da tela é solicitada somente ao iniciar o scanner.

Não inclui câmera, QR de arquivo, Google migration, novos tipos OTP, sincronização, notarização, conta Apple ou alteração de formato dos registros. A assinatura local e a migração foram acrescentadas após reproduzir a regressão de atualização ad hoc e receber a escolha explícita do usuário. A experiência é inspirada na imagem de referência; não depende de APIs privadas nem promete reproduzir pixel a pixel o menu Wi-Fi do sistema. A confirmação anterior de Touch ID não comprova a nova coordenação de interface.

## Recuperação autorizada em 08/12/2026

O usuário rejeitou a distribuição web `v0.0.2` e determinou que a beta nativa instalada seja a UI obrigatória dessa versão. A recuperação preserva histórico/assets/bundles para auditoria posterior, retira a distribuição rejeitada, recupera a fonte nativa com seus refinamentos locais e alinha a versão em `0.0.2`. Publicação e substituição da tag/histórico foram explicitamente autorizadas nesta solicitação. Não incorporar a migração React posterior nem reaplicar os recursos web rejeitados. A referência, os backups e os limites de reconstrução estão em `docs/recovery/2026-12-08-native-baseline.md`.
