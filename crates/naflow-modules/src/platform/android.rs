//! Android : propriétés système (`ro.*`) et nom du processus ; les API Java (presse-papiers)
//! passent par `naflow-android`, où le JNI est confiné.
//!
//! L'état des permissions est lu (`checkSelfPermission`) ; leur **demande** n'est pas encore
//! branchée : `NativeActivity` ne reçoit pas `onRequestPermissionsResult` (B-098b).

use android_system_properties::AndroidSystemProperties;

use crate::application::{build_info, AppInfo};
use crate::parse::{is_android_emulator, non_empty, package_from_cmdline};
use crate::permissions::{android_status, AndroidState};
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
        Ok(android_status(permission, &states))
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
