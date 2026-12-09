//! Android : propriétés système (`ro.*`) et nom du processus ; pas de JNI ici.
//!
//! Les demandes de permission ne sont pas encore branchées : `NativeActivity` ne reçoit pas
//! `onRequestPermissionsResult` (voir B-098 dans le backlog).

use android_system_properties::AndroidSystemProperties;

use crate::application::{build_info, AppInfo};
use crate::parse::{is_android_emulator, non_empty, package_from_cmdline};
use crate::{Backend, DeviceInfo, Platform};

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
}
