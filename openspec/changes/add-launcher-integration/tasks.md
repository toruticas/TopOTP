# Tasks

## 1. Preferências e integração nativa

- [x] 1.1 Implementar caso de uso/portas de preferências e validação/rollback de atalhos, com testes sintéticos de conflito, persistência e estados de login.
- [x] 1.2 Integrar registro global Rust, arquivo atômico e ServiceManagement; atualizar dependências/licenças e verificar compilação, isolamento dev/E2E e erros/estado real sem habilitar login pessoal.
- [x] 1.3 Reforçar instância única antes do cofre e encaminhamento da abertura, com testes de concorrência/liberação e pedido retido até o painel estar pronto.

## 2. Configurações e contratos

- [x] 2.1 Expor somente comandos específicos de preferências com DTOs gerados/allowlist; verificar contrato Rust/TypeScript e negação de APIs genéricas de plugin.
- [x] 2.2 Adicionar Configurações acessíveis bloqueado, captura/remoção de atalho e controle de início de sessão; testar foco, Escape/composição, estado pendente/erros e ausência de leitura do cofre.
- [x] 2.3 Documentar padrão, conflitos, Spotlight, login e limites nativos nos guias/AGENTS e roteiro manual, distinguindo testes sintéticos de execução real.

## 3. Integração e evidências

- [x] 3.1 Executar suites frontend/Rust/E2E, build/checks de qualidade e validação OpenSpec estrita, registrando evidência sem declarar hotkey físico, assinatura/login após reinício ou Spotlight real comprovados por mocks.

## Evidências de validação

Em 03/12/2026, passaram 148 testes: 82 unitários Rust, 1 de interoperabilidade, 58 frontend e 7 E2E no WKWebView. Passaram também typecheck, ESLint, Prettier, Clippy com warnings como erros, rustfmt, build frontend e validação OpenSpec estrita. O inventário de licenças foi regenerado para 311 dependências após substituir o plugin single-instance.

O lease/canal foi exercitado com subprocessos sintéticos simultâneos, término abrupto, preservação do inode e pedido anterior à prontidão. O registro de atalho e o login foram exercitados por portas sintéticas, incluindo conflitos/rollback/estado pendente e configurações com cofre bloqueado. O parser real do plugin confirmou a tecla física do padrão. Na automação, a preparação de foco/seleção pode ser refeita após ocultação pelo host; uma tecla HOTP aceita nunca é reenviada pelo helper.

Nenhum login pessoal foi habilitado, nenhum Keychain pessoal foi acessado e nenhum bundle de distribuição foi gerado. Hotkey físico entre apps, Spotlight no `.app` instalado, ServiceManagement com assinatura ad hoc/aprovação e novo login continuam pendentes no roteiro de `docs/native-verification.md`.

Após o usuário confirmar o merge da [PR #3](https://github.com/toruticas/TopOTP/pull/3) e solicitar a release, `v0.0.2` foi publicada em 07/12/2026 a partir do commit `a4ea154117cce2e5e1065efa36cca62acb05f4e1` da `main`, pela [execução 47845790540](https://github.com/toruticas/TopOTP/actions/runs/47845790540). O pipeline repetiu os 148 testes e inspecionou os bundles Apple Silicon/Intel antes de publicar os dois DMGs e `SHA256SUMS`. A tag, o estado estável/latest e os hashes dos arquivos baixados foram conferidos. Ambos os DMGs passaram também por inspeção independente em montagem somente leitura: versão/bundleVersion `0.0.2`, arquiteturas `arm64`/`x86_64`, mínimo macOS 13, assinatura ad hoc válida e ausência de componentes de automação/Node/Chromium. Nenhum app foi iniciado; as verificações manuais anteriores permanecem pendentes. Hashes e origem estão em `docs/releases/v0.0.2.md`; evidências locais ficam em `.artifacts/releases/v0.0.2/`.

## Workflow follow-up

- Revisar e arquivar a mudança após aceitar os resultados; verificações manuais nativas pendentes permanecem explicitamente documentadas.
