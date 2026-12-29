//! Backend simulé : des tests déterministes, sans téléphone.
//!
//! ```
//! use naflow_modules::{mock::MockBackend, permissions, Permission, PermissionStatus};
//!
//! let simule = MockBackend::new();
//! simule.answer_requests_with(Permission::Camera, PermissionStatus::Denied);
//! let _garde = simule.install();
//!
//! permissions::request(Permission::Camera, |r| assert_eq!(r, Ok(PermissionStatus::Denied)));
//! assert_eq!(simule.requests(), vec![Permission::Camera]); // la fenêtre a été « affichée »
//! ```

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use crate::haptics::Feedback;
use crate::permissions::Callback;
use crate::{AppInfo, Backend, BackendGuard, DeviceInfo, Error, Permission, PermissionStatus, Platform, Result};

/// Un téléphone simulé, entièrement réglable. Les clones partagent le même état : garde
/// un clone pour inspecter ce que le code testé a fait.
#[derive(Clone)]
pub struct MockBackend {
    state: Arc<Mutex<State>>,
}

struct State {
    device: DeviceInfo,
    app: AppInfo,
    permissions: HashMap<Permission, PermissionStatus>,
    answers: HashMap<Permission, PermissionStatus>,
    requests: Vec<Permission>,
    clipboard: Option<String>,
    haptics: Vec<Feedback>,
    opened_urls: Vec<String>,
    url_handlers: bool,
    keep_awake: bool,
    initial_url: Option<String>,
    fetch_answers: HashMap<String, crate::fetch::Response>,
    fetched: Vec<crate::fetch::Request>,
}

impl Default for MockBackend {
    fn default() -> Self {
        Self::new()
    }
}

impl MockBackend {
    /// Un émulateur Android 14 (API 34) avec une app `dev.naflow.test` 1.0.0 ; toutes les
    /// permissions sont « jamais demandées » et l'utilisateur simulé les accorde.
    pub fn new() -> Self {
        let mut device = DeviceInfo::new(Platform::Android);
        device.os_version = Some("14".into());
        device.android_api_level = Some(34);
        device.manufacturer = Some("Naflow".into());
        device.model = Some("Téléphone simulé".into());
        device.arch = "aarch64";
        device.is_emulator = Some(true);
        let app = AppInfo::new().with_id("dev.naflow.test").with_name("Test").with_version("1.0.0").with_build("1");
        MockBackend {
            state: Arc::new(Mutex::new(State {
                device,
                app,
                permissions: HashMap::new(),
                answers: HashMap::new(),
                requests: Vec::new(),
                clipboard: None,
                haptics: Vec::new(),
                opened_urls: Vec::new(),
                url_handlers: true,
                keep_awake: false,
                initial_url: None,
                fetch_answers: HashMap::new(),
                fetched: Vec::new(),
            })),
        }
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Remplace la fiche de l'appareil.
    pub fn with_device(self, device: DeviceInfo) -> Self {
        self.state().device = device;
        self
    }

    /// Remplace la fiche de l'application.
    pub fn with_app(self, app: AppInfo) -> Self {
        self.state().app = app;
        self
    }

    /// Fixe l'état actuel d'une permission.
    pub fn set_permission(&self, permission: Permission, status: PermissionStatus) {
        self.state().permissions.insert(permission, status);
    }

    /// Ce que l'utilisateur simulé répond quand la fenêtre de demande s'affiche
    /// (par défaut : [`PermissionStatus::Granted`]).
    pub fn answer_requests_with(&self, permission: Permission, answer: PermissionStatus) {
        self.state().answers.insert(permission, answer);
    }

    /// Les permissions pour lesquelles une fenêtre de demande s'est affichée, dans l'ordre.
    pub fn requests(&self) -> Vec<Permission> {
        self.state().requests.clone()
    }

    /// Met du texte dans le presse-papiers simulé (`None` : le vide), comme si
    /// l'utilisateur l'avait copié depuis une autre app.
    pub fn set_clipboard(&self, text: Option<&str>) {
        self.state().clipboard = text.map(str::to_string);
    }

    /// Le contenu actuel du presse-papiers simulé.
    pub fn clipboard(&self) -> Option<String> {
        self.state().clipboard.clone()
    }

    /// Les retours haptiques joués, dans l'ordre.
    pub fn haptics(&self) -> Vec<Feedback> {
        self.state().haptics.clone()
    }

    /// `fetch` vers `url` (exacte) reçoit `response`, sans réseau. Une adresse sans réponse
    /// simulée échoue (`FetchError::Network`).
    pub fn answer_fetch(&self, url: &str, response: crate::fetch::Response) {
        self.state().fetch_answers.insert(url.to_string(), response);
    }

    /// Les requêtes `fetch` reçues (déjà admises par la politique), dans l'ordre.
    pub fn fetched(&self) -> Vec<crate::fetch::Request> {
        self.state().fetched.clone()
    }

    /// Les liens ouverts, dans l'ordre.
    pub fn opened_urls(&self) -> Vec<String> {
        self.state().opened_urls.clone()
    }

    /// `false` : aucune app ne sait ouvrir les liens ([`Error::NoHandler`]). `true` par défaut.
    pub fn set_url_handlers(&self, present: bool) {
        self.state().url_handlers = present;
    }

    /// Simule une app lancée par un lien (`Some("monapp://commande/42")`) ou normalement.
    pub fn set_initial_url(&self, url: Option<&str>) {
        self.state().initial_url = url.map(str::to_string);
    }

    /// `true` si l'app a demandé de garder l'écran allumé.
    pub fn keep_awake(&self) -> bool {
        self.state().keep_awake
    }

    /// Installe ce téléphone simulé pour le thread courant, jusqu'à la destruction du garde.
    #[must_use = "le backend simulé est retiré dès que le garde est détruit"]
    pub fn install(&self) -> BackendGuard {
        crate::set_thread_backend(Arc::new(self.clone()))
    }
}

impl Backend for MockBackend {
    fn name(&self) -> &str {
        "simulé"
    }

    fn device(&self) -> DeviceInfo {
        self.state().device.clone()
    }

    fn application(&self) -> AppInfo {
        self.state().app.clone()
    }

    fn permission_status(&self, permission: Permission) -> Result<PermissionStatus> {
        Ok(self.state().permissions.get(&permission).copied().unwrap_or(PermissionStatus::Undetermined))
    }

    fn fetch(&self, _policy: &crate::fetch::Policy, request: crate::fetch::Request, done: crate::fetch::Callback) {
        let answer = {
            let mut state = self.state();
            let answer = state.fetch_answers.get(&request.url).cloned();
            state.fetched.push(request.clone());
            answer
        };
        // Verrou relâché : le rappel peut rappeler le backend.
        done(
            answer.ok_or_else(|| {
                crate::fetch::FetchError::Network(format!("pas de réponse simulée pour {}", request.url))
            }),
        );
    }

    fn request_permission(&self, permission: Permission, done: Callback) {
        let status = {
            let mut state = self.state();
            let current = state.permissions.get(&permission).copied().unwrap_or(PermissionStatus::Undetermined);
            if current.can_ask_again() {
                // Comme sur un vrai téléphone : la fenêtre s'affiche, l'utilisateur répond.
                state.requests.push(permission);
                let answer = state.answers.get(&permission).copied().unwrap_or(PermissionStatus::Granted);
                state.permissions.insert(permission, answer);
                answer
            } else {
                current
            }
        };
        // Verrou relâché : le rappel peut rappeler le backend sans interblocage.
        done(Ok(status));
    }

    fn clipboard_get(&self) -> Result<Option<String>> {
        Ok(self.state().clipboard.clone())
    }

    fn clipboard_set(&self, text: &str) -> Result<()> {
        self.state().clipboard = Some(text.to_string());
        Ok(())
    }

    fn open_url(&self, url: &str) -> Result<()> {
        let mut state = self.state();
        if !state.url_handlers {
            return Err(Error::NoHandler(url.to_string()));
        }
        state.opened_urls.push(url.to_string());
        Ok(())
    }

    fn initial_url(&self) -> Result<Option<String>> {
        Ok(self.state().initial_url.clone())
    }

    fn keep_awake(&self, on: bool) -> Result<()> {
        self.state().keep_awake = on;
        Ok(())
    }

    fn haptic(&self, feedback: Feedback) -> Result<()> {
        self.state().haptics.push(feedback);
        Ok(())
    }
}
