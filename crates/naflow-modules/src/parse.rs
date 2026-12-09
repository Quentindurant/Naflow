//! Lecture des informations brutes du système (fonctions pures, testées sur toutes les
//! plateformes même si chacune ne sert que sur la sienne).

/// Texte nettoyé, `None` s'il est vide.
#[cfg(any(target_os = "android", target_os = "linux", test))]
pub(crate) fn non_empty(text: impl AsRef<str>) -> Option<String> {
    let text = text.as_ref().trim();
    (!text.is_empty()).then(|| text.to_string())
}

/// Nom du processus à partir de `/proc/self/cmdline`. Sur Android, c'est l'identifiant du
/// paquet, suivi de `:nom` pour un processus secondaire (`dev.naflow.demo:sync`).
#[cfg(any(target_os = "android", test))]
pub(crate) fn package_from_cmdline(cmdline: &[u8]) -> Option<String> {
    let first = cmdline.split(|&b| b == 0).next()?;
    let name = std::str::from_utf8(first).ok()?;
    let name = name.split(':').next()?.trim();
    let valid = name.contains('.')
        && name.split('.').all(|part| {
            part.chars().next().is_some_and(|c| c.is_ascii_alphabetic())
                && part.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
        });
    valid.then(|| name.to_string())
}

/// Vrai si les propriétés système décrivent un émulateur Android.
#[cfg(any(target_os = "android", test))]
pub(crate) fn is_android_emulator(qemu: Option<&str>, hardware: Option<&str>, model: Option<&str>) -> bool {
    qemu == Some("1")
        || hardware.is_some_and(|h| matches!(h, "goldfish" | "ranchu" | "vbox86"))
        || model.is_some_and(|m| {
            m.starts_with("sdk_gphone") || m.contains("Emulator") || m.contains("Android SDK built for")
        })
}

/// Valeur d'une clé de `/etc/os-release` (`VERSION_ID="24.04"` → `24.04`).
#[cfg(any(target_os = "linux", test))]
pub(crate) fn os_release_value(text: &str, key: &str) -> Option<String> {
    text.lines().find_map(|line| {
        let (k, v) = line.split_once('=')?;
        if k.trim() != key {
            return None;
        }
        let v = v.trim();
        let v = v.strip_prefix('"').and_then(|v| v.strip_suffix('"')).unwrap_or(v);
        non_empty(v)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identifiant_du_paquet_depuis_cmdline() {
        assert_eq!(package_from_cmdline(b"dev.naflow.demo\0\0\0").as_deref(), Some("dev.naflow.demo"));
        assert_eq!(package_from_cmdline(b"dev.naflow.demo:sync\0").as_deref(), Some("dev.naflow.demo"));
        assert_eq!(package_from_cmdline(b"com.exemple.app_2").as_deref(), Some("com.exemple.app_2"));
        // Pas un nom de paquet : un exécutable lancé à la main, ou des octets invalides.
        assert_eq!(package_from_cmdline(b"/system/bin/app_process\0-Xzygote"), None);
        assert_eq!(package_from_cmdline(b"demo\0"), None);
        assert_eq!(package_from_cmdline(b""), None);
        assert_eq!(package_from_cmdline(b"dev.1naflow.demo"), None);
        assert_eq!(package_from_cmdline(&[0xff, 0xfe, b'.', b'a']), None);
    }

    #[test]
    fn detection_des_emulateurs_android() {
        assert!(is_android_emulator(Some("1"), None, None));
        assert!(is_android_emulator(None, Some("ranchu"), None));
        assert!(is_android_emulator(None, None, Some("sdk_gphone64_arm64")));
        assert!(!is_android_emulator(Some("0"), Some("tensor"), Some("Pixel 8")));
        assert!(!is_android_emulator(None, None, None));
    }

    #[test]
    fn lecture_de_os_release() {
        let texte =
            "NAME=\"Ubuntu\"\nVERSION_ID=\"24.04\"\nPRETTY_NAME=\"Ubuntu 24.04.1 LTS\"\nID=ubuntu\nEMPTY=\"\"\n";
        assert_eq!(os_release_value(texte, "VERSION_ID").as_deref(), Some("24.04"));
        assert_eq!(os_release_value(texte, "ID").as_deref(), Some("ubuntu"));
        assert_eq!(os_release_value(texte, "EMPTY"), None);
        assert_eq!(os_release_value(texte, "ABSENT"), None);
    }

    #[test]
    fn textes_vides_ignores() {
        assert_eq!(non_empty("  Pixel 8 \n").as_deref(), Some("Pixel 8"));
        assert_eq!(non_empty("   "), None);
    }
}
