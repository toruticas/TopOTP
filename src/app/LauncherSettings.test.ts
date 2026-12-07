import { mount, flushPromises } from '@vue/test-utils';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import App from './App.vue';
import LauncherSettingsForm from '../features/settings/LauncherSettingsForm.vue';
import { api } from '../lib/ipc';
import type { LauncherSettings } from '../lib/ipc';

const listeners = vi.hoisted(() => new Map<string, () => void>());
vi.mock('@tauri-apps/api/event', () => ({
  listen: vi.fn(async (name: string, callback: () => void) => {
    listeners.set(name, callback);
    return () => listeners.delete(name);
  }),
}));
vi.mock('../lib/ipc', async (importOriginal) => {
  const original = await importOriginal<typeof import('../lib/ipc')>();
  return {
    ...original,
    api: Object.fromEntries(
      Object.keys(original.api).map((key) => [
        key,
        vi.fn(async () => undefined),
      ]),
    ),
  };
});

const settings: LauncherSettings = {
  globalShortcut: 'Control+Alt+Super+KeyT',
  shortcutActive: true,
  shortcutIssue: null,
  launchAtLogin: 'disabled',
};
let wrapper: ReturnType<typeof mount> | undefined;
beforeEach(() => {
  vi.clearAllMocks();
  listeners.clear();
  vi.mocked(api.status).mockResolvedValue({ phase: 'locked', epoch: '1' });
  vi.mocked(api.launcherSettings).mockResolvedValue(settings);
  vi.mocked(api.codes).mockResolvedValue([]);
  vi.mocked(api.list).mockResolvedValue([]);
});
afterEach(() => {
  wrapper?.unmount();
  wrapper = undefined;
});
async function openSettings() {
  wrapper = mount(App, { attachTo: document.body });
  await flushPromises();
  await wrapper
    .findAll('button')
    .find((button) => button.text() === 'Configurações')!
    .trigger('click');
  await flushPromises();
}

describe('configurações independentes do cofre', () => {
  it('permite configurar bloqueado sem autenticar ou ler contas', async () => {
    await openSettings();
    expect(wrapper!.getComponent(LauncherSettingsForm).isVisible()).toBe(true);
    expect(api.launcherSettings).toHaveBeenCalledOnce();
    expect(api.unlock).not.toHaveBeenCalled();
    expect(api.list).not.toHaveBeenCalled();
    expect(api.codes).not.toHaveBeenCalled();
  });

  it('mantém a tela não secreta e relê o estado nativo após reabrir bloqueado', async () => {
    await openSettings();
    listeners.get('panel-hidden')?.();
    await flushPromises();
    vi.mocked(api.launcherSettings).mockResolvedValue({
      ...settings,
      launchAtLogin: 'requiresApproval',
    });
    listeners.get('panel-shown')?.();
    await flushPromises();
    expect(wrapper!.getComponent(LauncherSettingsForm).isVisible()).toBe(true);
    expect(api.launcherSettings).toHaveBeenCalledTimes(2);
    expect(api.list).not.toHaveBeenCalled();
    expect(api.unlock).not.toHaveBeenCalled();
  });

  it('bloqueio durante configurações descarta as contas sem fechar os ajustes', async () => {
    vi.mocked(api.status).mockResolvedValue({ phase: 'unlocked', epoch: '2' });
    vi.mocked(api.list).mockResolvedValue([
      {
        id: 'synthetic-account',
        account: 'synthetic@example.test',
        issuer: 'Synthetic',
        kind: 'totp',
        algorithm: 'SHA1',
        digits: 6,
        period: 30,
        nextCounter: null,
        pinned: false,
      },
    ]);
    await openSettings();
    vi.mocked(api.status).mockResolvedValue({ phase: 'locked', epoch: '3' });
    listeners.get('vault-changed')?.();
    await flushPromises();
    expect(wrapper!.getComponent(LauncherSettingsForm).isVisible()).toBe(true);
    expect(wrapper!.text()).not.toContain('synthetic@example.test');
    expect(wrapper!.findAll('.account-card')).toHaveLength(0);
    expect(api.unlock).not.toHaveBeenCalled();
  });
});
