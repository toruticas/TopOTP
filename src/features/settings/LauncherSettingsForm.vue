<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref } from 'vue';
import { api, errorMessage, type LauncherSettings } from '../../lib/ipc';

const emit = defineEmits<{ close: [] }>();
const defaultShortcut = 'Control+Alt+Super+KeyT';
const settings = ref<LauncherSettings | null>(null);
const loading = ref(false);
const saving = ref(false);
const busy = computed(() => loading.value || saving.value);
const capturing = ref(false);
const draft = ref<string | null>(null);
const captureError = ref('');
const error = ref('');
const notice = ref('');
const captureElement = ref<HTMLInputElement>();
const alterButton = ref<HTMLButtonElement>();
let generation = 0;
let disposed = false;
let pendingMutation: Promise<void> | null = null;

const modifierNames: Record<string, string> = {
  Control: 'Control',
  Alt: 'Option',
  Shift: 'Shift',
  Super: 'Command',
};
const modifierSymbols: Record<string, string> = {
  Control: '⌃',
  Alt: '⌥',
  Shift: '⇧',
  Super: '⌘',
};
function shortcutLabel(shortcut: string | null, spoken = false) {
  if (!shortcut) return 'Nenhum';
  return shortcut
    .split('+')
    .map((key) =>
      key.startsWith('Key')
        ? key.slice(3)
        : ((spoken ? modifierNames[key] : modifierSymbols[key]) ?? key),
    )
    .join(spoken ? ' + ' : '');
}
const shortcutIssue = computed(() => {
  switch (settings.value?.shortcutIssue) {
    case 'unavailable':
      return 'Não foi possível ativar o atalho salvo. Escolha outra combinação ou desative-o.';
    case 'invalid':
      return 'O atalho salvo é inválido. Escolha outra combinação ou restaure o padrão.';
    case 'storage':
      return 'Não foi possível ler ou salvar as preferências do atalho. Atualize o estado para tentar novamente.';
    default:
      return '';
  }
});
const loginStatus = computed(() => {
  switch (settings.value?.launchAtLogin) {
    case 'enabled':
      return 'Ativado. O TopOTP será iniciado ao entrar no macOS.';
    case 'disabled':
      return 'Desativado.';
    case 'requiresApproval':
      return 'Aprovação pendente. Ative TopOTP em Ajustes do Sistema > Geral > Itens de Início de Sessão.';
    case 'unsupported':
      return 'Disponível no aplicativo TopOTP instalado. Este build não pode alterar o início de sessão.';
    case 'unavailable':
      return 'Não foi possível consultar o início automático. Atualize o estado para tentar novamente.';
    default:
      return '';
  }
});
const loginUnavailable = computed(() =>
  ['unsupported', 'unavailable'].includes(settings.value?.launchAtLogin ?? ''),
);

function cancelCapture(restoreFocus = false) {
  capturing.value = false;
  draft.value = null;
  captureError.value = '';
  if (restoreFocus)
    void nextTick(() => {
      if (!disposed) alterButton.value?.focus();
    });
}
function cancelWithEscape(event: KeyboardEvent) {
  if (!capturing.value) return;
  event.stopPropagation();
  if (event.isComposing || event.keyCode === 229) return;
  event.preventDefault();
  cancelCapture(true);
}
async function refresh() {
  cancelCapture();
  if (pendingMutation) await pendingMutation;
  if (disposed) return;
  const ticket = ++generation;
  loading.value = true;
  error.value = '';
  notice.value = '';
  try {
    const value = await api.launcherSettings();
    if (!disposed && ticket === generation) settings.value = value;
  } catch (cause) {
    if (!disposed && ticket === generation) error.value = errorMessage(cause);
  } finally {
    if (!disposed && ticket === generation) loading.value = false;
  }
}
async function mutate(
  work: () => Promise<LauncherSettings>,
  success: (value: LauncherSettings) => string,
) {
  if (busy.value || disposed) return;
  const ticket = ++generation;
  saving.value = true;
  error.value = '';
  notice.value = '';
  const operation = (async () => {
    try {
      const value = await work();
      if (!disposed && ticket === generation) {
        settings.value = value;
        cancelCapture();
        notice.value = success(value);
      }
    } catch (cause) {
      if (!disposed && ticket === generation) {
        error.value = errorMessage(cause);
        try {
          const value = await api.launcherSettings();
          if (!disposed && ticket === generation) settings.value = value;
        } catch {
          // Keep the mutation error and the last confirmed snapshot.
        }
      }
    } finally {
      if (!disposed && ticket === generation) saving.value = false;
    }
  })();
  pendingMutation = operation;
  await operation;
  if (pendingMutation === operation) pendingMutation = null;
}
async function beginCapture() {
  if (busy.value) return;
  capturing.value = true;
  draft.value = null;
  captureError.value = '';
  error.value = '';
  notice.value = '';
  await nextTick();
  if (!disposed && capturing.value) captureElement.value?.focus();
}
function captureShortcut(event: KeyboardEvent) {
  if (!capturing.value || busy.value) return;
  if (event.key === 'Tab') return;
  event.stopPropagation();
  if (event.isComposing || event.keyCode === 229) return;
  if (event.key === 'Escape') {
    event.preventDefault();
    cancelCapture(true);
    return;
  }
  if (event.repeat) {
    event.preventDefault();
    return;
  }
  if (['Control', 'Alt', 'Shift', 'Meta'].includes(event.key)) return;
  event.preventDefault();
  const modifiers = [
    event.ctrlKey ? 'Control' : null,
    event.altKey ? 'Alt' : null,
    event.shiftKey ? 'Shift' : null,
    event.metaKey ? 'Super' : null,
  ].filter((value): value is string => value !== null);
  if (
    !/^Key[A-Z]$/.test(event.code) ||
    modifiers.length < 2 ||
    (!event.ctrlKey && !event.metaKey)
  ) {
    captureError.value =
      'Use uma letra com pelo menos dois modificadores, incluindo Control ou Command.';
    return;
  }
  draft.value = [...modifiers, event.code].join('+');
  captureError.value = '';
}
async function setShortcut(shortcut: string | null) {
  await mutate(
    () => api.setGlobalShortcut(shortcut),
    (value) =>
      value.globalShortcut === null
        ? 'Atalho desativado.'
        : value.shortcutActive
          ? 'Atalho salvo e ativado.'
          : 'Preferência salva. O atalho ainda não está ativo.',
  );
}
async function changeLogin(event: Event) {
  const input = event.target as HTMLInputElement;
  const enabled = input.checked;
  input.checked = settings.value?.launchAtLogin === 'enabled';
  await setLogin(enabled);
}
async function setLogin(enabled: boolean) {
  await mutate(
    () => api.setLaunchAtLogin(enabled),
    (value) =>
      value.launchAtLogin === 'requiresApproval'
        ? 'Solicitação enviada. A aprovação do macOS ainda está pendente.'
        : value.launchAtLogin === 'enabled'
          ? 'Início com o macOS ativado.'
          : value.launchAtLogin === 'disabled'
            ? 'Início com o macOS desativado.'
            : 'O início com o macOS não foi confirmado. Confira o estado informado.',
  );
}

defineExpose({ refresh, cancelCapture });
onMounted(() => void refresh());
onBeforeUnmount(() => {
  disposed = true;
  generation++;
});
</script>

<template>
  <section
    class="form-stack launcher-settings"
    aria-labelledby="launcher-settings-heading"
    @keydown.esc="cancelWithEscape"
  >
    <div class="section-title">
      <h2 id="launcher-settings-heading">Configurações</h2>
      <button type="button" @click="emit('close')">Voltar</button>
    </div>
    <p v-if="error" class="message error" role="alert">{{ error }}</p>
    <p v-if="notice" class="message" role="status">{{ notice }}</p>
    <p v-if="loading" class="hint" role="status">Atualizando configurações…</p>
    <template v-if="settings">
      <div class="form-stack">
        <h3>Atalho global</h3>
        <p class="hint">Abre o TopOTP de qualquer aplicativo.</p>
        <p>
          Atalho atual:
          <strong :aria-label="shortcutLabel(settings.globalShortcut, true)">
            {{ shortcutLabel(settings.globalShortcut) }}
          </strong>
        </p>
        <p v-if="shortcutIssue" class="message error" role="alert">
          {{ shortcutIssue }}
        </p>
        <p v-else class="hint">
          {{
            settings.shortcutActive
              ? 'Atalho ativo.'
              : settings.globalShortcut
                ? 'Atalho não está ativo.'
                : 'Atalho desativado.'
          }}
        </p>
        <div class="settings-actions">
          <button
            v-if="!capturing"
            ref="alterButton"
            type="button"
            :disabled="busy"
            @click="beginCapture"
          >
            Alterar
          </button>
          <button
            type="button"
            :disabled="busy || !settings.globalShortcut"
            @click="setShortcut(null)"
          >
            Desativar atalho
          </button>
          <button
            type="button"
            :disabled="busy"
            @click="setShortcut(defaultShortcut)"
          >
            Restaurar padrão
          </button>
        </div>
        <template v-if="capturing">
          <label>
            Nova combinação
            <input
              ref="captureElement"
              type="text"
              readonly
              autocomplete="off"
              :disabled="busy"
              :value="draft ? shortcutLabel(draft) : 'Pressione a combinação…'"
              :aria-label="
                draft
                  ? `Nova combinação: ${shortcutLabel(draft, true)}`
                  : 'Pressione a combinação do atalho'
              "
              aria-describedby="shortcut-capture-help shortcut-capture-status"
              @keydown="captureShortcut"
            />
          </label>
          <p id="shortcut-capture-help" class="hint">
            Use uma letra e dois ou mais modificadores, incluindo Control ou
            Command. Escape cancela; Tab mantém a navegação.
          </p>
          <p
            id="shortcut-capture-status"
            class="hint"
            :role="captureError ? 'alert' : 'status'"
          >
            {{
              captureError ||
              (draft
                ? `Combinação escolhida: ${shortcutLabel(draft, true)}.`
                : 'Aguardando uma combinação.')
            }}
          </p>
          <div class="settings-actions">
            <button
              class="primary"
              type="button"
              :disabled="busy || !draft || !!captureError"
              @click="setShortcut(draft)"
            >
              {{ saving ? 'Salvando…' : 'Salvar atalho' }}
            </button>
            <button type="button" :disabled="busy" @click="cancelCapture(true)">
              Cancelar
            </button>
          </div>
        </template>
      </div>
      <div class="form-stack">
        <label class="selection">
          <input
            type="checkbox"
            :checked="settings.launchAtLogin === 'enabled'"
            :disabled="busy || loginUnavailable"
            aria-describedby="login-startup-status"
            @change="changeLogin"
          />
          <span>Iniciar com o macOS</span>
        </label>
        <p
          id="login-startup-status"
          class="hint"
          :role="settings.launchAtLogin === 'unavailable' ? 'alert' : 'status'"
        >
          {{ loginStatus }}
        </p>
        <button
          v-if="settings.launchAtLogin === 'requiresApproval'"
          type="button"
          :disabled="busy"
          @click="setLogin(false)"
        >
          Desativar início pendente
        </button>
        <p class="hint">
          Executa na barra de menus ao entrar. O cofre continua bloqueado.
        </p>
      </div>
    </template>
    <button type="button" :disabled="busy" @click="refresh">
      Atualizar estado
    </button>
  </section>
</template>
