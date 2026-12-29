# TopOTP

**English** · [Português (Brasil)](README.pt-BR.md)

TopOTP is an offline TOTP and HOTP authenticator for the macOS menu bar. Unlock it with Touch ID or your Mac password, search for an account, and press Return to copy its code. No Apple account is required.

[Download v0.0.2 for Apple silicon](https://github.com/toruticas/TopOTP/releases/tag/v0.0.2) · [Release notes and checksum](docs/releases/v0.0.2.md) · [Usage and recovery](docs/usage.md)

<img src="docs/recovery/native-probe-one-expanded.png" width="380" alt="TopOTP menu bar panel showing a demo account, its current and upcoming codes, and the expanded account actions">

## First use

1. Open TopOTP, click its menu bar icon, and approve the macOS authentication prompt.
2. Expand **Mais** (More). Choose **Nova entrada** to add an account manually, **Escanear QR da tela** to select a QR code on screen, or **Importar** to review a backup.
3. Confirm the account. Click a row to copy the current code, or search with ⌘F and use the arrow keys and Return. For HOTP, choose **Gerar próximo** to advance the counter.
4. Select **Bloquear** to lock the vault. TopOTP clears a copied code after 30 seconds or when locked, provided nothing else has replaced it on the clipboard.

When moving an HOTP account, export it immediately before switching and stop generating codes in the old app. The two counters do not sync.

## How it works

- **[AppKit](src-tauri/src/platform/macos/quick_access/)** renders the native panel, filters accounts, and previews the next TOTP. The screen scanner uses ScreenCaptureKit and Vision locally. Captured images and decoded URIs stay out of the webview.
- **[Rust](src-tauri/src/domain/otp.rs)** generates codes and the application layer saves the next HOTP counter before displaying a code. The core authorizes each session. A [native helper](src-tauri/src/platform/macos/vault_helper.rs) stores account data in macOS Keychain. Touch ID protects the session. Keychain items have no separate biometric requirement.
- **[Vue 3 and TypeScript](src/app/App.vue)** power the separate management window in WebKit. Only this local window can use the [typed Tauri 2 commands](src/lib/ipc/) for account management, settings, and transfers.

TopOTP supports SHA-1, SHA-256, and SHA-512, 6–8 digits, and custom TOTP periods. You can preview and select accounts from plain JSON or encrypted Authenticator v3 backups. Export defaults to encrypted v3.

[Compatibility tests](docs/upstream-compatibility.md) exercise the original [Authenticator](https://github.com/Authenticator-Extension/Authenticator) functions. End-to-end tests use simulated native adapters. Full browser-extension testing and some [hardware checks](docs/native-verification.md) remain open.

## Build from source

Use macOS with Xcode Command Line Tools, Node.js 24.21.0, npm 11.19.0, and Rust 1.99.0. Run these commands from the repository root.

```sh
npm ci
npm run tauri:dev
```

Run `npm run tauri:build` to produce a locally signed `.app` and `.dmg`. The build is not notarized. Preserve the signing certificate, bundle identifier, and existing signed helper across upgrades to retain vault access. Ad hoc CI builds cannot access the vault.

The native v0.0.2 release replaces an earlier package with the same version. If you downloaded the earlier build, check the [replacement notes](docs/recovery/2026-12-08-native-baseline.md) and verify the current checksum. The package targets macOS 13 or later on Apple silicon. Testing on macOS 13 remains pending. There is no Intel package for this release.

More details in Portuguese are available in the [development guide](docs/development.md), [native panel and scanner checklist](openspec/changes/native-macos-quick-access/tasks.md), and [authenticator checklist](openspec/changes/create-macos-menu-bar-authenticator/tasks.md).

## License

[MIT](LICENSE). See [third-party notices](THIRD_PARTY_NOTICES.md) and [test fixture provenance](tests/fixtures/README.md) for upstream test code and data.
