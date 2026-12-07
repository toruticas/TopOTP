use crate::application::launcher::{
    DEFAULT_SHORTCUT, Launcher, LauncherError, LauncherPreferences, LoginPort, LoginStatus,
    SettingsStore, ShortcutPort,
};
#[cfg(any(not(feature = "e2e"), test))]
use std::path::Path;
use std::{
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    os::unix::fs::{OpenOptionsExt, PermissionsExt},
    path::PathBuf,
};
#[cfg(not(feature = "e2e"))]
use tauri::Manager;
use uuid::Uuid;

const MAX_PREFERENCES_BYTES: u64 = 4096;

pub struct FileStore(PathBuf);
impl FileStore {
    pub fn new(root: PathBuf) -> Self {
        Self(root)
    }
}
impl SettingsStore for FileStore {
    fn load(&self) -> Result<Option<LauncherPreferences>, LauncherError> {
        let file = match File::open(self.0.join("launcher.json")) {
            Ok(file) => file,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(_) => return Err(LauncherError::PreferencesUnavailable),
        };
        let mut bytes = Vec::new();
        file.take(MAX_PREFERENCES_BYTES + 1)
            .read_to_end(&mut bytes)
            .map_err(|_| LauncherError::PreferencesUnavailable)?;
        if bytes.len() as u64 > MAX_PREFERENCES_BYTES {
            return Err(LauncherError::PreferencesUnavailable);
        }
        let preferences: LauncherPreferences =
            serde_json::from_slice(&bytes).map_err(|_| LauncherError::PreferencesUnavailable)?;
        if preferences.version != 1 {
            return Err(LauncherError::PreferencesUnavailable);
        }
        Ok(Some(preferences))
    }
    fn save(&self, preferences: &LauncherPreferences) -> Result<(), LauncherError> {
        let bytes =
            serde_json::to_vec(preferences).map_err(|_| LauncherError::PreferencesUnavailable)?;
        if preferences.version != 1 || bytes.len() as u64 > MAX_PREFERENCES_BYTES {
            return Err(LauncherError::PreferencesUnavailable);
        }
        fs::create_dir_all(&self.0).map_err(|_| LauncherError::PreferencesUnavailable)?;
        fs::set_permissions(&self.0, fs::Permissions::from_mode(0o700))
            .map_err(|_| LauncherError::PreferencesUnavailable)?;
        let temporary = self.0.join(format!(".launcher-{}.tmp", Uuid::new_v4()));
        let result = (|| {
            let mut file = OpenOptions::new()
                .write(true)
                .create_new(true)
                .mode(0o600)
                .open(&temporary)?;
            file.write_all(&bytes)?;
            file.sync_all()?;
            fs::rename(&temporary, self.0.join("launcher.json"))?;
            // Replacement is the commit point. A directory-sync failure must
            // not report a rollback after the new preferences are visible.
            let _ = File::open(&self.0).and_then(|directory| directory.sync_all());
            Ok::<_, std::io::Error>(())
        })();
        if result.is_err() {
            let _ = fs::remove_file(temporary);
        }
        result.map_err(|_| LauncherError::PreferencesUnavailable)
    }
}

#[cfg(not(feature = "e2e"))]
struct NativeShortcut(tauri::AppHandle);
#[cfg(not(feature = "e2e"))]
impl ShortcutPort for NativeShortcut {
    fn register(&self, shortcut: &str) -> Result<(), LauncherError> {
        self.0
            .try_state::<tauri_plugin_global_shortcut::GlobalShortcut<tauri::Wry>>()
            .ok_or(LauncherError::ShortcutUnavailable)?
            .register(shortcut)
            .map_err(|_| LauncherError::ShortcutUnavailable)
    }
    fn unregister(&self, shortcut: &str) -> Result<(), LauncherError> {
        self.0
            .try_state::<tauri_plugin_global_shortcut::GlobalShortcut<tauri::Wry>>()
            .ok_or(LauncherError::ShortcutUnavailable)?
            .unregister(shortcut)
            .map_err(|_| LauncherError::ShortcutUnavailable)
    }
}

#[cfg(any(not(feature = "e2e"), test))]
fn bundled_main_app(identifier: &str, executable: &Path) -> bool {
    if identifier != super::BUNDLE_IDENTIFIER {
        return false;
    }
    let Some(macos) = executable.parent() else {
        return false;
    };
    let Some(contents) = macos.parent() else {
        return false;
    };
    let Some(bundle) = contents.parent() else {
        return false;
    };
    macos.file_name().is_some_and(|name| name == "MacOS")
        && contents.file_name().is_some_and(|name| name == "Contents")
        && bundle
            .extension()
            .is_some_and(|extension| extension == "app")
        && contents.join("Info.plist").is_file()
}

#[cfg(any(not(feature = "e2e"), test))]
fn login_status(status: objc2_service_management::SMAppServiceStatus) -> LoginStatus {
    use objc2_service_management::SMAppServiceStatus;
    match status {
        SMAppServiceStatus::Enabled => LoginStatus::Enabled,
        SMAppServiceStatus::NotRegistered => LoginStatus::Disabled,
        SMAppServiceStatus::RequiresApproval => LoginStatus::RequiresApproval,
        _ => LoginStatus::Unavailable,
    }
}

#[cfg(not(feature = "e2e"))]
struct NativeLogin {
    supported: bool,
}
#[cfg(not(feature = "e2e"))]
impl LoginPort for NativeLogin {
    fn status(&self) -> LoginStatus {
        if !self.supported {
            return LoginStatus::Unsupported;
        }
        objc2::rc::autoreleasepool(|_| {
            // SAFETY: macOS 13 is the minimum OS. The retained service is local
            // to this call; no framework object crosses threads or enters IPC.
            unsafe {
                login_status(objc2_service_management::SMAppService::mainAppService().status())
            }
        })
    }
    fn set_enabled(&self, enabled: bool) -> Result<(), LauncherError> {
        if !self.supported {
            return Err(LauncherError::LoginStartupUnavailable);
        }
        objc2::rc::autoreleasepool(|_| {
            // SAFETY: only an explicit settings command reaches this method,
            // and the main-app service does not install helpers or a daemon.
            unsafe {
                let service = objc2_service_management::SMAppService::mainAppService();
                let current = login_status(service.status());
                if enabled && current == LoginStatus::Enabled
                    || !enabled && current == LoginStatus::Disabled
                {
                    return Ok(());
                }
                let result = if enabled {
                    service.registerAndReturnError()
                } else {
                    service.unregisterAndReturnError()
                };
                let confirmed = login_status(service.status());
                if enabled
                    && matches!(
                        confirmed,
                        LoginStatus::Enabled | LoginStatus::RequiresApproval
                    )
                    || !enabled && confirmed == LoginStatus::Disabled
                {
                    return Ok(());
                }
                // Do not convert an NSError (which can contain system paths)
                // into a renderer response or pretend registration succeeded.
                drop(result);
                Err(LauncherError::LoginStartupUnavailable)
            }
        })
    }
}

pub fn build(app: &tauri::AppHandle, root: PathBuf) -> Launcher {
    #[cfg(not(feature = "e2e"))]
    {
        let supported = !cfg!(debug_assertions)
            && std::env::current_exe()
                .is_ok_and(|executable| bundled_main_app(&app.config().identifier, &executable));
        Launcher::new(
            Box::new(NativeShortcut(app.clone())),
            Box::new(NativeLogin { supported }),
            Box::new(FileStore::new(root)),
            (!cfg!(debug_assertions)).then(|| DEFAULT_SHORTCUT.to_string()),
        )
    }
    #[cfg(feature = "e2e")]
    {
        let _ = (app, root);
        Launcher::new(
            Box::new(synthetic::Shortcut::default()),
            Box::new(synthetic::Login::default()),
            Box::new(synthetic::Store::default()),
            Some(DEFAULT_SHORTCUT.to_string()),
        )
    }
}

#[cfg(feature = "e2e")]
mod synthetic {
    use super::*;
    use std::{
        collections::BTreeSet,
        sync::{
            Mutex,
            atomic::{AtomicBool, Ordering},
        },
    };

    #[derive(Default)]
    pub struct Shortcut(Mutex<BTreeSet<String>>);
    impl ShortcutPort for Shortcut {
        fn register(&self, shortcut: &str) -> Result<(), LauncherError> {
            self.0.lock().unwrap().insert(shortcut.to_string());
            Ok(())
        }
        fn unregister(&self, shortcut: &str) -> Result<(), LauncherError> {
            self.0.lock().unwrap().remove(shortcut);
            Ok(())
        }
    }
    #[derive(Default)]
    pub struct Login(AtomicBool);
    impl LoginPort for Login {
        fn status(&self) -> LoginStatus {
            if self.0.load(Ordering::SeqCst) {
                LoginStatus::Enabled
            } else {
                LoginStatus::Disabled
            }
        }
        fn set_enabled(&self, enabled: bool) -> Result<(), LauncherError> {
            self.0.store(enabled, Ordering::SeqCst);
            Ok(())
        }
    }
    #[derive(Default)]
    pub struct Store(Mutex<Option<LauncherPreferences>>);
    impl SettingsStore for Store {
        fn load(&self) -> Result<Option<LauncherPreferences>, LauncherError> {
            Ok(self.0.lock().unwrap().clone())
        }
        fn save(&self, preferences: &LauncherPreferences) -> Result<(), LauncherError> {
            *self.0.lock().unwrap() = Some(preferences.clone());
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_shortcut_maps_to_the_native_physical_key_contract() {
        use tauri_plugin_global_shortcut::{Code, Modifiers, Shortcut};
        let shortcut: Shortcut = DEFAULT_SHORTCUT.parse().unwrap();
        assert!(shortcut.matches(
            Modifiers::CONTROL | Modifiers::ALT | Modifiers::SUPER,
            Code::KeyT
        ));
    }

    #[test]
    fn preferences_replace_atomically_and_only_store_non_secret_contract() {
        let root = std::env::temp_dir().join(format!("topotp-settings-{}", Uuid::new_v4()));
        let store = FileStore::new(root.clone());
        assert!(store.load().unwrap().is_none());
        let first = LauncherPreferences {
            version: 1,
            global_shortcut: Some(DEFAULT_SHORTCUT.to_string()),
        };
        store.save(&first).unwrap();
        assert_eq!(store.load().unwrap(), Some(first));
        let disabled = LauncherPreferences {
            version: 1,
            global_shortcut: None,
        };
        store.save(&disabled).unwrap();
        assert_eq!(store.load().unwrap(), Some(disabled));
        let bytes = fs::read(root.join("launcher.json")).unwrap();
        assert_eq!(bytes, br#"{"version":1,"globalShortcut":null}"#);
        assert_eq!(fs::read_dir(&root).unwrap().count(), 1);
        assert_eq!(
            fs::metadata(root.join("launcher.json"))
                .unwrap()
                .permissions()
                .mode()
                & 0o777,
            0o600
        );
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn malformed_unknown_and_oversized_preferences_are_not_replaced_by_defaults() {
        let root = std::env::temp_dir().join(format!("topotp-settings-{}", Uuid::new_v4()));
        fs::create_dir_all(&root).unwrap();
        let store = FileStore::new(root.clone());
        for bytes in [
            b"invalid".to_vec(),
            br#"{"version":2,"globalShortcut":null}"#.to_vec(),
            br#"{"version":1,"globalShortcut":null,"secret":"synthetic"}"#.to_vec(),
            vec![b' '; (MAX_PREFERENCES_BYTES + 1) as usize],
        ] {
            fs::write(root.join("launcher.json"), &bytes).unwrap();
            assert_eq!(store.load(), Err(LauncherError::PreferencesUnavailable));
            assert_eq!(fs::read(root.join("launcher.json")).unwrap(), bytes);
        }
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn failed_replacement_removes_temporary_file() {
        let root = std::env::temp_dir().join(format!("topotp-settings-{}", Uuid::new_v4()));
        fs::create_dir_all(root.join("launcher.json")).unwrap();
        let store = FileStore::new(root.clone());
        assert_eq!(
            store.save(&LauncherPreferences {
                version: 1,
                global_shortcut: None,
            }),
            Err(LauncherError::PreferencesUnavailable)
        );
        assert_eq!(fs::read_dir(&root).unwrap().count(), 1);
        assert!(root.join("launcher.json").is_dir());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn native_login_status_distinguishes_approval_from_enabled_and_unknown() {
        use objc2_service_management::SMAppServiceStatus;
        for (native, expected) in [
            (SMAppServiceStatus::Enabled, LoginStatus::Enabled),
            (SMAppServiceStatus::NotRegistered, LoginStatus::Disabled),
            (
                SMAppServiceStatus::RequiresApproval,
                LoginStatus::RequiresApproval,
            ),
            (SMAppServiceStatus::NotFound, LoginStatus::Unavailable),
            (SMAppServiceStatus(99), LoginStatus::Unavailable),
        ] {
            assert_eq!(login_status(native), expected);
        }
    }

    #[test]
    fn login_requires_production_bundle_and_dev_never_uses_service_management() {
        let root = std::env::temp_dir().join(format!("topotp-bundle-{}.app", Uuid::new_v4()));
        fs::create_dir_all(root.join("Contents/MacOS")).unwrap();
        fs::write(root.join("Contents/Info.plist"), b"synthetic").unwrap();
        let executable = root.join("Contents/MacOS/TopOTP");
        assert!(bundled_main_app(
            super::super::BUNDLE_IDENTIFIER,
            &executable
        ));
        assert!(!bundled_main_app(
            "com.rafaelmariano.topotp.dev",
            &executable
        ));
        assert!(!bundled_main_app(
            super::super::BUNDLE_IDENTIFIER,
            Path::new("/tmp/TopOTP")
        ));
        #[cfg(not(feature = "e2e"))]
        {
            let login = NativeLogin { supported: false };
            assert_eq!(login.status(), LoginStatus::Unsupported);
            assert_eq!(
                login.set_enabled(true),
                Err(LauncherError::LoginStartupUnavailable)
            );
            assert_eq!(
                login.set_enabled(false),
                Err(LauncherError::LoginStartupUnavailable)
            );
        }
        fs::remove_dir_all(root).unwrap();
    }
}
