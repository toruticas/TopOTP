# TopOTP

[English](README.md) · **Português (Brasil)**

TopOTP é um autenticador TOTP e HOTP que funciona offline na barra de menus do macOS. Desbloqueie com o Touch ID ou a senha do Mac, busque uma conta e pressione Return para copiar o código. Você não precisa de uma conta Apple.

[Baixar a v0.0.2 para Apple Silicon](https://github.com/toruticas/TopOTP/releases/tag/v0.0.2) · [Notas da versão e hash do pacote](docs/releases/v0.0.2.md) · [Uso e recuperação](docs/usage.md)

<img src="docs/recovery/native-probe-one-expanded.png" width="380" alt="Painel do TopOTP com uma conta fictícia, o código atual, a prévia do próximo código e o menu Mais expandido">

## Primeiro uso

1. Abra o TopOTP, clique no ícone na barra de menus e autorize o desbloqueio no macOS.
2. Expanda **Mais**. Escolha **Nova entrada** para cadastrar uma conta manualmente, **Escanear QR da tela** para selecionar um QR na tela ou **Importar** para revisar um backup.
3. Confirme a conta. Clique na linha para copiar o código atual ou use ⌘F para buscar, as setas para selecionar e Return para copiar. Para HOTP, escolha **Gerar próximo** para avançar o contador.
4. Selecione **Bloquear** para fechar o cofre. O TopOTP limpa o código da área de transferência após 30 segundos ou ao bloquear, desde que você não tenha copiado outra coisa.

Ao migrar uma conta HOTP, exporte o backup imediatamente antes da troca e pare de gerar códigos no aplicativo antigo. Os dois contadores não se sincronizam.

## Como funciona

- **[AppKit](src-tauri/src/platform/macos/quick_access/)** exibe o painel nativo, filtra as contas e mostra uma prévia do próximo TOTP. O leitor de QR usa ScreenCaptureKit e Vision localmente. Imagens e URIs reconhecidas ficam fora da janela web.
- **[Rust](src-tauri/src/domain/otp.rs)** gera os códigos e a camada de aplicação salva o próximo contador HOTP antes de exibir o código. O núcleo autoriza cada sessão. Um [componente nativo](src-tauri/src/platform/macos/vault_helper.rs) guarda os dados das contas no Keychain do macOS. O Touch ID protege a sessão. Os itens do Keychain não exigem biometria individualmente.
- **[Vue 3 e TypeScript](src/app/App.vue)** compõem a janela de gerenciamento em WebKit. Só essa janela local pode usar os [comandos tipados do Tauri 2](src/lib/ipc/) para gerenciar contas, configurações e transferências.

O TopOTP aceita SHA-1, SHA-256 e SHA-512, códigos de 6 a 8 dígitos e períodos TOTP personalizados. Na importação, você pode revisar e selecionar contas de backups JSON em texto claro ou Authenticator v3 criptografados. A exportação usa o formato v3 criptografado por padrão.

Os [testes de compatibilidade](docs/upstream-compatibility.md) exercitam as funções originais do [Authenticator](https://github.com/Authenticator-Extension/Authenticator). Os testes de ponta a ponta usam adaptadores nativos simulados. Ainda faltam testes com a extensão completa no navegador e algumas [verificações em hardware](docs/native-verification.md).

## Compilar a partir do código-fonte

Use macOS com Xcode Command Line Tools, Node.js 24.21.0, npm 11.19.0 e Rust 1.99.0. Execute os comandos na raiz do repositório.

```sh
npm ci
npm run tauri:dev
```

Execute `npm run tauri:build` para gerar os pacotes `.app` e `.dmg` com assinatura local, sem notarização. Para manter o acesso ao cofre nas atualizações, preserve o certificado, o identificador do aplicativo e o componente assinado que acessa o Keychain. Builds ad hoc de CI não têm acesso ao cofre.

A versão nativa v0.0.2 substitui um pacote anterior com o mesmo número. Se você baixou a versão anterior, consulte o [registro da substituição](docs/recovery/2026-12-08-native-baseline.md) e confira o hash atual. O pacote requer Apple Silicon e macOS 13 ou posterior. A validação no macOS 13 ainda está pendente. Não há pacote Intel para esta versão.

Consulte o [guia de desenvolvimento](docs/development.md) e as listas de verificação do [painel nativo e leitor de QR](openspec/changes/native-macos-quick-access/tasks.md) e do [autenticador](openspec/changes/create-macos-menu-bar-authenticator/tasks.md).

## Licença

[MIT](LICENSE). Consulte as [atribuições](THIRD_PARTY_NOTICES.md) e a [origem dos dados de teste](tests/fixtures/README.md) para detalhes sobre o código e os dados de terceiros usados nos testes.
