import { browser, $, $$, expect } from '@wdio/globals';
import { Key } from 'webdriverio';
import {
  readFile,
  writeFile,
  copyFile,
  mkdir,
  rm,
  stat,
} from 'node:fs/promises';
import { resolve } from 'node:path';
import { spawn } from 'node:child_process';
import assert from 'node:assert/strict';
import { loadReference } from '../compatibility/reference.mjs';
import { verifyInOriginal } from '../compatibility/roundtrip.mjs';

// Native authentication/dialogs/clipboard/storage are synthetic in this build.
// WKWebView, UI, IPC authorization, OTP, vault commits and codecs are real.
const artifacts = resolve('.artifacts/e2e');
const output = resolve(artifacts, 'topotp-backup.json');
const password = 'Senha sintética 🔐 com espaços';
const fixture = JSON.parse(
  await readFile(resolve('tests/fixtures/authenticator-plain.json'), 'utf8'),
);
const definitions = Object.values(fixture);
definitions.push({
  issuer: 'E2E Synthetic',
  account: 'e2e@example.test',
  secret: 'JBSWY3DPEHPK3PXQ',
  type: 'totp',
});
definitions.push({
  issuer: 'Synthetic',
  account: 'imported-numeric-kind',
  secret: 'MZXW6YTBOI',
  type: 'totp',
});

async function openPanel() {
  // The automation host can hide the startup panel by taking focus. Use the
  // real single-instance opening path rather than changing production focus.
  await new Promise((done, reject) => {
    const child = spawn(resolve('.artifacts/e2e-target/debug/topotp'), [], {
      stdio: 'ignore',
    });
    child.once('error', reject);
    child.once('exit', (code) =>
      code === 0 ? done() : reject(new Error(`Second launch: ${code}`)),
    );
  });
}

async function ensurePanelOpen() {
  await waitForPanel(async () => true, 'O painel deve estar visível.');
}

async function waitForPanel(condition, timeoutMsg) {
  await browser.waitUntil(
    async () => {
      if (!(await $('main').isDisplayed())) {
        console.log('Reabrindo o painel sintético após perda de foco.');
        await openPanel();
        return false;
      }
      return condition();
    },
    { timeoutMsg },
  );
}

async function waitForReady(selector) {
  await waitForPanel(
    async () =>
      (await $(selector).isDisplayed()) && (await $(selector).isEnabled()),
    `O controle ${selector} deve estar visível e habilitado.`,
  );
}

async function pressShiftEnter(expectedAccount) {
  // Embedded provider 1.5.0 omits modifier flags for special keys, including
  // Enter. Dispatch the complete DOM event, as the provider itself does.
  const dispatch = () =>
    browser.execute((account) => {
      if (account) {
        const main = document.querySelector('main');
        const search = document.querySelector('input[type=search]');
        const selected = document.querySelector('.account-card.selected');
        if (
          !main ||
          getComputedStyle(main).display === 'none' ||
          document.activeElement !== search ||
          !selected?.textContent.includes(account) ||
          selected.querySelector('.account-top button:disabled')
        )
          return false;
      }
      const event = new KeyboardEvent('keydown', {
        key: 'Enter',
        code: 'Enter',
        shiftKey: true,
        bubbles: true,
        cancelable: true,
      });
      document.activeElement.dispatchEvent(event);
      return event.defaultPrevented;
    }, expectedAccount);
  if (!expectedAccount) {
    await dispatch();
    return;
  }
  // A host focus change can hide the panel between automation commands.
  // Retry only preparation, never an accepted HOTP-consuming key press.
  await waitForPanel(async () => {
    const search = await $('input[type=search]');
    const selected = await browser.execute(
      () => document.querySelector('.account-card.selected')?.textContent ?? '',
    );
    if (!selected.includes(expectedAccount))
      await search.setValue(expectedAccount);
    await search.click();
    return dispatch();
  }, `Shift+Enter deve ser aceito para ${expectedAccount}.`);
}

async function presentation() {
  return browser.executeAsync((done) => {
    const invoke = globalThis.__TAURI_INTERNALS__.invoke;
    (async () => {
      const { epoch } = await invoke('vault_status');
      return {
        accounts: await invoke('list_accounts', { epoch }),
        codes: await invoke('get_totp_codes', { epoch }),
      };
    })().then(done, (error) => done({ error: error.code }));
  });
}

async function launcherSettings() {
  return browser.executeAsync((done) => {
    globalThis.__TAURI_INTERNALS__
      .invoke('get_launcher_settings')
      .then(done, (error) => done({ error: error.code }));
  });
}

async function clearSyntheticVault() {
  await ensurePanelOpen();
  const result = await browser.executeAsync((done) => {
    const invoke = globalThis.__TAURI_INTERNALS__.invoke;
    (async () => {
      const { epoch } = await invoke('vault_status');
      const accounts = await invoke('list_accounts', { epoch });
      for (const account of accounts)
        await invoke('delete_account', { epoch, accountId: account.id });
      return 'cleared';
    })().then(done, (error) => done(error.code));
  });
  assert.equal(result, 'cleared');
  await $('button=Bloquear').click();
  await $('button=Desbloquear').click();
  await ensurePanelOpen();
  await waitForReady('button=Adicionar conta');
  assert.equal((await $$('.account-card')).length, 0);
}

async function beginImport(source) {
  await copyFile(resolve(source), resolve(artifacts, 'import-source.json'));
  await ensurePanelOpen();
  await waitForReady('button=Importar');
  await $('button=Importar').click();
  await waitForReady('h2=Importar backup');
}

async function commit(count) {
  await $(`button=Importar ${count} conta(s)`).click();
  await waitForPanel(
    async () => (await $$('.account-card')).length === count,
    `A lista deve conter ${count} contas.`,
  );
  await ensurePanelOpen();
  await waitForReady('button=Importar');
}

async function fillPasswords(values) {
  const fields = await $$('input[type=password]');
  assert.equal(fields.length, values.length);
  for (const [index, value] of values.entries())
    await fields[index].setValue(value);
  await $('button=Abrir backup').click();
}

function expectedRecords(accounts) {
  const ref = loadReference();
  return accounts.map((account) => {
    const original = definitions.find(
      (item) => item.account === account.account,
    );
    assert(original);
    const expected = {
      ...account,
      kind: original.type,
      algorithm: original.algorithm ?? 'SHA1',
      digits: original.digits ?? 6,
      period: original.period ?? 30,
      pinned: original.pinned ?? false,
      secret: original.secret,
      counter: Number(account.nextCounter),
    };
    for (const field of ['kind', 'algorithm', 'digits', 'period', 'pinned'])
      assert.equal(
        account[field],
        expected[field],
        `${account.account}: ${field}`,
      );
    const generate = () =>
      ref.KeyUtilities.generate(
        ref.OTPType[expected.kind],
        expected.secret,
        expected.counter,
        expected.period,
        expected.digits,
        ref.OTPAlgorithm[expected.algorithm],
        0,
      );
    expected.code = generate();
    expected.codes = [59, 1234567890].map((time) => {
      ref.setTime(time);
      return { time, code: generate() };
    });
    return expected;
  });
}

async function checkNativeCodes() {
  await ensurePanelOpen();
  const data = await presentation();
  assert(!data.error);
  const records = expectedRecords(data.accounts);
  const ref = loadReference();
  for (const value of data.codes) {
    const record = records.find((item) => item.id === value.id);
    if (record.kind !== 'totp') continue;
    ref.setTime(value.validUntil - 1);
    assert.equal(
      value.code,
      ref.KeyUtilities.generate(
        ref.OTPType.totp,
        record.secret,
        0,
        record.period,
        record.digits,
        ref.OTPAlgorithm[record.algorithm],
        0,
      ),
    );
  }
  return records;
}

async function exportBackup(encrypted) {
  await rm(output, { force: true });
  const before = (await presentation()).accounts;
  await $('button=Exportar').click();
  if (encrypted) {
    const fields = await $$('input[type=password]');
    await fields[0].setValue(password);
    await fields[1].setValue('does-not-match');
    await expect($('button=Autorizar e salvar backup')).toBeDisabled();
    await fields[1].setValue(password);
  } else {
    // Embedded WKWebView's option-click does not dispatch change reliably.
    // Use the DOM change event that the real select sends to Vue.
    await browser.execute(
      (select) => {
        select.selectedIndex = 1;
        select.dispatchEvent(new Event('change', { bubbles: true }));
      },
      await $('select'),
    );
    await expect($('label.warning')).toBeDisplayed();
    await expect($('button=Autorizar e salvar backup')).toBeDisabled();
    await $('label.warning input').click();
  }
  await $('button=Autorizar e salvar backup').click();
  await expect($('[role=status]')).toHaveText('Backup salvo.');
  assert.equal((await stat(output)).mode & 0o777, 0o600);
  const after = (await presentation()).accounts;
  assert.deepEqual(after, before, 'Export must not consume HOTP counters');
  const backup = JSON.parse(await readFile(output, 'utf8'));
  await verifyInOriginal(
    backup,
    encrypted ? password : null,
    expectedRecords(after),
  );
  await copyFile(
    output,
    resolve(artifacts, `${encrypted ? 'encrypted' : 'plain'}-export.json`),
  );
}

describe('TopOTP transfer interoperability with synthetic native adapters', () => {
  before(async () => {
    await mkdir(artifacts, { recursive: true });
    await openPanel();
    await waitForReady('button=Desbloquear');
    await $('button=Desbloquear').click();
    await waitForReady('button=Adicionar conta');
  });

  it('configures invocation and login while locked without unlocking the vault', async () => {
    await $('button=Bloquear').click();
    await waitForReady('button=Desbloquear');
    await $('button=Configurações').click();
    await waitForReady('h2=Configurações');
    assert.equal((await $$('.account-card')).length, 0);
    const initial = await launcherSettings();
    assert.equal(initial.globalShortcut, 'Control+Alt+Super+KeyT');
    assert.equal(initial.shortcutActive, true);
    assert.equal(initial.launchAtLogin, 'disabled');

    await $('button=Alterar').click();
    await browser.execute(() => {
      document.activeElement.dispatchEvent(
        new KeyboardEvent('keydown', {
          key: 'y',
          code: 'KeyY',
          ctrlKey: true,
          altKey: true,
          metaKey: true,
          bubbles: true,
          cancelable: true,
        }),
      );
    });
    await $('button=Salvar atalho').click();
    await waitForPanel(
      async () =>
        (await launcherSettings()).globalShortcut === 'Control+Alt+Super+KeyY',
      'O atalho deve ser confirmado pelo backend.',
    );
    await waitForReady('button=Desativar atalho');
    await $('button=Desativar atalho').click();
    await waitForPanel(
      async () => (await launcherSettings()).globalShortcut === null,
      'O atalho deve ser removido.',
    );
    await waitForReady('button=Restaurar padrão');
    await $('button=Restaurar padrão').click();
    await waitForPanel(
      async () =>
        (await launcherSettings()).globalShortcut === initial.globalShortcut,
      'O padrão deve ser restaurado.',
    );

    await waitForReady('input[type=checkbox]');
    await $('input[type=checkbox]').click();
    await waitForPanel(
      async () => (await launcherSettings()).launchAtLogin === 'enabled',
      'O adaptador sintético deve habilitar o login sem alterar o sistema.',
    );
    await waitForReady('input[type=checkbox]');
    await $('input[type=checkbox]').click();
    await waitForPanel(
      async () => (await launcherSettings()).launchAtLogin === 'disabled',
      'O adaptador sintético deve desabilitar o login.',
    );
    const denied = await browser.executeAsync((done) => {
      globalThis.__TAURI_INTERNALS__
        .invoke('plugin:global-shortcut|register', {
          shortcuts: ['Control+Alt+Super+KeyY'],
          handler: 0,
        })
        .then(
          () => done('allowed'),
          (error) => done(String(error)),
        );
    });
    assert.match(denied, /not allowed|denied|not found/);
    await browser.saveScreenshot(resolve(artifacts, 'launcher-settings.png'));
    await $('button=Voltar').click();
    await waitForReady('button=Desbloquear');
    const locked = await browser.executeAsync((done) => {
      globalThis.__TAURI_INTERNALS__.invoke('vault_status').then(done);
    });
    assert.equal(locked.phase, 'locked');
    await $('button=Desbloquear').click();
    await waitForReady('button=Adicionar conta');
  });

  it('imports plain JSON and exports both formats accepted by original import', async () => {
    await $('button=Adicionar conta').click();
    await $('label*=Emissor').$('input').setValue('E2E Synthetic');
    await $('label*=Conta').$('input').setValue('e2e@example.test');
    await $('input[type=password]').setValue('JBSWY3DPEHPK3PXQ');
    await $('button=Salvar conta').click();
    await beginImport('tests/fixtures/authenticator-plain.json');
    assert.equal((await $$('input[type=password]')).length, 0);
    await $('button=Importar 3 conta(s)').click();
    await waitForPanel(
      async () => (await $$('.account-card')).length === 4,
      'A importação deve exibir quatro contas.',
    );
    await checkNativeCodes();
    const counter = await $('.account-card*=counter');
    await waitForReady('.account-card*=counter');
    await expect(counter.$('button=Gerar próximo')).toBeEnabled();
    await counter.$('button=Gerar próximo').click();
    await waitForPanel(
      async () => (await counter.$('.code').getText()) === '162 583',
      'O único clique deve emitir o HOTP 162 583.',
    );
    assert.equal(
      (await presentation()).accounts.find((a) => a.kind === 'hotp')
        .nextCounter,
      '8',
    );
    await exportBackup(true);
    await exportBackup(false);
  });

  it('imports original v3 with multiple keys, rejects wrong passwords and cancels', async () => {
    await clearSyntheticVault();
    await beginImport('tests/fixtures/authenticator-v3.json');
    await expect($('button=Importar 0 conta(s)')).toBeDisabled();
    await fillPasswords(['wrong-password', 'wrong-password']);
    await expect($('[role=alert]')).toHaveText('Senha do backup incorreta.');
    for (const field of await $$('input[type=password]'))
      assert.equal(await field.getValue(), '');
    await $('button=Cancelar').click();
    assert.equal((await presentation()).accounts.length, 0);
    await beginImport('tests/fixtures/authenticator-v3.json');
    await fillPasswords(['synthetic-password-a', 'synthetic-password-b']);
    await expect($('button=Importar 3 conta(s)')).toBeEnabled();
    await commit(3);
    await checkNativeCodes();
    assert.equal(
      (await presentation()).accounts.find((a) => a.kind === 'hotp')
        .nextCounter,
      '7',
    );
  });

  it('imports every entry in original v3 backups mixing numeric and text enums', async () => {
    await clearSyntheticVault();
    await beginImport('tests/fixtures/authenticator-v3-imported.json');
    await expect($('button=Importar 0 conta(s)')).toBeDisabled();
    await fillPasswords(['synthetic-import-password']);
    await expect($('button=Importar 4 conta(s)')).toBeEnabled();
    await commit(4);
    await checkNativeCodes();
    assert.equal(
      (await presentation()).accounts.filter(
        (account) => account.account === 'imported-numeric-kind',
      ).length,
      1,
    );
  });

  it('keeps the newer HOTP counter when a duplicate changes source ID and period', async () => {
    await clearSyntheticVault();
    const original = Object.entries(fixture).find(
      ([, account]) => account.type === 'hotp',
    );
    assert(original);
    const [sourceId, account] = original;
    const source = resolve(artifacts, 'hotp-period-original.json');
    await writeFile(
      source,
      JSON.stringify({ [sourceId]: { ...account, period: 30, counter: 7 } }),
    );
    await beginImport(source);
    await expect($('button=Importar 1 conta(s)')).toBeEnabled();
    await commit(1);
    const [imported] = (await presentation()).accounts;
    assert.equal(imported.period, 30);
    assert.equal(imported.nextCounter, '7');
    const counter = await $('.account-card*=counter');
    await waitForPanel(
      async () =>
        (await counter.$('button=Gerar próximo').isDisplayed()) &&
        (await counter.$('button=Gerar próximo').isEnabled()),
      'O controle Gerar próximo deve estar visível e habilitado.',
    );
    await counter.$('button=Gerar próximo').click();
    await waitForPanel(
      async () => (await counter.$('.code').getText()) === '162 583',
      'O único clique deve emitir o HOTP 162 583.',
    );
    const before = (await presentation()).accounts;
    assert.equal(before[0].nextCounter, '8');

    const changedId = '44444444-4444-4444-8444-444444444444';
    const duplicate = resolve(artifacts, 'hotp-period-duplicate.json');
    await writeFile(
      duplicate,
      JSON.stringify({
        [changedId]: { ...account, hash: changedId, period: 31, counter: 7 },
      }),
    );
    await beginImport(duplicate);
    await expect($('small=Duplicata: existente mantida')).toBeDisplayed();
    const selection = await $('label.selection*=counter').$('input');
    await expect(selection).toBeDisabled();
    await expect(selection).not.toBeSelected();
    await expect($('button=Importar 0 conta(s)')).toBeDisabled();
    assert.deepEqual((await presentation()).accounts, before);
    await $('button=Cancelar').click();
    await waitForReady('button=Importar');
    assert.equal((await $$('.account-card')).length, 1);
    assert.deepEqual((await presentation()).accounts, before);
  });

  it('navigates filtered accounts and copies current or next codes by keyboard', async () => {
    await clearSyntheticVault();
    await beginImport('tests/fixtures/authenticator-plain.json');
    await commit(3);
    const search = await $('input[type=search]');
    await search.click();
    await expect($('.account-card.selected')).toHaveText(
      expect.stringContaining('alice@example.test'),
    );
    await browser.keys(Key.ArrowDown);
    await expect($('.account-card.selected')).toHaveText(
      expect.stringContaining('counter'),
    );
    assert.equal(
      await browser.execute(() => document.activeElement?.type),
      'search',
    );
    await browser.keys(Key.Enter);
    assert.equal(
      (await presentation()).accounts.find((a) => a.kind === 'hotp')
        .nextCounter,
      '7',
    );
    await pressShiftEnter('counter');
    await expect($('p.message[role=status]')).toHaveText(
      'Próximo código HOTP gerado e copiado. Limpeza automática em 30 s.',
    );
    await expect($('.account-card.selected .code')).toHaveText('162 583');
    await browser.keys(Key.Enter);
    await expect($('p.message[role=status]')).toHaveText(
      'Código copiado. Limpeza automática em 30 s.',
    );
    assert.equal(
      (await presentation()).accounts.find((a) => a.kind === 'hotp')
        .nextCounter,
      '8',
    );

    await search.setValue('alice@');
    assert.equal((await $$('.account-card')).length, 1);
    await browser.keys(Key.Enter);
    await expect($('p.message[role=status]')).toHaveText(
      'Código copiado. Limpeza automática em 30 s.',
    );
    await pressShiftEnter('alice@example.test');
    await expect($('p.message[role=status]')).toHaveText(
      'Código do próximo período copiado. Limpeza automática em 30 s.',
    );
    await search.setValue('no-synthetic-match');
    await pressShiftEnter();
    assert.equal((await $$('.account-card.selected')).length, 0);

    await search.setValue('');
    await browser.keys(Key.ArrowDown);
    await expect($('.account-card.selected')).toHaveText(
      expect.stringContaining('counter'),
    );
    await browser.keys(Key.Escape);
    await expect($('main')).not.toBeDisplayed();
    await openPanel();
    await waitForReady('input[type=search]');
    await expect($('.account-card.selected')).toHaveText(
      expect.stringContaining('alice@example.test'),
    );
    await expect(search).toHaveValue('');
    await browser.saveScreenshot(resolve(artifacts, 'keyboard-navigation.png'));
  });

  it('reimports its plain/v3 exports and keeps a newer HOTP counter on duplicates', async () => {
    for (const encrypted of [false, true]) {
      await clearSyntheticVault();
      await beginImport(
        resolve(artifacts, `${encrypted ? 'encrypted' : 'plain'}-export.json`),
      );
      if (encrypted) await fillPasswords([password]);
      await expect($('button=Importar 4 conta(s)')).toBeEnabled();
      await commit(4);
      await checkNativeCodes();
      const counter = await $('.account-card*=counter');
      await expect(counter.$('button=Gerar próximo')).toBeEnabled();
      await counter.$('button=Gerar próximo').click();
      await waitForPanel(
        async () => (await counter.$('.code').getText()) === '399 871',
        'O único clique deve emitir o HOTP 399 871.',
      );
      await beginImport(
        resolve(artifacts, `${encrypted ? 'encrypted' : 'plain'}-export.json`),
      );
      if (encrypted) await fillPasswords([password]);
      await expect($('button=Importar 0 conta(s)')).toBeDisabled();
      assert.equal((await $$('small*=Duplicata: existente mantida')).length, 4);
      await $('button=Cancelar').click();
      assert.equal(
        (await presentation()).accounts.find((a) => a.kind === 'hotp')
          .nextCounter,
        '9',
      );
    }
    await $('button=Bloquear').click();
    await waitForReady('button=Desbloquear');
    assert.equal((await $$('.account-card')).length, 0);
    const rejected = await browser.executeAsync((done) => {
      globalThis.__TAURI_INTERNALS__
        .invoke('list_accounts', { epoch: '1', authenticated: true })
        .then(
          () => done({ accepted: true }),
          (error) => done({ code: error.code }),
        );
    });
    assert.equal(rejected.code, 'Locked');
    const denied = await browser.executeAsync((done) => {
      globalThis.__TAURI_INTERNALS__.invoke('plugin:dialog|open', {}).then(
        () => done('allowed'),
        (error) => done(String(error)),
      );
    });
    assert.match(denied, /not allowed|denied/);
    await browser.saveScreenshot(resolve(artifacts, 'locked.png'));
  });
});
