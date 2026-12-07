import { flushPromises, mount } from '@vue/test-utils';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import LauncherSettingsForm from './LauncherSettingsForm.vue';
import { api, type LauncherSettings } from '../../lib/ipc';

vi.mock('../../lib/ipc', async (importOriginal) => {
  const original = await importOriginal<typeof import('../../lib/ipc')>();
  return {
    ...original,
    api: Object.fromEntries(
      Object.keys(original.api).map((key) => [key, vi.fn()]),
    ),
  };
});

const initial: LauncherSettings = {
  globalShortcut: 'Control+Alt+Super+KeyT',
  shortcutActive: true,
  shortcutIssue: null,
  launchAtLogin: 'disabled',
};
let wrapper: ReturnType<typeof mount<typeof LauncherSettingsForm>> | undefined;

function deferred<T>() {
  let resolve!: (value: T) => void;
  let reject!: (reason: unknown) => void;
  const promise = new Promise<T>((done, fail) => {
    resolve = done;
    reject = fail;
  });
  return { promise, resolve, reject };
}
beforeEach(() => {
  vi.resetAllMocks();
  vi.mocked(api.launcherSettings).mockResolvedValue({ ...initial });
  vi.mocked(api.setGlobalShortcut).mockResolvedValue({ ...initial });
  vi.mocked(api.setLaunchAtLogin).mockResolvedValue({ ...initial });
});
afterEach(() => {
  wrapper?.unmount();
  wrapper = undefined;
});
async function open() {
  wrapper = mount(LauncherSettingsForm, { attachTo: document.body });
  await flushPromises();
  return wrapper;
}
function button(text: string) {
  return wrapper!.findAll('button').find((item) => item.text() === text)!;
}
function input() {
  return wrapper!.get('input[type=text]');
}
function login() {
  return wrapper!.get('input[type=checkbox]');
}
async function beginCapture() {
  await button('Alterar').trigger('click');
  return input();
}

describe('configurações de abertura do TopOTP', () => {
  it('carrega preferências não secretas sem consultar ou desbloquear o cofre', async () => {
    await open();
    expect(api.launcherSettings).toHaveBeenCalledOnce();
    expect(wrapper!.text()).toContain('⌃⌥⌘T');
    expect(wrapper!.get('strong').attributes('aria-label')).toBe(
      'Control + Option + Command + T',
    );
    expect(wrapper!.text()).toContain('Atalho ativo.');
    expect((login().element as HTMLInputElement).checked).toBe(false);
    expect(api.list).not.toHaveBeenCalled();
    expect(api.codes).not.toHaveBeenCalled();
    expect(api.unlock).not.toHaveBeenCalled();
    expect(api.setLaunchAtLogin).not.toHaveBeenCalled();
    await button('Voltar').trigger('click');
    expect(wrapper!.emitted('close')).toHaveLength(1);
  });

  it('captura a tecla física com foco e só aplica o rascunho ao salvar', async () => {
    await open();
    const field = await beginCapture();
    expect(document.activeElement).toBe(field.element);
    await field.trigger('keydown', {
      key: 'å',
      code: 'KeyA',
      ctrlKey: true,
      altKey: true,
      shiftKey: true,
      metaKey: true,
    });
    expect((field.element as HTMLInputElement).value).toBe('⌃⌥⇧⌘A');
    expect(wrapper!.get('strong').text()).toBe('⌃⌥⌘T');
    expect(api.setGlobalShortcut).not.toHaveBeenCalled();
    vi.mocked(api.setGlobalShortcut).mockResolvedValue({
      ...initial,
      globalShortcut: 'Control+Alt+Shift+Super+KeyA',
    });
    await button('Salvar atalho').trigger('click');
    await flushPromises();
    expect(api.setGlobalShortcut).toHaveBeenCalledExactlyOnceWith(
      'Control+Alt+Shift+Super+KeyA',
    );
    expect(wrapper!.get('strong').text()).toBe('⌃⌥⇧⌘A');
    expect(wrapper!.find('input[type=text]').exists()).toBe(false);
    expect(wrapper!.text()).toContain('Atalho salvo e ativado.');
  });

  it('ignora composição, repetição e modificadores isolados', async () => {
    await open();
    const field = await beginCapture();
    for (const event of [
      { key: 'Control', code: 'ControlLeft', ctrlKey: true },
      { key: 'Alt', code: 'AltLeft', ctrlKey: true, altKey: true },
      { key: 'Shift', code: 'ShiftLeft', shiftKey: true },
      { key: 'Meta', code: 'MetaLeft', metaKey: true },
      { key: 'a', code: 'KeyA', ctrlKey: true, altKey: true, repeat: true },
      {
        key: 'a',
        code: 'KeyA',
        ctrlKey: true,
        altKey: true,
        isComposing: true,
      },
      { key: 'a', code: 'KeyA', ctrlKey: true, altKey: true, keyCode: 229 },
    ]) {
      await field.trigger('keydown', event);
    }
    expect((field.element as HTMLInputElement).value).toBe(
      'Pressione a combinação…',
    );
    expect(button('Salvar atalho').attributes('disabled')).toBeDefined();
    expect(api.setGlobalShortcut).not.toHaveBeenCalled();
  });

  it('recusa teclas e combinações fora do contrato antes de habilitar salvar', async () => {
    await open();
    const field = await beginCapture();
    for (const event of [
      { key: 'a', code: 'KeyA' },
      { key: 'a', code: 'KeyA', metaKey: true },
      { key: 'a', code: 'KeyA', altKey: true, shiftKey: true },
      { key: '1', code: 'Digit1', ctrlKey: true, altKey: true },
      { key: 'ArrowDown', code: 'ArrowDown', ctrlKey: true, metaKey: true },
    ]) {
      await field.trigger('keydown', event);
      expect(button('Salvar atalho').attributes('disabled')).toBeDefined();
      expect(wrapper!.text()).toContain(
        'Use uma letra com pelo menos dois modificadores',
      );
    }
    await field.trigger('keydown', {
      key: 'b',
      code: 'KeyB',
      metaKey: true,
      shiftKey: true,
    });
    expect(button('Salvar atalho').attributes('disabled')).toBeUndefined();
    expect((field.element as HTMLInputElement).value).toBe('⇧⌘B');
  });

  it('cancela a captura com Escape sem propagar, fechar ou alterar o atalho', async () => {
    await open();
    const field = await beginCapture();
    await field.trigger('keydown', {
      key: 'a',
      code: 'KeyA',
      ctrlKey: true,
      altKey: true,
    });
    const bubble = vi.fn();
    wrapper!.element.addEventListener('keydown', bubble);
    const escape = new KeyboardEvent('keydown', {
      key: 'Escape',
      bubbles: true,
      cancelable: true,
    });
    field.element.dispatchEvent(escape);
    await flushPromises();
    expect(escape.defaultPrevented).toBe(true);
    expect(bubble).not.toHaveBeenCalled();
    expect(wrapper!.find('input[type=text]').exists()).toBe(false);
    expect(document.activeElement).toBe(button('Alterar').element);
    expect(wrapper!.emitted('close')).toBeUndefined();
    expect(api.setGlobalShortcut).not.toHaveBeenCalled();
    expect(wrapper!.get('strong').text()).toBe('⌃⌥⌘T');
  });

  it('preserva Tab e permite cancelar a captura pelo botão ou pela integração', async () => {
    await open();
    const field = await beginCapture();
    const tab = new KeyboardEvent('keydown', {
      key: 'Tab',
      bubbles: true,
      cancelable: true,
    });
    field.element.dispatchEvent(tab);
    expect(tab.defaultPrevented).toBe(false);
    await button('Cancelar').trigger('click');
    expect(wrapper!.find('input[type=text]').exists()).toBe(false);
    await beginCapture();
    wrapper!.vm.cancelCapture();
    await flushPromises();
    expect(wrapper!.find('input[type=text]').exists()).toBe(false);
    expect(api.setGlobalShortcut).not.toHaveBeenCalled();
  });

  it('cancela com Escape também quando o foco saiu do campo de captura', async () => {
    await open();
    await beginCapture();
    const parent = wrapper!.element.parentElement!;
    const bubble = vi.fn();
    parent.addEventListener('keydown', bubble);
    (button('Cancelar').element as HTMLButtonElement).focus();
    const escape = new KeyboardEvent('keydown', {
      key: 'Escape',
      bubbles: true,
      cancelable: true,
    });
    button('Cancelar').element.dispatchEvent(escape);
    await flushPromises();
    expect(escape.defaultPrevented).toBe(true);
    expect(bubble).not.toHaveBeenCalled();
    expect(wrapper!.find('input[type=text]').exists()).toBe(false);
    expect(document.activeElement).toBe(button('Alterar').element);
    parent.removeEventListener('keydown', bubble);
  });

  it.each(['ShortcutUnavailable', 'InvalidShortcut', 'PreferencesUnavailable'])(
    'mantém o atalho aplicado e o rascunho após %s, permitindo nova tentativa',
    async (code) => {
      await open();
      const field = await beginCapture();
      await field.trigger('keydown', {
        key: 'a',
        code: 'KeyA',
        ctrlKey: true,
        altKey: true,
      });
      vi.mocked(api.setGlobalShortcut).mockRejectedValueOnce({ code });
      await button('Salvar atalho').trigger('click');
      await flushPromises();
      expect(wrapper!.find('[role=alert]').exists()).toBe(true);
      expect(wrapper!.get('strong').text()).toBe('⌃⌥⌘T');
      expect((input().element as HTMLInputElement).value).toBe('⌃⌥A');
      expect(button('Salvar atalho').attributes('disabled')).toBeUndefined();
      vi.mocked(api.setGlobalShortcut).mockResolvedValue({
        ...initial,
        globalShortcut: 'Control+Alt+KeyA',
      });
      await button('Salvar atalho').trigger('click');
      await flushPromises();
      expect(wrapper!.get('strong').text()).toBe('⌃⌥A');
    },
  );

  it('desativa o atalho e restaura a combinação padrão por ação explícita', async () => {
    await open();
    vi.mocked(api.setGlobalShortcut).mockResolvedValueOnce({
      ...initial,
      globalShortcut: null,
      shortcutActive: false,
    });
    await button('Desativar atalho').trigger('click');
    await flushPromises();
    expect(api.setGlobalShortcut).toHaveBeenLastCalledWith(null);
    expect(wrapper!.get('strong').text()).toBe('Nenhum');
    expect(button('Desativar atalho').attributes('disabled')).toBeDefined();
    await button('Restaurar padrão').trigger('click');
    await flushPromises();
    expect(api.setGlobalShortcut).toHaveBeenLastCalledWith(
      initial.globalShortcut,
    );
    expect(wrapper!.get('strong').text()).toBe('⌃⌥⌘T');
  });

  it.each([
    ['unavailable', 'Não foi possível ativar o atalho salvo'],
    ['invalid', 'O atalho salvo é inválido'],
    ['storage', 'Não foi possível ler ou salvar as preferências'],
  ] as const)(
    'mostra falha %s do atalho ao iniciar sem declará-lo ativo',
    async (issue, message) => {
      vi.mocked(api.launcherSettings).mockResolvedValue({
        ...initial,
        shortcutActive: false,
        shortcutIssue: issue,
      });
      await open();
      expect(wrapper!.get('[role=alert]').text()).toContain(message);
      expect(wrapper!.text()).not.toContain('Atalho ativo.');
      expect(button('Alterar').attributes('disabled')).toBeUndefined();
    },
  );

  it('usa o estado confirmado do início automático e mantém controles bloqueados enquanto salva', async () => {
    await open();
    const pending = deferred<LauncherSettings>();
    vi.mocked(api.setLaunchAtLogin).mockReturnValueOnce(pending.promise);
    await login().setValue(true);
    expect(api.setLaunchAtLogin).toHaveBeenCalledExactlyOnceWith(true);
    expect((login().element as HTMLInputElement).checked).toBe(false);
    expect(login().attributes('disabled')).toBeDefined();
    expect(button('Alterar').attributes('disabled')).toBeDefined();
    pending.resolve({ ...initial, launchAtLogin: 'enabled' });
    await flushPromises();
    expect((login().element as HTMLInputElement).checked).toBe(true);
    expect(login().attributes('disabled')).toBeUndefined();
    vi.mocked(api.launcherSettings).mockResolvedValueOnce({
      ...initial,
      launchAtLogin: 'enabled',
    });
    vi.mocked(api.setLaunchAtLogin).mockRejectedValueOnce({
      code: 'LoginStartupUnavailable',
    });
    await login().setValue(false);
    await flushPromises();
    expect((login().element as HTMLInputElement).checked).toBe(true);
    expect(wrapper!.find('[role=alert]').exists()).toBe(true);
  });

  it('relê o estado real depois de falha na alteração sem perder o erro ou o rascunho', async () => {
    await open();
    const field = await beginCapture();
    await field.trigger('keydown', {
      key: 'a',
      code: 'KeyA',
      ctrlKey: true,
      altKey: true,
    });
    vi.mocked(api.setGlobalShortcut).mockRejectedValueOnce({
      code: 'ShortcutUnavailable',
    });
    vi.mocked(api.launcherSettings).mockResolvedValueOnce({
      ...initial,
      shortcutActive: false,
      shortcutIssue: 'unavailable',
    });
    await button('Salvar atalho').trigger('click');
    await flushPromises();
    expect(api.launcherSettings).toHaveBeenCalledTimes(2);
    expect(wrapper!.get('strong').text()).toBe('⌃⌥⌘T');
    expect((input().element as HTMLInputElement).value).toBe('⌃⌥A');
    expect(wrapper!.findAll('[role=alert]')).toHaveLength(2);
    expect(wrapper!.text()).not.toContain('Atalho ativo.');
    expect(button('Salvar atalho').attributes('disabled')).toBeUndefined();
  });

  it('informa aprovação pendente sem marcar como ativo e permite desativar a solicitação', async () => {
    await open();
    vi.mocked(api.setLaunchAtLogin).mockResolvedValueOnce({
      ...initial,
      launchAtLogin: 'requiresApproval',
    });
    await login().setValue(true);
    await flushPromises();
    expect((login().element as HTMLInputElement).checked).toBe(false);
    expect(wrapper!.text()).toContain('Aprovação pendente');
    expect(wrapper!.text()).toContain(
      'Ajustes do Sistema > Geral > Itens de Início de Sessão',
    );
    await button('Desativar início pendente').trigger('click');
    await flushPromises();
    expect(api.setLaunchAtLogin).toHaveBeenLastCalledWith(false);
    expect(button('Desativar início pendente')).toBeUndefined();
  });

  it.each(['unsupported', 'unavailable'] as const)(
    'desabilita alteração de login %s e permite reler o estado',
    async (launchAtLogin) => {
      vi.mocked(api.launcherSettings).mockResolvedValueOnce({
        ...initial,
        launchAtLogin,
      });
      await open();
      expect(login().attributes('disabled')).toBeDefined();
      expect(wrapper!.text()).toContain(
        launchAtLogin === 'unsupported'
          ? 'aplicativo TopOTP instalado'
          : 'Não foi possível consultar',
      );
      vi.mocked(api.launcherSettings).mockResolvedValueOnce({
        ...initial,
        launchAtLogin: 'enabled',
      });
      await button('Atualizar estado').trigger('click');
      await flushPromises();
      expect((login().element as HTMLInputElement).checked).toBe(true);
      expect(login().attributes('disabled')).toBeUndefined();
      expect(api.setLaunchAtLogin).not.toHaveBeenCalled();
    },
  );

  it('permite tentar novamente após falha na leitura inicial', async () => {
    vi.mocked(api.launcherSettings).mockRejectedValueOnce({
      code: 'PreferencesUnavailable',
    });
    await open();
    expect(wrapper!.find('[role=alert]').exists()).toBe(true);
    expect(wrapper!.find('input[type=checkbox]').exists()).toBe(false);
    await button('Atualizar estado').trigger('click');
    await flushPromises();
    expect(wrapper!.find('input[type=checkbox]').exists()).toBe(true);
    expect(wrapper!.find('[role=alert]').exists()).toBe(false);
  });

  it('descarta leitura antiga quando outra atualização termina primeiro', async () => {
    const old = deferred<LauncherSettings>();
    const current = deferred<LauncherSettings>();
    vi.mocked(api.launcherSettings)
      .mockReturnValueOnce(old.promise)
      .mockReturnValueOnce(current.promise);
    await open();
    const refresh = wrapper!.vm.refresh();
    current.resolve({ ...initial, launchAtLogin: 'enabled' });
    await refresh;
    old.resolve(initial);
    await flushPromises();
    expect((login().element as HTMLInputElement).checked).toBe(true);
  });

  it('relê alterações externas depois de uma gravação pendente', async () => {
    await open();
    const pending = deferred<LauncherSettings>();
    vi.mocked(api.setLaunchAtLogin).mockReturnValueOnce(pending.promise);
    await login().setValue(true);
    vi.mocked(api.launcherSettings).mockResolvedValueOnce({
      ...initial,
      launchAtLogin: 'requiresApproval',
    });
    const refresh = wrapper!.vm.refresh();
    expect(api.launcherSettings).toHaveBeenCalledOnce();
    pending.resolve({ ...initial, launchAtLogin: 'enabled' });
    await refresh;
    await flushPromises();
    expect(api.launcherSettings).toHaveBeenCalledTimes(2);
    expect((login().element as HTMLInputElement).checked).toBe(false);
    expect(wrapper!.text()).toContain('Aprovação pendente');
  });

  it('não inicia nova leitura após desmontar durante uma gravação', async () => {
    await open();
    const pending = deferred<LauncherSettings>();
    vi.mocked(api.setLaunchAtLogin).mockReturnValueOnce(pending.promise);
    await login().setValue(true);
    const refresh = wrapper!.vm.refresh();
    wrapper!.unmount();
    wrapper = undefined;
    pending.resolve({ ...initial, launchAtLogin: 'enabled' });
    await refresh;
    await flushPromises();
    expect(api.launcherSettings).toHaveBeenCalledOnce();
    expect(api.list).not.toHaveBeenCalled();
  });
});
