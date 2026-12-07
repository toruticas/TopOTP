use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeSet,
    sync::{Arc, Mutex},
};

pub const DEFAULT_SHORTCUT: &str = "Control+Alt+Super+KeyT";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub enum ShortcutIssue {
    Unavailable,
    Invalid,
    Storage,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub enum LoginStatus {
    Enabled,
    Disabled,
    RequiresApproval,
    Unavailable,
    Unsupported,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub struct LauncherSettings {
    pub global_shortcut: Option<String>,
    pub shortcut_active: bool,
    pub shortcut_issue: Option<ShortcutIssue>,
    pub launch_at_login: LoginStatus,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error, Serialize, ts_rs::TS)]
#[serde(tag = "code")]
pub enum LauncherError {
    #[error("Combinação de teclas inválida ou reservada pelo macOS")]
    InvalidShortcut,
    #[error("Não foi possível registrar o atalho global")]
    ShortcutUnavailable,
    #[error("Preferências indisponíveis")]
    PreferencesUnavailable,
    #[error("Início de sessão indisponível")]
    LoginStartupUnavailable,
    #[error("Origem não autorizada")]
    NotAllowed,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LauncherPreferences {
    pub version: u8,
    pub global_shortcut: Option<String>,
}

pub trait ShortcutPort: Send + Sync {
    fn register(&self, shortcut: &str) -> Result<(), LauncherError>;
    fn unregister(&self, shortcut: &str) -> Result<(), LauncherError>;
}
pub trait LoginPort: Send + Sync {
    fn status(&self) -> LoginStatus;
    fn set_enabled(&self, enabled: bool) -> Result<(), LauncherError>;
}
pub trait SettingsStore: Send + Sync {
    fn load(&self) -> Result<Option<LauncherPreferences>, LauncherError>;
    fn save(&self, preferences: &LauncherPreferences) -> Result<(), LauncherError>;
}

/// Accept physical letter keys only. Aliases/layout-dependent characters never
/// reach the native shortcut parser, and modifier order has one representation.
pub fn canonical_shortcut(value: &str) -> Result<String, LauncherError> {
    if value.len() > 64 {
        return Err(LauncherError::InvalidShortcut);
    }
    let mut modifiers = BTreeSet::new();
    let mut key = None;
    for token in value.split('+').map(str::trim) {
        match token {
            "Control" | "Alt" | "Shift" | "Super" => {
                if !modifiers.insert(token) {
                    return Err(LauncherError::InvalidShortcut);
                }
            }
            _ if token.len() == 4
                && token.starts_with("Key")
                && token.as_bytes()[3].is_ascii_uppercase() =>
            {
                if key.replace(token).is_some() {
                    return Err(LauncherError::InvalidShortcut);
                }
            }
            _ => return Err(LauncherError::InvalidShortcut),
        }
    }
    let key = key.ok_or(LauncherError::InvalidShortcut)?;
    if modifiers.len() < 2 || !(modifiers.contains("Control") || modifiers.contains("Super")) {
        return Err(LauncherError::InvalidShortcut);
    }
    let reserved = match key {
        "KeyQ" => {
            modifiers == BTreeSet::from(["Control", "Super"])
                || modifiers == BTreeSet::from(["Shift", "Super"])
                || modifiers == BTreeSet::from(["Alt", "Shift", "Super"])
        }
        "KeyF" => modifiers == BTreeSet::from(["Control", "Super"]),
        "KeyD" | "KeyH" | "KeyM" | "KeyW" => modifiers == BTreeSet::from(["Alt", "Super"]),
        "KeyT" => {
            modifiers == BTreeSet::from(["Shift", "Super"])
                || modifiers == BTreeSet::from(["Control", "Super"])
                || modifiers == BTreeSet::from(["Alt", "Super"])
                || modifiers == BTreeSet::from(["Control", "Shift", "Super"])
        }
        _ => false,
    };
    if reserved {
        return Err(LauncherError::InvalidShortcut);
    }
    Ok(["Control", "Alt", "Shift", "Super"]
        .into_iter()
        .filter(|modifier| modifiers.contains(modifier))
        .chain(std::iter::once(key))
        .collect::<Vec<_>>()
        .join("+"))
}

struct Inner {
    shortcuts: Box<dyn ShortcutPort>,
    login: Box<dyn LoginPort>,
    store: Box<dyn SettingsStore>,
    preferences: LauncherPreferences,
    // Track successful native effects even if a later rollback fails. Removing
    // a shortcut can then clean up any registration left by that failure.
    registered: BTreeSet<String>,
    issue: Option<ShortcutIssue>,
}
impl Inner {
    fn snapshot(&self) -> LauncherSettings {
        LauncherSettings {
            global_shortcut: self.preferences.global_shortcut.clone(),
            shortcut_active: self
                .preferences
                .global_shortcut
                .as_ref()
                .is_some_and(|shortcut| self.registered.contains(shortcut)),
            shortcut_issue: self.issue,
            launch_at_login: self.login.status(),
        }
    }
    fn restore_registrations(&mut self, previous: &BTreeSet<String>) -> bool {
        // Restore the old invocation before attempting to remove the new one.
        for shortcut in previous
            .difference(&self.registered)
            .cloned()
            .collect::<Vec<_>>()
        {
            if self.shortcuts.register(&shortcut).is_ok() {
                self.registered.insert(shortcut);
            }
        }
        for shortcut in self
            .registered
            .difference(previous)
            .cloned()
            .collect::<Vec<_>>()
        {
            if self.shortcuts.unregister(&shortcut).is_ok() {
                self.registered.remove(&shortcut);
            }
        }
        self.registered == *previous
    }
}

#[derive(Clone)]
pub struct Launcher {
    inner: Arc<Mutex<Inner>>,
}
impl Launcher {
    pub fn new(
        shortcuts: Box<dyn ShortcutPort>,
        login: Box<dyn LoginPort>,
        store: Box<dyn SettingsStore>,
        default_shortcut: Option<String>,
    ) -> Self {
        let (mut preferences, mut issue) = match store.load() {
            Ok(Some(preferences)) if preferences.version == 1 => (preferences, None),
            Ok(None) => (
                LauncherPreferences {
                    version: 1,
                    global_shortcut: default_shortcut,
                },
                None,
            ),
            _ => (
                LauncherPreferences {
                    version: 1,
                    global_shortcut: None,
                },
                Some(ShortcutIssue::Storage),
            ),
        };
        let mut registered = BTreeSet::new();
        if let Some(shortcut) = preferences.global_shortcut.as_ref() {
            match canonical_shortcut(shortcut) {
                Ok(shortcut) => {
                    preferences.global_shortcut = Some(shortcut.clone());
                    if shortcuts.register(&shortcut).is_ok() {
                        registered.insert(shortcut);
                    } else {
                        issue = Some(ShortcutIssue::Unavailable);
                    }
                }
                Err(_) => issue = Some(ShortcutIssue::Invalid),
            }
        }
        Self {
            inner: Arc::new(Mutex::new(Inner {
                shortcuts,
                login,
                store,
                preferences,
                registered,
                issue,
            })),
        }
    }
    pub fn snapshot(&self) -> Result<LauncherSettings, LauncherError> {
        Ok(self
            .inner
            .lock()
            .map_err(|_| LauncherError::PreferencesUnavailable)?
            .snapshot())
    }
    pub fn set_shortcut(
        &self,
        shortcut: Option<String>,
    ) -> Result<LauncherSettings, LauncherError> {
        let shortcut = shortcut.as_deref().map(canonical_shortcut).transpose()?;
        let mut inner = self
            .inner
            .lock()
            .map_err(|_| LauncherError::PreferencesUnavailable)?;
        let previous = inner.preferences.clone();
        let previous_registered = inner.registered.clone();
        let previous_issue = inner.issue;
        if let Some(shortcut) = shortcut.as_ref()
            && !inner.registered.contains(shortcut)
        {
            inner
                .shortcuts
                .register(shortcut)
                .map_err(|_| LauncherError::ShortcutUnavailable)?;
            inner.registered.insert(shortcut.clone());
        }
        for old in inner
            .registered
            .iter()
            .filter(|old| Some(*old) != shortcut.as_ref())
            .cloned()
            .collect::<Vec<_>>()
        {
            if inner.shortcuts.unregister(&old).is_err() {
                inner.issue = if inner.restore_registrations(&previous_registered) {
                    previous_issue
                } else {
                    Some(ShortcutIssue::Unavailable)
                };
                return Err(LauncherError::ShortcutUnavailable);
            }
            inner.registered.remove(&old);
        }
        let next = LauncherPreferences {
            version: 1,
            global_shortcut: shortcut,
        };
        if inner.store.save(&next).is_err() {
            // A store may report an error after replacing its file. Explicitly
            // try to restore the previous document as well as native effects.
            let preferences_restored = inner.store.save(&previous).is_ok();
            let registrations_restored = inner.restore_registrations(&previous_registered);
            inner.issue = Some(if registrations_restored {
                ShortcutIssue::Storage
            } else {
                ShortcutIssue::Unavailable
            });
            if !preferences_restored {
                // The persisted value is uncertain; the returned error and
                // storage issue must never report the update as successful.
                inner.issue = Some(ShortcutIssue::Storage);
            }
            return Err(LauncherError::PreferencesUnavailable);
        }
        inner.preferences = next;
        inner.issue = None;
        Ok(inner.snapshot())
    }
    pub fn set_login(&self, enabled: bool) -> Result<LauncherSettings, LauncherError> {
        let inner = self
            .inner
            .lock()
            .map_err(|_| LauncherError::PreferencesUnavailable)?;
        inner.login.set_enabled(enabled)?;
        Ok(inner.snapshot())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;

    const OLD: &str = DEFAULT_SHORTCUT;
    const NEW: &str = "Control+Shift+KeyN";
    type Log = Arc<Mutex<Vec<String>>>;
    #[derive(Default)]
    struct ShortcutState {
        registered: BTreeSet<String>,
        fail_register: BTreeSet<String>,
        fail_unregister: BTreeSet<String>,
    }
    struct Shortcuts(Arc<Mutex<ShortcutState>>, Log);
    impl ShortcutPort for Shortcuts {
        fn register(&self, shortcut: &str) -> Result<(), LauncherError> {
            self.1.lock().unwrap().push(format!("register:{shortcut}"));
            let mut state = self.0.lock().unwrap();
            if state.fail_register.contains(shortcut) {
                return Err(LauncherError::ShortcutUnavailable);
            }
            state.registered.insert(shortcut.to_owned());
            Ok(())
        }
        fn unregister(&self, shortcut: &str) -> Result<(), LauncherError> {
            self.1
                .lock()
                .unwrap()
                .push(format!("unregister:{shortcut}"));
            let mut state = self.0.lock().unwrap();
            if state.fail_unregister.contains(shortcut) {
                return Err(LauncherError::ShortcutUnavailable);
            }
            state.registered.remove(shortcut);
            Ok(())
        }
    }
    #[derive(Clone, Copy)]
    enum Save {
        Success,
        FailBeforeWrite,
        FailAfterWrite,
    }
    #[derive(Default)]
    struct StoreState {
        preferences: Option<LauncherPreferences>,
        fail_load: bool,
        saves: VecDeque<Save>,
    }
    struct Store(Arc<Mutex<StoreState>>, Log);
    impl SettingsStore for Store {
        fn load(&self) -> Result<Option<LauncherPreferences>, LauncherError> {
            let state = self.0.lock().unwrap();
            if state.fail_load {
                return Err(LauncherError::PreferencesUnavailable);
            }
            Ok(state.preferences.clone())
        }
        fn save(&self, preferences: &LauncherPreferences) -> Result<(), LauncherError> {
            self.1
                .lock()
                .unwrap()
                .push(format!("save:{:?}", preferences.global_shortcut));
            let mut state = self.0.lock().unwrap();
            match state.saves.pop_front().unwrap_or(Save::Success) {
                Save::Success => {
                    state.preferences = Some(preferences.clone());
                    Ok(())
                }
                Save::FailBeforeWrite => Err(LauncherError::PreferencesUnavailable),
                Save::FailAfterWrite => {
                    state.preferences = Some(preferences.clone());
                    Err(LauncherError::PreferencesUnavailable)
                }
            }
        }
    }
    struct LoginState {
        status: LoginStatus,
        result: Result<(), LauncherError>,
        after_set: LoginStatus,
        calls: Vec<bool>,
    }
    impl Default for LoginState {
        fn default() -> Self {
            Self {
                status: LoginStatus::Disabled,
                result: Ok(()),
                after_set: LoginStatus::RequiresApproval,
                calls: vec![],
            }
        }
    }
    struct Login(Arc<Mutex<LoginState>>);
    impl LoginPort for Login {
        fn status(&self) -> LoginStatus {
            self.0.lock().unwrap().status
        }
        fn set_enabled(&self, enabled: bool) -> Result<(), LauncherError> {
            let mut state = self.0.lock().unwrap();
            state.calls.push(enabled);
            state.result?;
            state.status = state.after_set;
            Ok(())
        }
    }
    #[derive(Default)]
    struct Fixture {
        shortcuts: Arc<Mutex<ShortcutState>>,
        store: Arc<Mutex<StoreState>>,
        login: Arc<Mutex<LoginState>>,
        log: Log,
    }
    impl Fixture {
        fn launcher(&self, default: Option<&str>) -> Launcher {
            Launcher::new(
                Box::new(Shortcuts(self.shortcuts.clone(), self.log.clone())),
                Box::new(Login(self.login.clone())),
                Box::new(Store(self.store.clone(), self.log.clone())),
                default.map(str::to_owned),
            )
        }
        fn registered(&self) -> BTreeSet<String> {
            self.shortcuts.lock().unwrap().registered.clone()
        }
    }
    fn preferences(shortcut: Option<&str>) -> LauncherPreferences {
        LauncherPreferences {
            version: 1,
            global_shortcut: shortcut.map(str::to_owned),
        }
    }

    #[test]
    fn validates_physical_letters_modifiers_and_reserved_macos_shortcuts() {
        assert_eq!(canonical_shortcut("Super+KeyT+Alt+Control").unwrap(), OLD);
        assert_eq!(
            canonical_shortcut("Shift+Control+KeyZ").unwrap(),
            "Control+Shift+KeyZ"
        );
        for invalid in [
            "",
            "KeyA",
            "Alt+Shift+KeyA",
            "Control+KeyA",
            "Control+Alt+A",
            "Control+Alt+Key1",
            "Control+Alt+KeyÉ",
            "Control+Alt+KeyA+KeyB",
            "Control+Control+Alt+KeyA",
            "Command+Alt+KeyA",
            "Control+Alt+F1",
            "Control+Super+KeyQ",
            "Control+Super+KeyF",
            "Shift+Super+KeyQ",
            "Alt+Shift+Super+KeyQ",
            "Alt+Super+KeyD",
            "Shift+Super+KeyT",
            "Control+Super+KeyT",
            "Alt+Super+KeyT",
            "Control+Shift+Super+KeyT",
        ] {
            assert_eq!(
                canonical_shortcut(invalid),
                Err(LauncherError::InvalidShortcut),
                "{invalid}"
            );
        }
        for key in 'A'..='Z' {
            assert!(canonical_shortcut(&format!("Control+Alt+Key{key}")).is_ok());
        }
    }

    #[test]
    fn startup_uses_default_or_saved_disable_without_enabling_login() {
        let f = Fixture::default();
        let launcher = f.launcher(Some(OLD));
        let settings = launcher.snapshot().unwrap();
        assert_eq!(settings.global_shortcut.as_deref(), Some(OLD));
        assert!(settings.shortcut_active);
        assert_eq!(settings.shortcut_issue, None);
        assert_eq!(settings.launch_at_login, LoginStatus::Disabled);
        assert!(f.login.lock().unwrap().calls.is_empty());
        assert!(f.store.lock().unwrap().preferences.is_none());
        let f = Fixture::default();
        f.store.lock().unwrap().preferences = Some(preferences(None));
        assert_eq!(
            f.launcher(Some(OLD)).snapshot().unwrap().global_shortcut,
            None
        );
        assert!(f.registered().is_empty());
    }

    #[test]
    fn startup_failure_is_visible_and_never_stops_the_service() {
        let f = Fixture::default();
        f.store.lock().unwrap().fail_load = true;
        let settings = f.launcher(Some(OLD)).snapshot().unwrap();
        assert!(!settings.shortcut_active);
        assert_eq!(settings.shortcut_issue, Some(ShortcutIssue::Storage));
        assert!(f.registered().is_empty());

        let f = Fixture::default();
        f.store.lock().unwrap().preferences = Some(preferences(Some("Control+KeyA")));
        let launcher = f.launcher(Some(OLD));
        assert_eq!(
            launcher.snapshot().unwrap().shortcut_issue,
            Some(ShortcutIssue::Invalid)
        );
        assert!(f.registered().is_empty());
        assert!(
            launcher
                .set_shortcut(Some(NEW.to_owned()))
                .unwrap()
                .shortcut_active
        );

        let f = Fixture::default();
        f.shortcuts
            .lock()
            .unwrap()
            .fail_register
            .insert(OLD.to_owned());
        let settings = f.launcher(Some(OLD)).snapshot().unwrap();
        assert_eq!(settings.global_shortcut.as_deref(), Some(OLD));
        assert!(!settings.shortcut_active);
        assert_eq!(settings.shortcut_issue, Some(ShortcutIssue::Unavailable));
    }

    #[test]
    fn replaces_registration_before_removing_previous_and_saves_canonical_preference() {
        let f = Fixture::default();
        let launcher = f.launcher(Some(OLD));
        f.log.lock().unwrap().clear();
        let settings = launcher
            .set_shortcut(Some("KeyN+Shift+Control".to_owned()))
            .unwrap();
        assert_eq!(settings.global_shortcut.as_deref(), Some(NEW));
        assert!(settings.shortcut_active);
        assert_eq!(f.registered(), BTreeSet::from([NEW.to_owned()]));
        assert_eq!(
            &*f.log.lock().unwrap(),
            &[
                format!("register:{NEW}"),
                format!("unregister:{OLD}"),
                format!("save:{:?}", Some(NEW))
            ]
        );
        assert_eq!(
            f.store.lock().unwrap().preferences,
            Some(preferences(Some(NEW)))
        );
        let disabled = launcher.set_shortcut(None).unwrap();
        assert_eq!(disabled.global_shortcut, None);
        assert!(!disabled.shortcut_active);
        assert!(f.registered().is_empty());
        assert_eq!(f.store.lock().unwrap().preferences, Some(preferences(None)));
    }

    #[test]
    fn invalid_and_conflicting_replacement_leave_previous_effects_and_preferences() {
        let f = Fixture::default();
        let launcher = f.launcher(Some(OLD));
        f.log.lock().unwrap().clear();
        assert_eq!(
            launcher.set_shortcut(Some("Control+KeyA".to_owned())),
            Err(LauncherError::InvalidShortcut)
        );
        assert!(f.log.lock().unwrap().is_empty());
        f.shortcuts
            .lock()
            .unwrap()
            .fail_register
            .insert(NEW.to_owned());
        assert_eq!(
            launcher.set_shortcut(Some(NEW.to_owned())),
            Err(LauncherError::ShortcutUnavailable)
        );
        let settings = launcher.snapshot().unwrap();
        assert_eq!(settings.global_shortcut.as_deref(), Some(OLD));
        assert!(settings.shortcut_active);
        assert_eq!(settings.shortcut_issue, None);
        assert_eq!(f.registered(), BTreeSet::from([OLD.to_owned()]));
        assert!(f.store.lock().unwrap().preferences.is_none());
    }

    #[test]
    fn persistence_failure_rolls_back_registration_and_a_possibly_written_document() {
        for outcome in [Save::FailBeforeWrite, Save::FailAfterWrite] {
            let f = Fixture::default();
            let launcher = f.launcher(Some(OLD));
            f.store.lock().unwrap().saves.push_back(outcome);
            assert_eq!(
                launcher.set_shortcut(Some(NEW.to_owned())),
                Err(LauncherError::PreferencesUnavailable)
            );
            assert_eq!(f.registered(), BTreeSet::from([OLD.to_owned()]));
            assert_eq!(
                f.store.lock().unwrap().preferences,
                Some(preferences(Some(OLD)))
            );
            let settings = launcher.snapshot().unwrap();
            assert_eq!(settings.global_shortcut.as_deref(), Some(OLD));
            assert!(settings.shortcut_active);
            assert_eq!(settings.shortcut_issue, Some(ShortcutIssue::Storage));
        }
    }

    #[test]
    fn failed_rollback_reports_actual_inactive_shortcut_and_can_recover() {
        let f = Fixture::default();
        let launcher = f.launcher(Some(OLD));
        f.shortcuts
            .lock()
            .unwrap()
            .fail_register
            .insert(OLD.to_owned());
        f.store
            .lock()
            .unwrap()
            .saves
            .push_back(Save::FailBeforeWrite);
        assert_eq!(
            launcher.set_shortcut(None),
            Err(LauncherError::PreferencesUnavailable)
        );
        let settings = launcher.snapshot().unwrap();
        assert_eq!(settings.global_shortcut.as_deref(), Some(OLD));
        assert!(!settings.shortcut_active);
        assert_eq!(settings.shortcut_issue, Some(ShortcutIssue::Unavailable));
        f.shortcuts.lock().unwrap().fail_register.clear();
        assert!(
            launcher
                .set_shortcut(Some(OLD.to_owned()))
                .unwrap()
                .shortcut_active
        );
        assert_eq!(launcher.snapshot().unwrap().shortcut_issue, None);
    }

    #[test]
    fn unregister_failure_preserves_old_shortcut_and_tracks_failed_cleanup() {
        let f = Fixture::default();
        let launcher = f.launcher(Some(OLD));
        f.shortcuts
            .lock()
            .unwrap()
            .fail_unregister
            .insert(OLD.to_owned());
        assert_eq!(
            launcher.set_shortcut(Some(NEW.to_owned())),
            Err(LauncherError::ShortcutUnavailable)
        );
        assert_eq!(f.registered(), BTreeSet::from([OLD.to_owned()]));
        assert!(launcher.snapshot().unwrap().shortcut_active);
        f.shortcuts
            .lock()
            .unwrap()
            .fail_unregister
            .insert(NEW.to_owned());
        assert_eq!(
            launcher.set_shortcut(Some(NEW.to_owned())),
            Err(LauncherError::ShortcutUnavailable)
        );
        assert_eq!(
            f.registered(),
            BTreeSet::from([OLD.to_owned(), NEW.to_owned()])
        );
        assert_eq!(
            launcher.snapshot().unwrap().shortcut_issue,
            Some(ShortcutIssue::Unavailable)
        );
        f.shortcuts.lock().unwrap().fail_unregister.clear();
        assert_eq!(launcher.set_shortcut(None).unwrap().global_shortcut, None);
        assert!(f.registered().is_empty());
    }

    #[test]
    fn login_reports_live_system_state_and_does_not_persist_a_boolean() {
        let f = Fixture::default();
        let launcher = f.launcher(None);
        for status in [
            LoginStatus::Enabled,
            LoginStatus::Disabled,
            LoginStatus::RequiresApproval,
            LoginStatus::Unavailable,
            LoginStatus::Unsupported,
        ] {
            f.login.lock().unwrap().status = status;
            assert_eq!(launcher.snapshot().unwrap().launch_at_login, status);
        }
        assert_eq!(
            launcher.set_login(true).unwrap().launch_at_login,
            LoginStatus::RequiresApproval
        );
        {
            let mut login = f.login.lock().unwrap();
            login.after_set = LoginStatus::Disabled;
        }
        assert_eq!(
            launcher.set_login(false).unwrap().launch_at_login,
            LoginStatus::Disabled
        );
        f.login.lock().unwrap().result = Err(LauncherError::LoginStartupUnavailable);
        assert_eq!(
            launcher.set_login(true),
            Err(LauncherError::LoginStartupUnavailable)
        );
        assert_eq!(
            launcher.snapshot().unwrap().launch_at_login,
            LoginStatus::Disabled
        );
        assert_eq!(f.login.lock().unwrap().calls, [true, false, true]);
        assert!(f.log.lock().unwrap().is_empty());
    }

    #[test]
    fn renderer_has_only_specific_launcher_permissions() {
        let capability: serde_json::Value =
            serde_json::from_str(include_str!("../../capabilities/panel.json")).unwrap();
        let permissions = capability["permissions"].as_array().unwrap();
        for command in [
            "get-launcher-settings",
            "set-global-shortcut",
            "set-launch-at-login",
        ] {
            assert!(
                permissions
                    .iter()
                    .any(|permission| permission == &format!("allow-{command}"))
            );
        }
        assert!(
            !permissions
                .iter()
                .any(
                    |permission| permission.as_str().is_some_and(|permission| permission
                        .starts_with("global-shortcut:")
                        || permission.starts_with("autostart:")
                        || permission.starts_with("fs:")
                        || permission.starts_with("shell:"))
                )
        );
        let document = serde_json::to_value(preferences(Some(OLD))).unwrap();
        assert_eq!(document.as_object().unwrap().len(), 2);
        assert_eq!(document["version"], 1);
        assert_eq!(document["globalShortcut"], OLD);
    }
}
