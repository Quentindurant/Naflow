//! Android : propriétés système (`ro.*`) et nom du processus ; les API Java (presse-papiers)
//! passent par `naflow-android`, où le JNI est confiné.
//!
//! Permissions : l'état est lu (`checkSelfPermission`) ; la demande passe par
//! `Activity.requestPermissions`, et sa fin se voit au focus de la fenêtre (ADR 0015). La
//! réponse revient sur le thread de l'interface (ADR 0014).

use android_system_properties::AndroidSystemProperties;

use crate::application::{build_info, AppInfo};
use crate::parse::{is_android_emulator, non_empty, package_from_cmdline};
use crate::permissions::{android_request_outcome, android_status_known, refused_flag_after, AndroidState, Callback};
use crate::{Backend, DeviceInfo, Error, Permission, PermissionStatus, Platform, Result};

pub(crate) struct AndroidBackend;

impl Backend for AndroidBackend {
    fn name(&self) -> &str {
        "android"
    }

    fn device(&self) -> DeviceInfo {
        let props = AndroidSystemProperties::new();
        let get = |name: &str| props.get(name).and_then(non_empty);
        let model = get("ro.product.model");
        let mut info = DeviceInfo::new(Platform::Android);
        info.os_version = get("ro.build.version.release");
        info.android_api_level = get("ro.build.version.sdk").and_then(|v| v.parse().ok());
        info.manufacturer = get("ro.product.manufacturer");
        info.is_emulator = Some(is_android_emulator(
            get("ro.kernel.qemu").as_deref(),
            get("ro.hardware").as_deref(),
            model.as_deref(),
        ));
        info.model = model;
        info
    }

    fn application(&self) -> AppInfo {
        let id = std::fs::read("/proc/self/cmdline").ok().and_then(|cmdline| package_from_cmdline(&cmdline));
        let mut systeme = AppInfo::new();
        systeme.id = id;
        systeme.or(build_info())
    }

    fn permission_status(&self, permission: Permission) -> Result<PermissionStatus> {
        // Niveau d'API inconnu (propriété illisible) : celui de l'émulateur de la CI, prudent
        // pour les notifications (permission à demander).
        let api = self.device().android_api_level.unwrap_or(34);
        let names = permission.android_runtime_permissions(api);
        let states = naflow_android::permission_states(names).map_err(|e| Error::Platform(e.to_string()))?;
        let states: Vec<AndroidState> =
            states.into_iter().map(|(granted, rationale)| AndroidState { granted, rationale }).collect();
        let refused_before =
            naflow_android::permission_refused_before(names).map_err(|e| Error::Platform(e.to_string()))?;
        let status = android_status_known(permission, &states, refused_before);
        if refused_before && status == PermissionStatus::Granted {
            // Accordée depuis (réglages) : si elle est retirée plus tard, la fenêtre pourra
            // de nouveau s'afficher.
            remember(names, status);
        }
        Ok(status)
    }

    fn request_permission(&self, permission: Permission, done: Callback) {
        let api = self.device().android_api_level.unwrap_or(34);
        let names = permission.android_runtime_permissions(api);
        // Déjà accordée (ou rien à demander à cette version) : pas de fenêtre.
        match self.permission_status(permission) {
            Ok(PermissionStatus::Granted) => return done(Ok(PermissionStatus::Granted)),
            Err(e) => return done(Err(e)),
            Ok(_) => {}
        }
        let refused_before = naflow_android::permission_refused_before(names).unwrap_or(false);
        // Pris sur le thread de l'interface : la réponse y reviendra.
        let poster = crate::ui::poster();
        naflow_android::request_permissions(names, refused_before, move |result| {
            let status = result.map_err(|e| Error::Platform(e.to_string())).map(|(states, fin)| {
                let states: Vec<AndroidState> =
                    states.into_iter().map(|(granted, rationale)| AndroidState { granted, rationale }).collect();
                // Fenêtre vue : un refus sans explication attendue est définitif. Sans
                // fenêtre : refus définitif seulement s'il était déjà connu (B-098c, B-098d).
                let dialog_seen = fin == naflow_android::suivi::Fin::Repondu;
                android_request_outcome(permission, &states, dialog_seen, refused_before)
            });
            if let Ok(status) = &status {
                remember(permission.android_runtime_permissions(api), *status);
            }
            match poster {
                Some(post) => post(Box::new(move || done(status))),
                // Appelée hors d'une app Naflow : la réponse part du thread d'arrière-plan.
                None => done(status),
            }
        });
    }

    fn clipboard_get(&self) -> Result<Option<String>> {
        naflow_android::clipboard_get().map_err(|e| Error::Platform(e.to_string()))
    }

    fn clipboard_set(&self, text: &str) -> Result<()> {
        naflow_android::clipboard_set(text).map_err(|e| Error::Platform(e.to_string()))
    }

    fn open_url(&self, url: &str) -> Result<()> {
        naflow_android::open_url(url).map_err(|e| match e.java_exception() {
            Some("android.content.ActivityNotFoundException") => Error::NoHandler(url.to_string()),
            _ => Error::Platform(e.to_string()),
        })
    }

    fn initial_url(&self) -> Result<Option<String>> {
        naflow_android::launch_url().map_err(|e| Error::Platform(e.to_string()))
    }

    fn keep_awake(&self, on: bool) -> Result<()> {
        naflow_android::keep_screen_on(on).map_err(|e| Error::Platform(e.to_string()))
    }

    fn haptic(&self, feedback: crate::haptics::Feedback) -> Result<()> {
        let (timings, amplitudes) = feedback.android_waveform();
        naflow_android::vibrate(timings, amplitudes).map_err(|e| Error::Platform(e.to_string()))
    }
}

/// Met à jour le repère « déjà refusée » d'après l'état vu (B-098c). Un échec n'empêche pas
/// la réponse (`naflow-android` le journalise).
fn remember(names: &[&str], status: PermissionStatus) {
    if let Some(refused) = refused_flag_after(status) {
        let _ = naflow_android::set_permission_refused(names, refused);
    }
}
