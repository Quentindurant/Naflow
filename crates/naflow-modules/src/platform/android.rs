//! Android : propriétés système (`ro.*`) et nom du processus ; les API Java (presse-papiers)
//! passent par `naflow-android`, où le JNI est confiné.
//!
//! Les demandes de permission ne sont pas encore branchées : `NativeActivity` ne reçoit pas
//! `onRequestPermissionsResult` (voir B-098 dans le backlog).

use android_system_properties::AndroidSystemProperties;

use crate::application::{build_info, AppInfo};
use crate::parse::{is_android_emulator, non_empty, package_from_cmdline};
use crate::{Backend, DeviceInfo, Error, Platform, Result};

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
