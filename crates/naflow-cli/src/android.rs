//! Android : trouver le SDK et le NDK, construire l'APK (`cargo apk`), l'installer et le
//! lancer (`adb`).

use std::path::{Path, PathBuf};

use naflow_config::AndroidAbi;

use crate::host::{CommandSpec, Host, Os};
use crate::CliError;

/// Le SDK Android trouvé sur la machine.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sdk {
    /// Dossier du SDK (`ANDROID_HOME`).
    pub home: PathBuf,
    /// Dossier du NDK, s'il est installé.
    pub ndk: Option<PathBuf>,
    /// Version la plus récente des build-tools installés.
    pub build_tools: Option<String>,
    /// Niveaux d'API des plateformes installées (`platforms/android-34` → 34).
    pub platforms: Vec<u32>,
    /// `adb`, s'il est installé (platform-tools).
    pub adb: Option<PathBuf>,
    /// En-têtes C du NDK (`toolchains/llvm/prebuilt/<hôte>/sysroot`) : nécessaires pour
    /// générer les liaisons du moteur JavaScript des apps TypeScript.
    pub ndk_sysroot: Option<PathBuf>,
}

/// Compare des versions `27.2.12479018` nombre par nombre.
fn version_key(name: &str) -> Vec<u64> {
    name.split(|c: char| !c.is_ascii_digit()).filter(|p| !p.is_empty()).map(|p| p.parse().unwrap_or(0)).collect()
}

fn latest(host: &dyn Host, dir: &Path) -> Option<String> {
    host.list_dir(dir)
        .into_iter()
        .filter(|name| name.chars().next().is_some_and(|c| c.is_ascii_digit()))
        .max_by_key(|name| version_key(name))
}

/// Dossiers où chercher le SDK, dans l'ordre.
fn sdk_candidates(host: &dyn Host) -> Vec<PathBuf> {
    let mut candidates: Vec<PathBuf> =
        ["ANDROID_HOME", "ANDROID_SDK_ROOT"].iter().filter_map(|k| host.env(k)).map(PathBuf::from).collect();
    if let Some(home) = host.home() {
        match host.os() {
            Os::Linux => candidates.push(home.join("Android/Sdk")),
            Os::Macos => candidates.push(home.join("Library/Android/sdk")),
            Os::Windows => {}
        }
    }
    if host.os() == Os::Windows {
        if let Some(local) = host.env("LOCALAPPDATA") {
            candidates.push(PathBuf::from(local).join("Android").join("Sdk"));
        }
    } else {
        candidates.push(PathBuf::from("/opt/android-sdk"));
        candidates.push(PathBuf::from("/usr/lib/android-sdk"));
    }
    candidates
}

/// Cherche le SDK Android (variables `ANDROID_HOME` / `ANDROID_SDK_ROOT`, puis les
/// emplacements habituels d'Android Studio).
pub fn find_sdk(host: &dyn Host) -> Option<Sdk> {
    let home = sdk_candidates(host).into_iter().find(|p| host.is_dir(p))?;
    let ndk = ["ANDROID_NDK_ROOT", "ANDROID_NDK_HOME"]
        .iter()
        .filter_map(|k| host.env(k))
        .map(PathBuf::from)
        .find(|p| host.is_dir(p))
        .or_else(|| latest(host, &home.join("ndk")).map(|v| home.join("ndk").join(v)))
        .or_else(|| Some(home.join("ndk-bundle")).filter(|p| host.is_dir(p)));
    let build_tools = latest(host, &home.join("build-tools"));
    let mut platforms: Vec<u32> = host
        .list_dir(&home.join("platforms"))
        .iter()
        .filter_map(|name| name.strip_prefix("android-")?.parse().ok())
        .collect();
    platforms.sort_unstable();
    let adb_name = if host.os() == Os::Windows { "adb.exe" } else { "adb" };
    let adb = Some(home.join("platform-tools").join(adb_name)).filter(|p| host.is_file(p));
    let ndk_sysroot = ndk.as_ref().and_then(|ndk| {
        let prebuilt = ndk.join("toolchains").join("llvm").join("prebuilt");
        let mut hosts = host.list_dir(&prebuilt);
        hosts.sort();
        hosts.into_iter().map(|h| prebuilt.join(h).join("sysroot")).find(|p| host.is_dir(p))
    });
    Some(Sdk { home, ndk, build_tools, platforms, adb, ndk_sysroot })
}

impl Sdk {
    /// Variables d'environnement attendues par `cargo-apk`.
    pub fn env(&self) -> Vec<(String, String)> {
        let home = self.home.to_string_lossy().into_owned();
        let mut env = vec![("ANDROID_HOME".to_string(), home.clone()), ("ANDROID_SDK_ROOT".to_string(), home)];
        if let Some(ndk) = &self.ndk {
            let ndk = ndk.to_string_lossy().into_owned();
            env.push(("ANDROID_NDK_ROOT".into(), ndk.clone()));
            env.push(("ANDROID_NDK_HOME".into(), ndk));
        }
        if let Some(sysroot) = &self.ndk_sysroot {
            // bindgen (liaisons C de QuickJS) doit lire les en-têtes d'Android, pas ceux de l'hôte.
            for abi in naflow_config::AndroidAbi::ALL {
                env.push((
                    format!("BINDGEN_EXTRA_CLANG_ARGS_{}", abi.rust_target().replace('-', "_")),
                    format!("--sysroot={}", sysroot.to_string_lossy()),
                ));
            }
        }
        env
    }

    /// `adb` du SDK, sinon celui du `PATH`.
    pub fn adb(&self) -> String {
        self.adb.as_ref().map(|p| p.to_string_lossy().into_owned()).unwrap_or_else(|| "adb".into())
    }
}

/// Clé de signature de développement, créée au premier build (ne jamais publier avec).
pub const DEV_KEYSTORE_PASSWORD: &str = "android";

/// Clé utilisée pour signer un APK en mode release.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Signing {
    /// Clé fournie par l'utilisateur (`CARGO_APK_RELEASE_KEYSTORE` et son mot de passe).
    User,
    /// Clé de développement (`~/.android/naflow-dev.keystore`) ; `create` si elle n'existe pas encore.
    Dev { path: PathBuf, create: Option<CommandSpec> },
}

/// Choisit la clé de signature d'un build release.
pub fn release_signing(host: &dyn Host) -> Result<Signing, CliError> {
    if host.env("CARGO_APK_RELEASE_KEYSTORE").is_some() {
        if host.env("CARGO_APK_RELEASE_KEYSTORE_PASSWORD").is_none() {
            return Err(CliError::new(
                "CARGO_APK_RELEASE_KEYSTORE est défini mais pas CARGO_APK_RELEASE_KEYSTORE_PASSWORD",
            ));
        }
        return Ok(Signing::User);
    }
    let home = host.home().ok_or_else(|| CliError::new("dossier personnel introuvable (HOME)"))?;
    let path = home.join(".android").join("naflow-dev.keystore");
    let create = (!host.is_file(&path)).then(|| {
        CommandSpec::new(
            "keytool",
            &[
                "-genkeypair",
                "-keystore",
                &path.to_string_lossy(),
                "-storepass",
                DEV_KEYSTORE_PASSWORD,
                "-keypass",
                DEV_KEYSTORE_PASSWORD,
                "-alias",
                "androiddebugkey",
                "-keyalg",
                "RSA",
                "-keysize",
                "2048",
                "-validity",
                "10000",
                "-dname",
                "CN=Naflow Dev,O=Naflow,C=FR",
            ],
        )
    });
    Ok(Signing::Dev { path, create })
}

/// `(année, mois, jour)` du calendrier civil pour un nombre de jours depuis le 1970-01-01
/// (algorithme de Howard Hinnant, sans dépendance).
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let year = yoe as i64 + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

/// Date `AAAA-MM-JJ` (UTC) d'un instant en secondes depuis 1970.
pub fn utc_date(secs: u64) -> String {
    let (y, m, d) = civil_from_days((secs / 86_400) as i64);
    format!("{y:04}-{m:02}-{d:02}")
}

/// Traçabilité gravée dans l'app à la compilation : commit git du projet (suivi de `-dirty`
/// s'il y a des modifications non commitées) et date du build (`SOURCE_DATE_EPOCH` si
/// défini, pour des builds reproductibles). Lu par `naflow::main!`.
pub fn build_stamp(host: &dyn Host, project_dir: &Path, now_secs: u64) -> Vec<(String, String)> {
    let dir = project_dir.to_string_lossy();
    let mut env = Vec::new();
    let commit = host
        .capture("git", &["-C", &dir, "rev-parse", "--short=12", "HEAD"])
        .map(|c| c.trim().to_string())
        .filter(|c| !c.is_empty() && c.chars().all(|ch| ch.is_ascii_hexdigit()));
    if let Some(commit) = commit {
        let dirty = host
            .capture("git", &["-C", &dir, "status", "--porcelain", "--untracked-files=no"])
            .is_some_and(|status| !status.trim().is_empty());
        env.push(("NAFLOW_GIT_COMMIT".to_string(), if dirty { format!("{commit}-dirty") } else { commit }));
    }
    let secs = host.env("SOURCE_DATE_EPOCH").and_then(|s| s.trim().parse().ok()).unwrap_or(now_secs);
    env.push(("NAFLOW_BUILD_DATE".to_string(), utc_date(secs)));
    env
}

/// Options de `naflow build android`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BuildOptions {
    /// Build de débogage (par défaut : release, optimisé).
    pub debug: bool,
    /// Une seule architecture (par défaut : celles de `naflow.toml`).
    pub abi: Option<AndroidAbi>,
}

/// La commande `cargo apk build` à lancer dans le dossier du projet.
pub fn build_command(
    project_dir: &Path,
    package: &str,
    sdk: &Sdk,
    options: &BuildOptions,
    signing: Option<&Signing>,
    stamp: &[(String, String)],
) -> CommandSpec {
    let mut cmd = CommandSpec::new("cargo", &["apk", "build", "-p", package, "--lib"]).in_dir(project_dir);
    if !options.debug {
        cmd.args.push("--release".into());
    }
    if let Some(abi) = options.abi {
        cmd.args.push("--target".into());
        cmd.args.push(abi.rust_target().into());
    }
    for (k, v) in sdk.env().into_iter().chain(stamp.iter().cloned()) {
        cmd = cmd.with_env(k, v);
    }
    if let Some(Signing::Dev { path, .. }) = signing {
        cmd = cmd
            .with_env("CARGO_APK_RELEASE_KEYSTORE", path.to_string_lossy())
            .with_env("CARGO_APK_RELEASE_KEYSTORE_PASSWORD", DEV_KEYSTORE_PASSWORD);
    }
    cmd
}

/// Dossier `target` de cargo pour ce projet.
pub fn target_dir(host: &dyn Host, project_dir: &Path) -> PathBuf {
    if let Some(dir) = host.env("CARGO_TARGET_DIR") {
        let dir = PathBuf::from(dir);
        return if dir.is_absolute() { dir } else { project_dir.join(dir) };
    }
    let manifest = project_dir.join("Cargo.toml");
    host.capture(
        "cargo",
        &["locate-project", "--workspace", "--message-format", "plain", "--manifest-path", &manifest.to_string_lossy()],
    )
    .and_then(|out| PathBuf::from(out.trim()).parent().map(Path::to_path_buf))
    .unwrap_or_else(|| project_dir.to_path_buf())
    .join("target")
}

/// Chemin de l'APK produit par `cargo apk build`.
pub fn apk_path(target_dir: &Path, package: &str, debug: bool) -> PathBuf {
    target_dir.join(if debug { "debug" } else { "release" }).join("apk").join(format!("{package}.apk"))
}

/// Téléphones et émulateurs prêts (`adb devices`).
pub fn devices(adb_output: &str) -> Vec<String> {
    adb_output
        .lines()
        .skip_while(|l| !l.starts_with("List of devices"))
        .skip(1)
        .filter_map(|l| {
            let mut parts = l.split_whitespace();
            let serial = parts.next()?;
            (parts.next() == Some("device")).then(|| serial.to_string())
        })
        .collect()
}

/// Commandes `adb` pour installer puis lancer l'app sur un appareil.
pub fn install_and_start(adb: &str, serial: &str, apk: &Path, app_id: &str) -> [CommandSpec; 2] {
    [
        CommandSpec::new(adb, &["-s", serial, "install", "-r", &apk.to_string_lossy()]),
        CommandSpec::new(
            adb,
            &["-s", serial, "shell", "am", "start", "-n", &format!("{app_id}/android.app.NativeActivity")],
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::host::fake::FakeHost;

    fn sdk_complet() -> FakeHost {
        FakeHost::new()
            .dir("/opt/android-sdk/ndk/26.1.10909125")
            .dir("/opt/android-sdk/ndk/27.2.12479018")
            .dir("/opt/android-sdk/build-tools/34.0.0")
            .dir("/opt/android-sdk/build-tools/9.0.0")
            .dir("/opt/android-sdk/platforms/android-34")
            .dir("/opt/android-sdk/platforms/android-30")
            .file("/opt/android-sdk/platform-tools/adb")
    }

    #[test]
    fn sdk_trouve_avec_le_ndk_le_plus_recent() {
        let sdk = find_sdk(&sdk_complet()).unwrap();
        assert_eq!(sdk.home, PathBuf::from("/opt/android-sdk"));
        assert_eq!(sdk.ndk, Some(PathBuf::from("/opt/android-sdk/ndk/27.2.12479018")));
        assert_eq!(sdk.build_tools.as_deref(), Some("34.0.0"), "34 > 9 : tri numérique, pas alphabétique");
        assert_eq!(sdk.platforms, vec![30, 34]);
        assert_eq!(sdk.adb(), "/opt/android-sdk/platform-tools/adb");
    }

    #[test]
    fn variables_d_environnement_prioritaires() {
        let host = sdk_complet()
            .dir("/sdk/perso")
            .env("ANDROID_HOME", "/sdk/perso")
            .dir("/ndk/a")
            .env("ANDROID_NDK_ROOT", "/ndk/a");
        let sdk = find_sdk(&host).unwrap();
        assert_eq!(sdk.home, PathBuf::from("/sdk/perso"));
        assert_eq!(sdk.ndk, Some(PathBuf::from("/ndk/a")));
        assert_eq!(sdk.adb, None);
        assert_eq!(sdk.adb(), "adb");
        // Emplacement d'Android Studio sous macOS.
        let mut mac = FakeHost::new().dir("/Users/moi/Library/Android/sdk");
        mac.home = Some("/Users/moi".into());
        mac.os = Some(Os::Macos);
        assert_eq!(find_sdk(&mac).unwrap().home, PathBuf::from("/Users/moi/Library/Android/sdk"));
        assert_eq!(find_sdk(&FakeHost::new()), None);
    }

    #[test]
    fn commande_de_build() {
        let sdk = find_sdk(&sdk_complet()).unwrap();
        let signing = Signing::Dev { path: "/home/dev/.android/naflow-dev.keystore".into(), create: None };
        let cmd =
            build_command(Path::new("/projets/app"), "mon-app", &sdk, &BuildOptions::default(), Some(&signing), &[]);
        assert_eq!(cmd.display(), "cargo apk build -p mon-app --lib --release");
        assert_eq!(cmd.cwd, Some(PathBuf::from("/projets/app")));
        assert!(cmd.env.contains(&("ANDROID_NDK_ROOT".into(), "/opt/android-sdk/ndk/27.2.12479018".into())));
        assert!(cmd.env.contains(&("CARGO_APK_RELEASE_KEYSTORE_PASSWORD".into(), "android".into())));

        let debug = BuildOptions { debug: true, abi: Some(AndroidAbi::X86_64) };
        let cmd = build_command(Path::new("/p"), "a", &sdk, &debug, None, &[]);
        assert_eq!(cmd.display(), "cargo apk build -p a --lib --target x86_64-linux-android");
        assert!(!cmd.env.iter().any(|(k, _)| k.starts_with("CARGO_APK")));
    }

    #[test]
    fn cle_de_signature() {
        let host = FakeHost::new();
        let Signing::Dev { path, create: Some(create) } = release_signing(&host).unwrap() else { panic!() };
        assert_eq!(path, PathBuf::from("/home/dev/.android/naflow-dev.keystore"));
        assert_eq!(create.program, "keytool");

        let existante = FakeHost::new().file("/home/dev/.android/naflow-dev.keystore");
        assert!(matches!(release_signing(&existante).unwrap(), Signing::Dev { create: None, .. }));

        let perso = FakeHost::new().env("CARGO_APK_RELEASE_KEYSTORE", "/cles/prod.jks");
        assert!(release_signing(&perso).unwrap_err().to_string().contains("PASSWORD"));
        let perso = perso.env("CARGO_APK_RELEASE_KEYSTORE_PASSWORD", "secret");
        assert_eq!(release_signing(&perso).unwrap(), Signing::User);
    }

    #[test]
    fn dossier_target_et_apk() {
        let host = FakeHost::new().output(
            "cargo locate-project --workspace --message-format plain --manifest-path /ws/apps/a/Cargo.toml",
            "/ws/Cargo.toml\n",
        );
        let target = target_dir(&host, Path::new("/ws/apps/a"));
        assert_eq!(target, PathBuf::from("/ws/target"));
        assert_eq!(apk_path(&target, "a", false), PathBuf::from("/ws/target/release/apk/a.apk"));
        let host = FakeHost::new().env("CARGO_TARGET_DIR", "/tmp/cible");
        assert_eq!(target_dir(&host, Path::new("/p")), PathBuf::from("/tmp/cible"));
    }

    #[test]
    fn appareils_connectes() {
        let sortie = "* daemon started successfully\nList of devices attached\nemulator-5554\tdevice\nR58M123\tunauthorized\n0A1B2C\tdevice product:x\n\n";
        assert_eq!(devices(sortie), vec!["emulator-5554", "0A1B2C"]);
        assert!(devices("List of devices attached\n\n").is_empty());
        let [install, start] = install_and_start("adb", "emulator-5554", Path::new("/t/a.apk"), "fr.exemple.app");
        assert_eq!(install.display(), "adb -s emulator-5554 install -r /t/a.apk");
        assert_eq!(start.display(), "adb -s emulator-5554 shell am start -n fr.exemple.app/android.app.NativeActivity");
    }

    #[test]
    fn dates_du_calendrier() {
        assert_eq!(utc_date(0), "1970-01-01");
        assert_eq!(utc_date(951_782_400), "2000-02-29");
        assert_eq!(utc_date(1_796_802_901), "2026-12-09");
        assert_eq!(utc_date(4_107_542_399), "2100-02-28");
    }

    #[test]
    fn commit_et_date_graves_dans_l_app() {
        let host = FakeHost::new()
            .output("git -C /p rev-parse --short=12 HEAD", "3f2a9c1b7d04\n")
            .output("git -C /p status --porcelain --untracked-files=no", "");
        assert_eq!(
            build_stamp(&host, Path::new("/p"), 1_796_802_901),
            [
                ("NAFLOW_GIT_COMMIT".to_string(), "3f2a9c1b7d04".to_string()),
                ("NAFLOW_BUILD_DATE".to_string(), "2026-12-09".to_string())
            ]
        );
        // Modifications non commitées, et date reproductible.
        let host = host
            .output("git -C /p status --porcelain --untracked-files=no", " M src/lib.rs\n")
            .env("SOURCE_DATE_EPOCH", "0");
        let stamp = build_stamp(&host, Path::new("/p"), 1_796_802_901);
        assert_eq!(stamp[0].1, "3f2a9c1b7d04-dirty");
        assert_eq!(stamp[1].1, "1970-01-01");
        // Hors dépôt git : seulement la date.
        assert_eq!(build_stamp(&FakeHost::new(), Path::new("/p"), 0).len(), 1);
    }
}
