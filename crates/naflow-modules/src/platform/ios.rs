//! iOS : Foundation (`NSBundle`, `NSProcessInfo`), via les bindings sûrs d'`objc2`.
//!
//! Les permissions sont demandées module par module (caméra, position…) : elles
//! arriveront avec ces modules.

use objc2_foundation::{NSBundle, NSProcessInfo, NSString};

use crate::application::{build_info, AppInfo};
use crate::{Backend, DeviceInfo, Platform};

pub(crate) struct IosBackend;

fn info_plist_string(bundle: &NSBundle, key: &str) -> Option<String> {
    let value = bundle.objectForInfoDictionaryKey(&NSString::from_str(key))?;
    let text = value.downcast::<NSString>().ok()?.to_string();
    let text = text.trim();
    (!text.is_empty()).then(|| text.to_string())
}

impl Backend for IosBackend {
    fn name(&self) -> &str {
        "ios"
    }

    fn device(&self) -> DeviceInfo {
        let version = NSProcessInfo::processInfo().operatingSystemVersion();
        let simulator = cfg!(target_abi = "sim") || std::env::var_os("SIMULATOR_UDID").is_some();
        let mut info = DeviceInfo::new(Platform::Ios);
        info.os_version = Some(if version.patchVersion > 0 {
            format!("{}.{}.{}", version.majorVersion, version.minorVersion, version.patchVersion)
        } else {
            format!("{}.{}", version.majorVersion, version.minorVersion)
        });
        info.manufacturer = Some("Apple".into());
        // Identifiant du modèle (« iPhone16,1 ») : fourni par le simulateur ; sur un vrai
        // appareil il faudra `sysctl hw.machine` (B-072, suite).
        info.model = std::env::var("SIMULATOR_MODEL_IDENTIFIER").ok();
        info.is_emulator = Some(simulator);
        info
    }

    fn application(&self) -> AppInfo {
        let bundle = NSBundle::mainBundle();
        let mut systeme = AppInfo::new();
        systeme.id = bundle.bundleIdentifier().map(|id| id.to_string());
        systeme.name =
            info_plist_string(&bundle, "CFBundleDisplayName").or_else(|| info_plist_string(&bundle, "CFBundleName"));
        systeme.version = info_plist_string(&bundle, "CFBundleShortVersionString");
        systeme.build = info_plist_string(&bundle, "CFBundleVersion");
        systeme.or(build_info())
    }
}
