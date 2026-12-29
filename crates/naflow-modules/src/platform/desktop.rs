//! Bureau (Linux, macOS, Windows) : sert au développement et aux tests sans téléphone.
//!
//! Un programme de bureau n'a pas de permissions à demander à l'exécution : elles sont
//! considérées comme accordées (sauf sur macOS, où le système en demande certaines ; à
//! brancher avec les modules concernés).
//!
//! Le presse-papiers est propre au programme (pas celui du système) : assez pour développer
//! et tester une app sans dépendance de plus ; il sera relié au système si le besoin s'en fait
//! sentir.

use std::sync::{Mutex, PoisonError};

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

    fn fetch(&self, policy: &crate::fetch::Policy, request: crate::fetch::Request, done: crate::fetch::Callback) {
        crate::fetch::client::spawn(policy, request, done);
    }

    fn clipboard_get(&self) -> crate::Result<Option<String>> {
        Ok(CLIPBOARD.lock().unwrap_or_else(PoisonError::into_inner).clone())
    }

    fn clipboard_set(&self, text: &str) -> crate::Result<()> {
        *CLIPBOARD.lock().unwrap_or_else(PoisonError::into_inner) = Some(text.to_string());
        Ok(())
    }

    /// Le programme du système qui ouvre les liens ; le lien a été vérifié par `check_url`
    /// (pas d'espace ni de caractère de contrôle) et passe en un seul argument, sans shell.
    fn open_url(&self, url: &str) -> crate::Result<()> {
        #[cfg(target_os = "macos")]
        let mut command = std::process::Command::new("open");
        #[cfg(target_os = "windows")]
        let mut command = {
            let mut c = std::process::Command::new("rundll32");
            c.arg("url.dll,FileProtocolHandler");
            c
        };
        #[cfg(not(any(target_os = "macos", target_os = "windows")))]
        let mut command = std::process::Command::new("xdg-open");
        command
            .arg(url)
            .spawn()
            .map(|_| ())
            .map_err(|e| crate::Error::Platform(format!("ouverture de « {url} » : {e}")))
    }

    /// Un programme de bureau n'est pas lancé par un lien.
    fn initial_url(&self) -> crate::Result<Option<String>> {
        Ok(None)
    }

    /// Sans effet sur le bureau.
    fn keep_awake(&self, _on: bool) -> crate::Result<()> {
        Ok(())
    }

    /// Pas de vibreur : sans effet, comme un téléphone qui n'en a pas.
    fn haptic(&self, _feedback: crate::haptics::Feedback) -> crate::Result<()> {
        Ok(())
    }
}

/// Presse-papiers du programme, partagé par tous ses threads.
static CLIPBOARD: Mutex<Option<String>> = Mutex::new(None);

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
