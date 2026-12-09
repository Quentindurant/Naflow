//! Bureau (Linux, macOS, Windows) : sert au développement et aux tests sans téléphone.
//!
//! Un programme de bureau n'a pas de permissions à demander à l'exécution : elles sont
//! considérées comme accordées (sauf sur macOS, où le système en demande certaines ; à
//! brancher avec les modules concernés).

use crate::application::{build_info, AppInfo};
#[cfg(not(target_os = "macos"))]
use crate::permissions::Callback;
use crate::{Backend, DeviceInfo, Platform};
#[cfg(not(target_os = "macos"))]
use crate::{Permission, PermissionStatus, Result};

pub(crate) struct DesktopBackend;

impl Backend for DesktopBackend {
    fn name(&self) -> &str {
        "bureau"
    }

    fn device(&self) -> DeviceInfo {
        let info = DeviceInfo::new(Platform::current());
        #[cfg(target_os = "linux")]
        let info = linux_details(info);
        info
    }

    fn application(&self) -> AppInfo {
        build_info()
    }

    #[cfg(not(target_os = "macos"))]
    fn permission_status(&self, _permission: Permission) -> Result<PermissionStatus> {
        Ok(PermissionStatus::Granted)
    }

    #[cfg(not(target_os = "macos"))]
    fn request_permission(&self, _permission: Permission, done: Callback) {
        done(Ok(PermissionStatus::Granted));
    }
}

/// Version de la distribution, fabricant et modèle de la machine.
#[cfg(target_os = "linux")]
fn linux_details(mut info: DeviceInfo) -> DeviceInfo {
    use crate::parse::{non_empty, os_release_value};
    let read = |path: &str| std::fs::read_to_string(path).ok();
    info.os_version = read("/etc/os-release").and_then(|text| os_release_value(&text, "VERSION_ID"));
    info.manufacturer = read("/sys/devices/virtual/dmi/id/sys_vendor").and_then(non_empty);
    info.model = read("/sys/devices/virtual/dmi/id/product_name").and_then(non_empty);
    info
}
