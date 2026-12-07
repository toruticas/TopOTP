import { mount, flushPromises } from '@vue/test-utils';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import App from './App.vue';
import { api } from '../lib/ipc';
import type { AccountSummary, Code, VaultStatus } from '../lib/ipc';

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

const alpha: AccountSummary = {
  id: 'synthetic-alpha',
  issuer: 'Alpha',
  account: 'alice',
  kind: 'totp',
  algorithm: 'SHA1',
  digits: 6,
  period: 45,
  nextCounter: null,
  pinned: false,
};
const beta: AccountSummary = {
  ...alpha,
  id: 'synthetic-beta',
  issuer: 'Beta',
  account: 'bob',
  kind: 'hotp',
  nextCounter: '7',
};
const gamma: AccountSummary = {
  ...alpha,
  id: 'synthetic-gamma',
  issuer: 'Gamma',
  account: 'carol',
  pinned: true,
};
const issuedCodes: Code[] = [alpha, beta, gamma].map((account) => ({
  id: account.id,
  code: '123456',
  validUntil: account.kind === 'totp' ? Date.now() / 1000 + 30 : null,
  serverTime: Date.now() / 1000,
}));
let wrapper: ReturnType<typeof mount> | undefined;

beforeEach(() => {
  vi.clearAllMocks();
  listeners.clear();
  vi.mocked(api.status).mockResolvedValue({ phase: 'unlocked', epoch: '2' });
  vi.mocked(api.list).mockResolvedValue([alpha, beta, gamma]);
  vi.mocked(api.codes).mockResolvedValue(issuedCodes);
});
afterEach(() => {
  wrapper?.unmount();
  wrapper = undefined;
  vi.useRealTimers();
});

async function open() {
  wrapper = mount(App, { attachTo: document.body });
  await flushPromises();
  return wrapper;
}
function selected() {
  return wrapper!.findAll('.account-card.selected');
}
function search() {
  return wrapper!.get('input[type=search]');
}
function card(account: AccountSummary) {
  return wrapper!
    .findAll('.account-card')
    .find((element) => element.text().includes(account.issuer))!;
}
function useClock() {
  vi.useFakeTimers({
    toFake: [
      'setTimeout',
      'clearTimeout',
      'setInterval',
      'clearInterval',
      'performance',
    ],
  });
}

describe('navegação por teclado nas contas', () => {
  it('destaca a primeira conta na ordem visível e descreve a seleção', async () => {
    await open();
    expect(
      wrapper!.findAll('.account-card').map((item) => item.text()),
    ).toEqual([
      expect.stringContaining('Gamma'),
      expect.stringContaining('Alpha'),
      expect.stringContaining('Beta'),
    ]);
    expect(selected()).toHaveLength(1);
    expect(selected()[0]!.text()).toContain('Gamma');
    expect(selected()[0]!.attributes('tabindex')).toBe('0');
    expect(card(alpha).attributes('tabindex')).toBe('-1');
    expect(card(beta).attributes('tabindex')).toBe('-1');
    expect(selected()[0]!.attributes('aria-label')).toContain('Gamma');
    const describedBy = search().attributes('aria-describedby')!.split(' ');
    const descriptions = describedBy.map((id) => document.getElementById(id));
    expect(descriptions.every(Boolean)).toBe(true);
    expect(
      descriptions.map((element) => element!.textContent).join(' '),
    ).toContain('Enter');
    expect(
      wrapper!
        .findAll('[role=status]')
        .some((status) => status.text().includes('Gamma')),
    ).toBe(true);
    expect(api.next).not.toHaveBeenCalled();
    expect(api.copy).not.toHaveBeenCalled();
  });

  it('navega na ordem visível, para nas extremidades e mantém foco na busca', async () => {
    await open();
    (search().element as HTMLInputElement).focus();
    await search().trigger('keydown', { key: 'ArrowUp' });
    expect(selected()[0]!.text()).toContain('Gamma');
    await search().trigger('keydown', { key: 'ArrowDown' });
    expect(selected()[0]!.text()).toContain('Alpha');
    await search().trigger('keydown', { key: 'ArrowDown' });
    expect(selected()[0]!.text()).toContain('Beta');
    await search().trigger('keydown', { key: 'ArrowDown' });
    expect(selected()[0]!.text()).toContain('Beta');
    await search().trigger('keydown', { key: 'ArrowUp' });
    expect(selected()[0]!.text()).toContain('Alpha');
    expect(document.activeElement).toBe(search().element);
    expect(api.next).not.toHaveBeenCalled();
    expect(api.copy).not.toHaveBeenCalled();
  });

  it('copia a conta destacada e reseta a seleção ao mudar o filtro', async () => {
    await open();
    await search().trigger('keydown', { key: 'ArrowDown' });
    await search().trigger('keydown', { key: 'Enter' });
    await flushPromises();
    expect(api.copy).toHaveBeenLastCalledWith('2', alpha.id, false);
    await search().setValue('bob');
    expect(selected()).toHaveLength(1);
    expect(selected()[0]!.text()).toContain('Beta');
    await search().trigger('keydown', { key: 'Enter' });
    await flushPromises();
    expect(api.copy).toHaveBeenLastCalledWith('2', beta.id, false);
    await search().setValue('');
    expect(selected()[0]!.text()).toContain('Gamma');
    expect(api.next).not.toHaveBeenCalled();
  });

  it('não seleciona nem copia quando o filtro não encontra contas', async () => {
    await open();
    await search().setValue('nenhuma-conta-sintetica');
    expect(selected()).toHaveLength(0);
    await search().trigger('keydown', { key: 'ArrowDown' });
    await search().trigger('keydown', { key: 'Enter' });
    await search().trigger('keydown', { key: 'Enter', shiftKey: true });
    await flushPromises();
    expect(api.copy).not.toHaveBeenCalled();
    expect(api.next).not.toHaveBeenCalled();
    await search().setValue('alice');
    expect(selected()[0]!.text()).toContain('Alpha');
  });

  it('atualiza a seleção ao focar um cartão e permite copiar nesse cartão', async () => {
    await open();
    (card(beta).element as HTMLElement).focus();
    await flushPromises();
    expect(selected()[0]!.text()).toContain('Beta');
    await card(beta).trigger('keydown', { key: 'Enter' });
    await flushPromises();
    expect(api.copy).toHaveBeenCalledExactlyOnceWith('2', beta.id, false);
  });

  it('move o foco entre cartões com as setas e acompanha a seleção inicial ao reabrir', async () => {
    await open();
    (card(gamma).element as HTMLElement).focus();
    await card(gamma).trigger('keydown', { key: 'ArrowDown' });
    expect(document.activeElement).toBe(card(alpha).element);
    expect(selected()[0]!.text()).toContain('Alpha');
    listeners.get('panel-hidden')?.();
    await flushPromises();
    listeners.get('panel-shown')?.();
    await flushPromises();
    expect(selected()[0]!.text()).toContain('Gamma');
    expect(document.activeElement).toBe(card(gamma).element);
    expect(api.copy).not.toHaveBeenCalled();
  });

  it('reseta ao retornar à lista sem apagar a busca', async () => {
    await open();
    await search().setValue('a');
    await search().trigger('keydown', { key: 'ArrowDown' });
    expect(selected()[0]!.text()).toContain('Alpha');
    await wrapper!.get('button[aria-label="Editar alice"]').trigger('click');
    await wrapper!
      .findAll('button')
      .find((button) => button.text() === 'Voltar')!
      .trigger('click');
    expect((search().element as HTMLInputElement).value).toBe('a');
    expect(selected()[0]!.text()).toContain('Gamma');
  });

  it('reseta ao reabrir preservando busca, rolagem e foco', async () => {
    await open();
    await search().setValue('a');
    (search().element as HTMLInputElement).focus();
    await search().trigger('keydown', { key: 'ArrowDown' });
    const scroll = document.scrollingElement ?? document.documentElement;
    scroll.scrollTop = 160;
    listeners.get('panel-hidden')?.();
    await flushPromises();
    scroll.scrollTop = 0;
    listeners.get('panel-shown')?.();
    await flushPromises();
    expect((search().element as HTMLInputElement).value).toBe('a');
    expect(selected()[0]!.text()).toContain('Gamma');
    expect(scroll.scrollTop).toBe(160);
    expect(document.activeElement).toBe(search().element);
  });

  it('preserva a seleção ao atualizar códigos e metadados, voltando ao primeiro se removida', async () => {
    useClock();
    await open();
    await search().trigger('keydown', { key: 'ArrowDown' });
    await search().trigger('keydown', { key: 'ArrowDown' });
    await vi.advanceTimersByTimeAsync(1000);
    expect(selected()[0]!.text()).toContain('Beta');
    vi.mocked(api.list).mockResolvedValue([
      { ...alpha, issuer: 'Alpha atualizada' },
      beta,
      gamma,
    ]);
    await wrapper!.get('button[aria-label="Fixar alice"]').trigger('click');
    await flushPromises();
    expect(selected()[0]!.text()).toContain('Beta');
    vi.mocked(api.list).mockResolvedValue([alpha, gamma]);
    await wrapper!.get('button[aria-label="Fixar alice"]').trigger('click');
    await flushPromises();
    expect(selected()).toHaveLength(1);
    expect(selected()[0]!.text()).toContain('Gamma');
    expect(api.next).not.toHaveBeenCalled();
  });

  it('envia a intenção de próximo código para a mesma conta por teclado e Shift+clique', async () => {
    await open();
    await search().setValue('alice');
    await search().trigger('keydown', { key: 'Enter', shiftKey: true });
    await flushPromises();
    expect(api.copy).toHaveBeenLastCalledWith('2', alpha.id, true);
    const copyButton = card(alpha)
      .findAll('button')
      .find((button) => button.text() === 'Copiar')!;
    await copyButton.trigger('click', { shiftKey: true });
    await flushPromises();
    expect(api.copy).toHaveBeenLastCalledWith('2', alpha.id, true);
    await copyButton.trigger('click');
    await flushPromises();
    expect(api.copy).toHaveBeenLastCalledWith('2', alpha.id, false);
    expect(api.copy).toHaveBeenCalledTimes(3);
    expect(api.next).not.toHaveBeenCalled();
  });

  it('exige código HOTP emitido para Enter, permitindo próximo com Shift+Enter', async () => {
    vi.mocked(api.codes).mockResolvedValue(
      issuedCodes.filter((code) => code.id !== beta.id),
    );
    await open();
    await search().setValue('bob');
    await search().trigger('keydown', { key: 'Enter' });
    await flushPromises();
    expect(api.copy).not.toHaveBeenCalled();
    expect(api.next).not.toHaveBeenCalled();
    await search().trigger('keydown', { key: 'Enter', shiftKey: true });
    await flushPromises();
    expect(api.copy).toHaveBeenCalledExactlyOnceWith('2', beta.id, true);
    expect(api.next).not.toHaveBeenCalled();
  });

  it('ignora composição, modificadores e repetição de Enter', async () => {
    await open();
    for (const options of [
      { isComposing: true },
      { ctrlKey: true },
      { altKey: true },
      { metaKey: true },
      { repeat: true },
    ]) {
      await search().trigger('keydown', {
        key: 'Enter',
        shiftKey: true,
        ...options,
      });
    }
    for (const options of [
      { isComposing: true },
      { ctrlKey: true },
      { altKey: true },
      { metaKey: true },
    ]) {
      await search().trigger('keydown', { key: 'ArrowDown', ...options });
    }
    const copyButton = card(gamma)
      .findAll('button')
      .find((button) => button.text() === 'Copiar')!;
    const repeatedEnter = new KeyboardEvent('keydown', {
      key: 'Enter',
      shiftKey: true,
      repeat: true,
      bubbles: true,
      cancelable: true,
    });
    copyButton.element.dispatchEvent(repeatedEnter);
    expect(repeatedEnter.defaultPrevented).toBe(true);
    await flushPromises();
    expect(selected()[0]!.text()).toContain('Gamma');
    expect(api.copy).not.toHaveBeenCalled();
    expect(api.next).not.toHaveBeenCalled();
  });

  it('preserva Enter e setas nos botões e formulários', async () => {
    await open();
    const edit = wrapper!.get('button[aria-label="Editar alice"]');
    (edit.element as HTMLButtonElement).focus();
    const enter = new KeyboardEvent('keydown', {
      key: 'Enter',
      bubbles: true,
      cancelable: true,
    });
    edit.element.dispatchEvent(enter);
    expect(enter.defaultPrevented).toBe(false);
    await edit.trigger('keydown', { key: 'ArrowDown' });
    expect(selected()[0]!.text()).toContain('Gamma');
    expect(api.copy).not.toHaveBeenCalled();
    await edit.trigger('click');
    const input = wrapper!.get('input:not([type=search])');
    await input.trigger('keydown', { key: 'Enter' });
    await input.trigger('keydown', { key: 'Enter', shiftKey: true });
    await flushPromises();
    expect(api.copy).not.toHaveBeenCalled();
    expect(api.next).not.toHaveBeenCalled();
  });

  it('não inicia outra ação enquanto uma cópia está pendente', async () => {
    let finish!: () => void;
    vi.mocked(api.copy).mockReturnValue(
      new Promise((resolve) => {
        finish = resolve;
      }),
    );
    await open();
    await search().trigger('keydown', { key: 'Enter' });
    await search().trigger('keydown', { key: 'Enter', shiftKey: true });
    await search().trigger('keydown', { key: 'ArrowDown' });
    expect(selected()[0]!.text()).toContain('Gamma');
    expect(api.copy).toHaveBeenCalledOnce();
    finish();
    await flushPromises();
    expect(api.next).not.toHaveBeenCalled();
  });

  it('bloqueia atalhos durante ocultação e restauração e limpa a lista ao bloquear', async () => {
    await open();
    listeners.get('panel-hidden')?.();
    await flushPromises();
    await search().trigger('keydown', { key: 'Enter', shiftKey: true });
    let finish!: (status: VaultStatus) => void;
    vi.mocked(api.status).mockReturnValue(
      new Promise((resolve) => {
        finish = resolve;
      }),
    );
    listeners.get('panel-shown')?.();
    await flushPromises();
    expect(wrapper!.get('main').isVisible()).toBe(false);
    await search().trigger('keydown', { key: 'Enter', shiftKey: true });
    expect(api.copy).not.toHaveBeenCalled();
    finish({ phase: 'locked', epoch: '3' });
    await flushPromises();
    expect(wrapper!.find('input[type=search]').exists()).toBe(false);
    expect(wrapper!.findAll('.account-card')).toHaveLength(0);
    await wrapper!
      .get('main')
      .trigger('keydown', { key: 'Enter', shiftKey: true });
    expect(api.copy).not.toHaveBeenCalled();
    expect(api.next).not.toHaveBeenCalled();
  });
});
