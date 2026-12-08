# Recuperação da UI nativa — 08/12/2026

O usuário rejeitou a distribuição web `v0.0.2` publicada em 07/12 e determinou que a beta instalada fosse a referência obrigatória da `v0.0.2`. Autorizou retirar a distribuição rejeitada, corrigir o histórico e manter backup para analisar as diferenças posteriormente. Esta recuperação não redesenha a UI nem incorpora funcionalidades da linha rejeitada.

## Referência aprovada

- Aplicativo local: `/Applications/TopOTP.app`, versão declarada `0.0.1-beta.1`, Apple Silicon.
- SHA-256 do executável preservado: `3a2963fdd3d0d594784ef5c79aa0f4ad38087a7cb22bc09b5374eaf37ddc4ae2`.
- UI: painel AppKit com superfície/material nativo, linhas compactas, prévia do próximo TOTP, feedback de cópia e Mais expansível; gerenciamento em janela Vue separada.
- Helper SHA-256: `93afd286298409503807512ae7fef70496f19dcf0036a53ecda9323072f435b3`; CDHash `72e012463de2b5aa9da098d75ac1e5e6451aa6b8`.
- Certificado existente: `8281259D9CA4FB7DBF1BF1DFE4E5066A0FFA006A`. Nenhuma chave privada integra o backup, o Git ou a distribuição.

O número beta sozinho não identifica essa fonte. A tag publicada `v0.0.1-beta.1` aponta para `530bf1c`; o instalado inclui mudanças nativas posteriores que não estavam integralmente commitadas. A linha `main` usada na distribuição rejeitada seguiu outra apresentação. A afirmação anterior de que aquela distribuição incluía toda a UI instalada estava errada.

## Preservação da distribuição rejeitada

Antes da retirada foram conferidos os hashes dos assets e copiados os dois bundles completos, o histórico Git e a fonte local não commitada, sem dados de cofres:

- Branch remota: `archive/rejected-web-ui-20261208`, commit `a07f61ab155fb2d24ca0e9b428502e7141c7a9e0`.
- Tag arquivada: `archive/v0.0.2-rejected-20261208`, commit `a4ea154117cce2e5e1065efa36cca62acb05f4e1`.
- Release de backup em rascunho no GitHub, com os três assets originais, fora da distribuição pública.
- Backup local: `~/workspace/TopOTP-backups/2026-12-08-rejected-v0.0.2/`; contém `history-all-refs.bundle` verificado, `inventory.json`, metadados/notas/assets originais, `approved-beta/`, `rejected-web/` e snapshot da fonte de trabalho.
- Hashes dos DMGs retirados: Apple Silicon `ab421e7bf4636a7e834845377c0d4c2f8fd6649496237582080bc410e18c09ca`; Intel `a77bad6cacbb0c8cc96e62e48fbc9e2756354809eaffb6d5122842459d967460`.

A release/tag pública rejeitada foi removida; a cópia `/Applications/TopOTP 0.0.2.app` foi encerrada pelo caminho exato e movida ao backup. O app nativo aprovado e seu helper continuaram preservados. Nenhum arquivo de cofre, seed, senha ou backup pessoal foi lido ou removido. A análise detalhada entre as linhas fica para uma etapa posterior.

## Fonte recuperada e limites

A reconstrução parte de `fba605b90d32a9bd7163c8ba496751b5e59f9596`, incluindo os refinamentos AppKit recuperados de 16/10. Os arquivos sobreviventes `panel.rs`, `quick_access/{appearance,surface,layout}.rs` e `shell.rs` foram preservados; `quick_access/mod.rs`, cópia no core e seus testes tiveram os blocos nativos recuperados seletivamente. Frontend Vue, autenticação, sessão, codecs e helper permanecem na base nativa. As alterações React/inatividade posteriores foram excluídas desta recuperação. As duas adaptações do probe pertencem somente ao harness sintético.

Não existe snapshot completo que prove criptograficamente a equivalência da fonte com o executável antigo. O bundle preservado continua sendo a referência visual. A reconstrução passou em 82 testes Rust e 85 verificações AppKit, com capturas sintéticas; isso não substitui comparação humana, Touch ID, VoiceOver ou testes de captura real. A nova versão deve mostrar `0.0.2` também em Geral; mudar só o plist do executável beta não atenderia esse requisito.

O build funcional usa o certificado existente e o helper ARM byte a byte igual ao aprovado. A identidade de atualização deve passar no preflight nativo antes de instalar. Não recompilar/trocar o helper para destravar o build. Uma arquitetura sem esse artefato fixo não recebe automaticamente um pacote funcional nesta recuperação.

Os hashes dos arquivos recuperados estão no [manifesto de fonte](2026-12-08-source-manifest.json). As capturas abaixo foram produzidas pelo probe AppKit com contas públicas sintéticas; não são imagens do cofre pessoal nem prova de equivalência binária com a instalação antiga.

![Painel nativo recuperado com uma conta sintética](native-probe-one.png)

![Mais expandido no painel nativo recuperado](native-probe-one-expanded.png)

## Verificações do candidato

Passaram 112 testes automatizados (82 Rust, 1 interoperabilidade, 23 frontend e 6 E2E), além de 85 verificações AppKit. Typecheck, ESLint, formatação e Clippy também passaram. Os testes de versão foram atualizados para `0.0.2` sem alterar a apresentação. O build ARM usa o helper e os metadados byte a byte iguais aos da beta preservada; inspeção nativa e preflight aprovaram `normalUpdateCompatible=true` e `migrationRequired=false`, sem abrir o Keychain nessa comparação.

A prova de upgrade no login real passou em 12 asserções e confirmou duas limpezas, usando somente namespaces aleatórios e dados sintéticos. Dois clientes diferentes conseguiram leitura/atualização/rollback pelo helper, e assinatura/pin/namespace incorretos foram recusados. Helper, certificado e metadados permaneceram idênticos. Essa prova não testa Touch ID humano nem lê contas pessoais.

A restauração conserva o lockfile da linha nativa. Em 08/12, a auditoria de produção retornou zero vulnerabilidades; a instalação das ferramentas reportou 37 alertas de desenvolvimento. As atualizações feitas na linha rejeitada continuam no backup para avaliação posterior, sem reaplicação automática nesta recuperação da UI.

O candidato nativo foi instalado em `/Applications/TopOTP.app` e reiniciado bloqueado. Executável SHA-256 `6327850a576bd3d17fcd7ee6b8682c533fde62b65e314439c3861f3acc7180d2`, helper preservado e plist `0.0.2` conferidos no destino. O bundle original completo também foi movido a `original-approved-beta/` no backup. O instalador não acessou dados do cofre. O DMG ARM tem SHA-256 `103022e8f860ab5fde06dce520e3b637f43f7842278cc46fd2b8a0672d7f9ce7`.

A tentativa de preparar Intel nativo foi recusada antes da compilação: existe um cofre do helper e o artefato fixo x86 não está preservado. A proteção não foi contornada, nenhum helper x86 foi criado e o helper ARM/certificado permaneceram inalterados. O pacote web Intel rejeitado não foi reaproveitado. Essa arquitetura exige recuperação/planejamento explícito do artefato antes de nova distribuição funcional.

## Histórico e distribuição corrigidos

A `main` foi reposicionada, com lease para o SHA remoto arquivado, sobre a linha nativa no commit `95ccb2a9c1a68f6d4d1e7b82c3037c12df25bd3b`. A tag anotada `v0.0.2` aponta para esse commit e registra a substituição da distribuição rejeitada. A release nativa foi publicada às 18:46:07 UTC de 08/12/2026, estável/latest, com o DMG ARM e `SHA256SUMS`. O download foi conferido e o bundle publicado inspecionado em montagem somente leitura, preservando a assinatura e o helper. Nenhum pacote Intel incorreto continua entre os assets dessa versão.

Os arquivos/fontes rejeitados continuam disponíveis apenas no backup documentado. A análise detalhada das divergências está adiada; o registro atual fixa os fatos necessários para evitar outra publicação da linha errada.

## Critério para próximas versões

A UI nativa desta referência é obrigatória. Antes de publicar, executar os testes nativos, revisar a janela `management` e o popover AppKit, inspecionar o bundle com o inspetor desta linha e preservar o helper. Contagens de testes e assinatura da distribuição web retirada não qualificam esta fonte. Qualquer futura troca de apresentação exige pedido explícito; não inferir equivalência por um número de versão ou uma tag antiga.
