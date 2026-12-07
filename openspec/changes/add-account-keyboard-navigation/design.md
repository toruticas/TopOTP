# Design

## Context

A lista em `src/app/App.vue` já filtra emissor/conta e prioriza fixadas, mas não possui seleção de teclado. Os cartões contêm botões nativos. O comando `copy_code` recalcula TOTP atual ou copia HOTP emitido; `generate_hotp` persiste o incremento antes da emissão. Consulte a motivação em [proposal.md](proposal.md).

## Goals / Non-Goals

**Goals:**

- Seleção por identidade da conta, seguindo a ordem apresentada e sem roubar o foco da busca durante a navegação.
- Operações atual/próxima com a mesma autorização, persistência e limpeza de clipboard das operações existentes.
- Cobertura automatizada de comportamento, corridas e fronteiras de teclado sem acessar credenciais pessoais.

**Non-Goals:**

- Reorganizar contas com as teclas de navegação, adicionar atalhos globais ou alterar os fluxos de backup.
- Migrar armazenamento, adicionar dependências ou gerar/publicar bundles de distribuição.
- Declarar VoiceOver, Touch ID ou hardware nativo novamente verificados por testes simulados.

## Decisions

### Seleção e foco

Manter somente um ID selecionado em memória. Alterar o filtro, entrar na lista e ocultar/reabrir o painel seleciona o primeiro resultado. Atualizações comuns preservam a identidade se ela ainda existir; removê-la escolhe o primeiro resultado. ↑/↓ param nas extremidades e rolam a conta selecionada para a área visível somente durante a navegação. O reset na reabertura preserva busca e rolagem; foco em busca, botões e formulários é retomado. Se o próprio cartão tinha foco de navegação, ele acompanha o novo primeiro cartão selecionado.

O campo de busca mantém foco ao navegar; cartões podem receber foco pelo teclado e atualizar a seleção. Não usar `listbox/option` para envolver cartões com vários botões. Usar borda/marcador e descrição acessível da conta selecionada, além de instruções. Tab e Enter em botões continuam com suas ações nativas. Os atalhos só atuam na busca ou no próprio cartão, com sessão desbloqueada, painel revelado e sem operação pendente; ignoram composição de texto, Ctrl/Alt/Meta e repetição de Enter.

### Cópia do próximo código no core

Estender `copy_code` com uma opção de próximo código, mantendo a cópia atual como padrão para clientes existentes. O frontend envia somente ID, geração de sessão e intenção. Para TOTP, calcular a próxima janela a partir do relógio nativo e do período da conta, sem mudar a apresentação do código atual. Para HOTP, consumir exatamente um contador usando a persistência existente e então copiar o resultado; falha na gravação não libera código. Repetições de cópia atual continuam sem consumir contador.

Preservar a autorização nativa em todas as operações e verificar revogação/expiração antes da escrita no clipboard depois de leituras ou persistência. Um incremento já confirmado não pode ser revertido se a sessão for revogada. Buffers de códigos permanecem transitórios no Rust, e o comando retorna somente status. O registro de identidade da escrita e a limpeza em 30 segundos/bloqueio continuam no adaptador existente.

### Fronteiras preservadas

O Keychain tradicional mantém ACL do aplicativo; LocalAuthentication continua oferecendo Touch ID/senha do macOS para a sessão privada. Bloqueio, suspensão e expiração continuam revogando operações antigas. Não há alteração de importação, origem upstream, licenças ou seed/URI em respostas. Os testes usam contas sintéticas e adaptadores simulados; a validação nativa manual da mudança inicial permanece separada.

## Risks / Trade-offs

- [Enter em botões pode copiar outra conta] → Restringir o alvo dos atalhos e testar controles e formulários.
- [Atualização automática pode perder a seleção] → Preservar ID existente e testar polling, filtro e remoção separadamente.
- [HOTP pode avançar por tecla mantida] → Ignorar repetição de Enter e serializar a ação com o estado ocupado; incrementar apenas em intenção explícita de próximo.
- [Próximo TOTP ainda não é válido] → Diferenciar o aviso de cópia do próximo período e documentar o atalho.
- [Revogação durante persistência] → Verificar autorização antes do clipboard e preservar incremento já persistido, sem copiar resultado antigo.
