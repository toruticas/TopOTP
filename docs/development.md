# Desenvolvimento

TopOTP usa Vue 3/TypeScript/Vite no WebKit do macOS e Tauri 2/Rust no core. Não há backend remoto nem Chromium/Node no aplicativo empacotado.

## Pré-requisitos

- macOS, Xcode Command Line Tools/SDK instalado com `xcode-select --install`.
- Node **24.21.0**, npm **11.19.0**, Rust **1.99.0**. `.nvmrc`, `engines`, `rust-toolchain.toml` e ambos os lockfiles fixam o ambiente.
- Nenhuma conta Apple, certificado Developer ID ou perfil de provisionamento para build local. A assinatura ad hoc é feita pelo bundler.

Nesta máquina foi usado macOS 27.0.1/arm64 com CLT; macOS 13 é o deployment target declarado, ainda sem execução nesse sistema.

## Comandos

```sh
rtk proxy npm ci
rtk proxy npm run tauri:dev
rtk proxy npm run typecheck
rtk proxy npm run lint
rtk proxy npm run format:check
rtk proxy npm run test
rtk proxy npm run test:rust
rtk proxy npm run test:interop
rtk proxy npm run check:rust
rtk proxy npm run format:rust
rtk proxy npm run test:e2e
rtk proxy npm run tauri:build
```

`nvm` é uma função shell: use `nvm use` na sua sessão antes dos comandos, ou ative a versão com `rtk proxy zsh -lc 'source ~/.nvm/nvm.sh && nvm use'` na sessão correspondente. O Node global não foi substituído. `npm run dev` abre somente a interface de desenvolvimento; Keychain e autenticação requerem `tauri:dev` ou o `.app`.

`npm run bindings` regenera `src/lib/ipc/generated.ts` a partir dos DTOs Rust. O teste Rust compara o arquivo gerado e falha em contratos desatualizados. Não edite esse arquivo manualmente. `npm run licenses` atualiza as atribuições de dependências empacotadas após mudanças de lockfiles. `npm run fixtures` regenera somente fixtures públicas/sintéticas usando CryptoJS e Argon2 de referência; não use contas reais.

## Camadas e testes

- `src-tauri/src/domain`: conta/segredo e OTP, sem dependência de Tauri/frameworks Apple.
- `application`: sessão, coordenador, cofre, commits e transferências; adaptadores injetados pelas interfaces de `ports`/`vault`.
- `platform/macos`: Security, LocalAuthentication, clipboard e observadores nativos.
- `compatibility`: URI e formato Authenticator v3; CBC/MD5 existem apenas no envelope de interoperabilidade.
- `commands`: IPC específico, autorização da janela/origem e diálogos nativos.
- `src/features`: formulários; `src/lib/ipc`: contratos/cliente; `src/app`: apresentação transitória e descarte de respostas antigas.

A suíte cobre RFC 4226/6238, mudanças de relógio, defaults/URIs, fixtures cruzadas, recuperação, falhas de gravação, concorrência HOTP e revogação durante trabalho. `test:interop` executa importação/exportação/OTP originais da extensão contra o Rust, nos dois formatos e sentidos, sem rede; faz parte de `test:rust` e requer as dependências npm instaladas. Vitest verifica estados e limpeza de formulários. WebdriverIO dirige o WKWebView real usando o provider embedded: importação com/sem senha, múltiplas chaves, senha incorreta/cancelamento, exportação clara/v3, reimportação e duplicatas com HOTP mais recente. Exportações do app também passam pelo importador original.

As cinco correções da revisão preparadas para `v0.0.1` passaram em 66 testes: 45 Rust (44 unitários e 1 de interoperabilidade), 17 frontend e 4 E2E no WKWebView com adaptadores sintéticos. A identidade da cópia foi exercitada em pasteboard nativo isolado; os testes de exclusão com falha usam armazenamento simulado. Typecheck, ESLint, Prettier, Clippy, rustfmt e validação OpenSpec estrita também passaram. Essas evidências correspondem ao código revisado, sem afirmar build ou publicação dos artefatos `v0.0.1`.

Em 13/11/2026, a correção da avaliação de segurança acrescentou seis testes Rust e um E2E: HOTP com origem/período diferentes, duplicatas dentro do mesmo arquivo, revalidação após alteração do cofre, preservação da prévia em erros de leitura e períodos TOTP distintos. O estado atualizado passou em 73 testes: 50 unitários Rust, 1 de interoperabilidade, 17 frontend e 5 E2E com adaptadores sintéticos. Quatro regressões falharam no código anterior e passaram após a correção. O commit de importação revalida duplicatas sob o coordenador; falhas de leitura/validação preservam a prévia. Falhas posteriores durante a persistência continuam exigindo reiniciar a importação, com recuperação do cofre pelo journal.

O build E2E vive em `.artifacts/e2e-target`, tem identificador `.e2e` e usa adaptadores sintéticos de autenticação, armazenamento, arquivo e clipboard. O domínio, IPC, commits e codecs são os reais. Não acessa o Keychain do usuário. A feature E2E é proibida em release por `compile_error!`; nenhum parâmetro de ambiente habilita mocks no build normal. Esses testes não comprovam biometria, observação de bloqueio do sistema ou VoiceOver.

O harness escolhe o arquivo sintético copiando-o para `.artifacts/e2e/import-source.json`; somente o build E2E lê esse caminho fixo. Exportações de teste ficam no mesmo diretório. Não use arquivos pessoais nesses testes.

Em 30/11/2026, a navegação por teclado e a cópia do próximo código passaram em 100 testes: 61 unitários Rust, 1 de interoperabilidade, 32 frontend e 6 E2E. Typecheck, lint, formatação, Clippy, build frontend e OpenSpec estrito também passaram. Os novos testes verificam seleção/foco, cópia TOTP atual/próxima, incremento HOTP, falhas de persistência e revogação antes do clipboard. No provider embedded 1.5.0, as teclas especiais omitem os modificadores; o helper `pressShiftEnter` envia o evento DOM completo ao WKWebView. Essa automação usa os adaptadores sintéticos existentes e não comprova teclado físico, VoiceOver ou autenticação nativa. A mudança está documentada em `openspec/changes/add-account-keyboard-navigation/`; nenhum bundle de distribuição foi gerado.

Em 03/12/2026, a integração de invocação/configurações passou em 148 testes: 82 unitários Rust, 1 de interoperabilidade, 58 frontend e 7 E2E. Typecheck, ESLint, Prettier, Clippy, rustfmt, build frontend e OpenSpec estrito também passaram. Subprocessos sintéticos verificam exclusão entre processos simultâneos, recuperação após crash e encaminhamento antes de o painel estar pronto. Os testes de configurações verificam conflitos/rollback do atalho, preferências atômicas, estados de login e acesso com cofre bloqueado. O parser nativo valida o padrão físico; registro global e ServiceManagement usam portas sintéticas na automação. O helper de Shift+Enter recupera foco/seleção após ocultação pelo host e nunca reenvia uma tecla aceita que possa consumir HOTP. O inventário atualizado contém 311 dependências. Hotkey físico, Spotlight no `.app` instalado, aprovação com assinatura ad hoc e inicialização após novo login continuam nas [verificações nativas pendentes](native-verification.md). Nenhuma configuração pessoal de login ou bundle de distribuição foi criado nesta mudança.

O serviço Tauri requer WebdriverIO 9; versões de globals/webdriverio são unificadas por overrides para evitar instâncias de estado distintas. Em 13/11/2026, `npm ci`, `npm audit` completo e `npm audit --omit=dev` passaram, com zero alertas após atualizar a árvore de desenvolvimento. As 25 entradas de produção do lockfile permaneceram idênticas; versões do app e toolchains foram preservadas.

Os overrides de `serialize-javascript`/`undici` aplicam correções nos mesmos majors. Os overrides seletivos de `glob` 14, `minimatch` 11 e `@puppeteer/browsers` 3 exigiram revisar os [changelogs de glob](https://github.com/isaacs/node-glob/blob/main/changelog.md), [minimatch](https://github.com/isaacs/minimatch/blob/main/changelog.md) e [Puppeteer browsers](https://github.com/puppeteer/puppeteer/blob/main/packages/browsers/CHANGELOG.md) e os consumidores instalados. As APIs usadas por WDIO/ESLint/js-beautify continuam disponíveis; versões antigas não afetadas de glob/minimatch foram preservadas. Browsers 3 remove `extract-zip` e a cadeia que trazia `basic-ftp`. Imports de WDIO, descoberta de arquivos, glob/minimatch, Argon2 e esbuild foram exercitados, além das suítes completas. Essa compatibilidade foi verificada com o provider embedded, sem downloads de drivers; reavalie-a antes de habilitar outro provider ou proxy.

## Builds por arquitetura

```sh
rtk proxy rustup target add aarch64-apple-darwin x86_64-apple-darwin
rtk proxy npm run tauri:build -- --target aarch64-apple-darwin --ci
rtk proxy npm run tauri:build -- --target x86_64-apple-darwin --ci
```

O wrapper cria o `.app` ad hoc e empacota o `.dmg` por `hdiutil`, sem automação do Finder. O script DMG padrão do Tauri falhou nesta máquina; o empacotamento direto foi executado com sucesso. O CLI sinaliza depreciação de `hdiutil create` no macOS 27; permanece disponível e é compatível com os sistemas de desenvolvimento anteriores.

Saídas: `src-tauri/target/<target>/release/bundle/{macos,dmg}`. Manifests também são separados: subdiretório `dev` para debug e `vault` para produção no diretório de dados do app, além dos serviços Keychain distintos. `--debug --bundles app` cria somente o `.app` de debug. `scripts/inspect-release.py <app>` verifica assinatura, arquitetura, deployment target e ausência de componentes de testes/Node/Chromium. CI em `.github/workflows/ci.yml` roda verificações sem segredos Apple; os pacotes de release ficam no workflow manual após o merge. Na configuração inicial da CI, a [primeira execução](https://github.com/toruticas/TopOTP/actions/runs/38589241973) passou no job de checks, mas a inspeção de bundle falhou porque o helper chamava RTK, ausente no runner. O helper foi corrigido para chamar as ferramentas macOS diretamente e passou na validação local.

A versão do código é `0.0.2`, com tag de release `v0.0.2`, solicitada após o merge da [PR #3](https://github.com/toruticas/TopOTP/pull/3). A primeira estável `v0.0.1` e a beta histórica `v0.0.1-beta.1` continuam publicadas. Alinhe `package.json`, `package-lock.json`, `src-tauri/Cargo.toml`, `src-tauri/Cargo.lock` e `src-tauri/tauri.conf.json` ao versionar; `node scripts/check-release-version.mjs` verifica esses arquivos na CI. `package-dmg.py` lê a versão do `Info.plist` do `.app`, e `inspect-release.py` confere a correspondência com os manifests.

A release `v0.0.2` foi publicada em 07/12/2026 após o merge confirmado da PR #3 e autorização do usuário. O commit de versionamento [`a4ea154`](https://github.com/toruticas/TopOTP/commit/a4ea154117cce2e5e1065efa36cca62acb05f4e1), na `main`, foi usado pela [execução 47845790540](https://github.com/toruticas/TopOTP/actions/runs/47845790540). Ela repetiu os 148 testes, gerou/inspecionou os builds Apple Silicon/Intel e publicou `TopOTP_0.0.2_aarch64.dmg`, `TopOTP_0.0.2_x64.dmg` e `SHA256SUMS`. Os arquivos foram baixados do GitHub, os hashes conferidos e os DMGs montados somente para leitura para inspeção independente, sem iniciar os apps. As [notas de `v0.0.2`](releases/v0.0.2.md) registram os hashes e os limites nativos; evidências locais ficam em `.artifacts/releases/v0.0.2/`.

Para próximas releases, alinhe manifests/lockfiles e notas na `main` antes de acionar a execução manual controlada. Não versione binários no Git. Registre o commit e a execução usados na publicação; os testes anteriores não substituem a inspeção dos novos bundles. As demais notas em `docs/releases/` preservam o histórico das versões.

O workflow [Publish macOS release](../.github/workflows/release.yml) aceita somente execução manual (`workflow_dispatch`), sem inputs, e exige `refs/heads/main`. O checkout usa o SHA imutável da execução (`github.sha`). Primeiro ele reutiliza as verificações de `ci.yml`; depois executa a matriz Apple Silicon/Intel e o job que publica DMGs e `SHA256SUMS`. A CI do PR executa as verificações sem gerar pacotes de release. Após o merge, acione a publicação com:

```sh
rtk proxy gh workflow run release.yml --repo toruticas/TopOTP --ref main
```

## Segurança nativa

Use `npm run probe:keychain` para o probe Swift e `python3 scripts/native-keychain-probe.py --rust` para o adaptador Rust. Eles criam e removem somente um item sintético em namespace exclusivo. Relatórios ficam em `.artifacts/native-keychain-probe`. `--data-protection` reproduz o modelo antigo bloqueado por entitlement; não é o modelo de produção. Consulte [verificação nativa](native-verification.md) antes de afirmar cobertura de hardware.
