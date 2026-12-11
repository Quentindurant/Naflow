//! `naflow doctor` : tout ce qu'il faut pour construire une app, vérifié une ligne par
//! ligne, avec la commande qui corrige chaque problème.

use naflow_config::AndroidAbi;

use crate::android::{find_sdk, Sdk};
use crate::host::{CommandSpec, Host};

/// Version minimale de Rust (MSRV de Naflow).
pub const MIN_RUST: (u64, u64) = (1, 97);

/// Version de cargo-apk utilisée et testée par Naflow.
pub const CARGO_APK_VERSION: &str = "0.10.0";

/// NDK conseillé.
pub const NDK_VERSION: &str = "27.2.12479018";

/// Résultat d'une vérification.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    /// Prêt.
    Ok,
    /// Optionnel ou seulement utile pour certaines commandes.
    Warning,
    /// Manquant : le build Android échouera.
    Missing,
}

/// Une ligne du diagnostic.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Check {
    /// Ce qui est vérifié.
    pub name: String,
    /// Résultat.
    pub status: Status,
    /// Détail (version trouvée, chemin…).
    pub detail: String,
    /// Comment corriger, en texte.
    pub fix: Option<String>,
    /// Commande que `naflow doctor --corriger` peut lancer seule.
    pub auto_fix: Option<CommandSpec>,
}

impl Check {
    fn ok(name: &str, detail: impl Into<String>) -> Check {
        Check { name: name.into(), status: Status::Ok, detail: detail.into(), fix: None, auto_fix: None }
    }

    fn problem(name: &str, status: Status, detail: impl Into<String>, fix: impl Into<String>) -> Check {
        Check { name: name.into(), status, detail: detail.into(), fix: Some(fix.into()), auto_fix: None }
    }

    fn with_auto_fix(mut self, command: CommandSpec) -> Check {
        self.auto_fix = Some(command);
        self
    }
}

/// `rustc 1.97.1 (…)` → `(1, 97)`.
fn rust_version(output: &str) -> Option<(u64, u64)> {
    let version = output.split_whitespace().nth(1)?;
    let mut parts = version.split(['.', '-']);
    Some((parts.next()?.parse().ok()?, parts.next()?.parse().ok()?))
}

fn sdkmanager(package: &str) -> String {
    format!("sdkmanager \"{package}\"   (outil cmdline-tools du SDK, ou Android Studio › SDK Manager)")
}

/// Toutes les vérifications, pour les architectures et la cible SDK demandées.
pub fn diagnose(host: &dyn Host, abis: &[AndroidAbi], target_sdk: u32) -> Vec<Check> {
    let mut checks = Vec::new();

    // Rust.
    match host.capture("rustc", &["--version"]) {
        Some(out) => match rust_version(&out) {
            Some(v) if v >= MIN_RUST => checks.push(Check::ok("Rust", out.trim())),
            _ => checks.push(
                Check::problem(
                    "Rust",
                    Status::Missing,
                    format!("{} (il faut {}.{} ou plus)", out.trim(), MIN_RUST.0, MIN_RUST.1),
                    "rustup update stable",
                )
                .with_auto_fix(CommandSpec::new("rustup", &["update", "stable"])),
            ),
        },
        None => {
            checks.push(Check::problem("Rust", Status::Missing, "introuvable", "installer Rust : https://rustup.rs"))
        }
    }

    // Cibles Rust Android.
    match host.capture("rustup", &["target", "list", "--installed"]) {
        Some(installed) => {
            let installed: Vec<&str> = installed.lines().map(str::trim).collect();
            let missing: Vec<&str> =
                abis.iter().map(|abi| abi.rust_target()).filter(|t| !installed.contains(t)).collect();
            if missing.is_empty() {
                let names: Vec<&str> = abis.iter().map(|abi| abi.rust_target()).collect();
                checks.push(Check::ok("Cibles Rust Android", names.join(", ")));
            } else {
                let mut args = vec!["target", "add"];
                args.extend(&missing);
                checks.push(
                    Check::problem(
                        "Cibles Rust Android",
                        Status::Missing,
                        format!("manquantes : {}", missing.join(", ")),
                        format!("rustup target add {}", missing.join(" ")),
                    )
                    .with_auto_fix(CommandSpec::new("rustup", &args)),
                );
            }
        }
        None => checks.push(Check::problem(
            "Cibles Rust Android",
            Status::Warning,
            "rustup introuvable : impossible de vérifier",
            "installer Rust avec rustup : https://rustup.rs",
        )),
    }

    // cargo-apk.
    let install_apk = CommandSpec::new("cargo", &["install", "cargo-apk", "--version", CARGO_APK_VERSION, "--locked"]);
    let fix_apk = format!("cargo install cargo-apk --version {CARGO_APK_VERSION} --locked");
    match host.capture("cargo", &["apk", "version"]) {
        Some(out) if out.contains(CARGO_APK_VERSION) => checks.push(Check::ok("cargo-apk", out.trim())),
        Some(out) => checks.push(
            Check::problem(
                "cargo-apk",
                Status::Warning,
                format!("{} (testé avec {CARGO_APK_VERSION})", out.trim()),
                fix_apk,
            )
            .with_auto_fix(install_apk),
        ),
        None => {
            checks.push(Check::problem("cargo-apk", Status::Missing, "introuvable", fix_apk).with_auto_fix(install_apk))
        }
    }

    // Java (signature de l'APK : keytool, apksigner).
    match host.capture("java", &["-version"]) {
        Some(_) => checks.push(Check::ok("Java", "présent")),
        None => checks.push(Check::problem(
            "Java",
            Status::Missing,
            "introuvable (nécessaire pour signer l'APK)",
            "installer un JDK 17 : https://adoptium.net (ou le paquet openjdk-17-jdk)",
        )),
    }

    // SDK Android et ses composants.
    match find_sdk(host) {
        None => checks.push(Check::problem(
            "SDK Android",
            Status::Missing,
            "introuvable (ANDROID_HOME, ~/Android/Sdk, /opt/android-sdk…)",
            "installer Android Studio (il installe le SDK), ou les « command line tools » puis définir ANDROID_HOME",
        )),
        Some(sdk) => sdk_checks(&sdk, target_sdk, &mut checks),
    }
    checks
}

fn sdk_checks(sdk: &Sdk, target_sdk: u32, checks: &mut Vec<Check>) {
    checks.push(Check::ok("SDK Android", sdk.home.to_string_lossy()));
    match &sdk.ndk {
        Some(ndk) => checks.push(Check::ok("NDK Android", ndk.to_string_lossy())),
        None => checks.push(Check::problem(
            "NDK Android",
            Status::Missing,
            "absent",
            sdkmanager(&format!("ndk;{NDK_VERSION}")),
        )),
    }
    if sdk.platforms.contains(&target_sdk) {
        checks.push(Check::ok("Plateforme Android", format!("android-{target_sdk}")));
    } else {
        checks.push(Check::problem(
            "Plateforme Android",
            Status::Missing,
            format!("android-{target_sdk} absente (sdk_cible de naflow.toml)"),
            sdkmanager(&format!("platforms;android-{target_sdk}")),
        ));
    }
    match &sdk.build_tools {
        Some(v) => checks.push(Check::ok("Build-tools", v.clone())),
        None => checks.push(Check::problem(
            "Build-tools",
            Status::Missing,
            "absents",
            sdkmanager(&format!("build-tools;{target_sdk}.0.0")),
        )),
    }
    match &sdk.adb {
        Some(adb) => checks.push(Check::ok("adb", adb.to_string_lossy())),
        None => checks.push(Check::problem(
            "adb",
            Status::Warning,
            "absent (utile seulement pour `naflow run android`)",
            sdkmanager("platform-tools"),
        )),
    }
}

/// Emplacements habituels de libclang (liaisons C du moteur JavaScript, apps TypeScript).
fn libclang_found(host: &dyn Host) -> Option<String> {
    let is_lib = |name: &str| {
        name.starts_with("libclang") && (name.contains(".so") || name.ends_with(".dylib") || name.ends_with(".dll"))
    };
    let mut dirs: Vec<std::path::PathBuf> = Vec::new();
    if let Some(p) = host.env("LIBCLANG_PATH") {
        dirs.push(p.into());
    }
    for base in ["/usr/lib", "/usr/lib64", "/usr/local/lib", "/usr/lib/x86_64-linux-gnu", "/usr/lib/aarch64-linux-gnu"]
    {
        dirs.push(base.into());
    }
    for llvm in host.list_dir(std::path::Path::new("/usr/lib")).into_iter().filter(|d| d.starts_with("llvm")) {
        dirs.push(std::path::Path::new("/usr/lib").join(llvm).join("lib"));
    }
    dirs.push("/Library/Developer/CommandLineTools/usr/lib".into());
    dirs.push("/Applications/Xcode.app/Contents/Developer/Toolchains/XcodeDefault.xctoolchain/usr/lib".into());
    dirs.push("C:\\Program Files\\LLVM\\bin".into());
    dirs.into_iter().find_map(|d| {
        host.list_dir(&d).into_iter().find(|n| is_lib(n)).map(|n| d.join(n).to_string_lossy().into_owned())
    })
}

/// Vérifications propres aux apps TypeScript : Node (compilation du TypeScript) et libclang
/// (build Android du moteur JavaScript).
pub fn typescript_checks(host: &dyn Host) -> Vec<Check> {
    let mut checks = Vec::new();
    let node_major = host
        .capture("node", &["--version"])
        .and_then(|v| v.trim().trim_start_matches('v').split('.').next().and_then(|m| m.parse::<u32>().ok()));
    match node_major {
        Some(m) if m >= 18 => checks.push(Check::ok("Node.js", format!("v{m}"))),
        Some(m) => checks.push(Check::problem(
            "Node.js",
            Status::Missing,
            format!("v{m} (il faut la 18 ou plus récente)"),
            "mettre Node à jour : https://nodejs.org",
        )),
        None => checks.push(Check::problem(
            "Node.js",
            Status::Missing,
            "introuvable (il compile le TypeScript de l'app)",
            "installer Node 18 ou plus récent : https://nodejs.org",
        )),
    }
    match libclang_found(host) {
        Some(path) => checks.push(Check::ok("libclang", path)),
        None => checks.push(Check::problem(
            "libclang",
            Status::Missing,
            "introuvable (le build Android du moteur JavaScript en a besoin)",
            "Linux : sudo apt install libclang-dev · macOS : Xcode · Windows : winget install LLVM.LLVM (ou LIBCLANG_PATH)",
        )),
    }
    checks
}

/// Le rapport à afficher.
pub fn report(checks: &[Check]) -> String {
    let mut out = String::from("Naflow doctor\n\n");
    for c in checks {
        let icon = match c.status {
            Status::Ok => "✅",
            Status::Warning => "⚠️ ",
            Status::Missing => "❌",
        };
        out.push_str(&format!("{icon} {:<22} {}\n", c.name, c.detail));
        if let Some(fix) = &c.fix {
            out.push_str(&format!("   → {fix}\n"));
        }
    }
    let missing = checks.iter().filter(|c| c.status == Status::Missing).count();
    let auto = checks.iter().filter(|c| c.status != Status::Ok && c.auto_fix.is_some()).count();
    out.push('\n');
    if missing == 0 {
        out.push_str("Tout est prêt pour Android. 🎉  Lance `naflow run android` (téléphone branché) ou `naflow build android`.\n");
    } else {
        out.push_str(&format!("{missing} élément(s) manquant(s) pour construire une app Android.\n"));
        if auto > 0 {
            out.push_str(&format!("`naflow doctor --corriger` peut en régler {auto} automatiquement.\n"));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::host::fake::FakeHost;

    fn machine_prete() -> FakeHost {
        FakeHost::new()
            .output("rustc --version", "rustc 1.97.0 (abc 2026-11-26)\n")
            .output("rustup target list --installed", "x86_64-unknown-linux-gnu\naarch64-linux-android\n")
            .output("cargo apk version", "cargo-apk 0.10.0\n")
            .output("java -version", "")
            .dir("/opt/android-sdk/ndk/27.2.12479018")
            .dir("/opt/android-sdk/build-tools/34.0.0")
            .dir("/opt/android-sdk/platforms/android-34")
            .file("/opt/android-sdk/platform-tools/adb")
    }

    #[test]
    fn machine_prete_tout_au_vert() {
        let checks = diagnose(&machine_prete(), &[AndroidAbi::Arm64], 34);
        assert!(checks.iter().all(|c| c.status == Status::Ok), "{checks:#?}");
        assert!(report(&checks).contains("Tout est prêt"));
    }

    #[test]
    fn machine_neuve_avec_les_corrections() {
        let host = FakeHost::new()
            .output("rustc --version", "rustc 1.80.0 (abc 2024-07-21)\n")
            .output("rustup target list --installed", "x86_64-unknown-linux-gnu\n");
        let checks = diagnose(&host, &[AndroidAbi::Arm64, AndroidAbi::X86_64], 34);
        let by_name = |n: &str| checks.iter().find(|c| c.name == n).unwrap();

        assert_eq!(by_name("Rust").status, Status::Missing);
        let cibles = by_name("Cibles Rust Android");
        assert_eq!(cibles.fix.as_deref(), Some("rustup target add aarch64-linux-android x86_64-linux-android"));
        assert_eq!(
            cibles.auto_fix.as_ref().unwrap().display(),
            "rustup target add aarch64-linux-android x86_64-linux-android"
        );
        assert_eq!(
            by_name("cargo-apk").auto_fix.as_ref().unwrap().display(),
            "cargo install cargo-apk --version 0.10.0 --locked"
        );
        assert_eq!(by_name("Java").status, Status::Missing);
        assert_eq!(by_name("SDK Android").status, Status::Missing);

        let texte = report(&checks);
        assert!(texte.contains("5 élément(s) manquant(s)"), "{texte}");
        assert!(texte.contains("`naflow doctor --corriger` peut en régler 3"), "{texte}");
    }

    #[test]
    fn composants_du_sdk_manquants() {
        let host = machine_prete().dir("/opt/android-sdk/platforms/android-30");
        let mut host = host;
        host.dirs.retain(|d| !d.starts_with("/opt/android-sdk/ndk") && !d.ends_with("android-34"));
        host.files.clear();
        let checks = diagnose(&host, &[AndroidAbi::Arm64], 34);
        let by_name = |n: &str| checks.iter().find(|c| c.name == n).unwrap();
        assert_eq!(by_name("NDK Android").status, Status::Missing);
        assert!(by_name("NDK Android").fix.as_ref().unwrap().contains("ndk;27.2.12479018"));
        assert!(by_name("Plateforme Android").fix.as_ref().unwrap().contains("platforms;android-34"));
        assert_eq!(by_name("adb").status, Status::Warning, "adb ne sert qu'à `run`");
    }

    #[test]
    fn version_de_rust() {
        assert_eq!(rust_version("rustc 1.97.0 (abc 2026-11-26)"), Some((1, 97)));
        assert_eq!(rust_version("rustc 1.98.0-nightly (x)"), Some((1, 98)));
        assert_eq!(rust_version("n'importe quoi"), None);
    }

    #[test]
    fn verifications_typescript() {
        let prete =
            FakeHost::new().output("node --version", "v22.23.5\n").file("/usr/lib/llvm-18/lib/libclang-18.so.18");
        let checks = typescript_checks(&prete);
        assert!(checks.iter().all(|c| c.status == Status::Ok), "{checks:#?}");
        assert_eq!(checks[0].detail, "v22");

        let vieille = FakeHost::new().output("node --version", "v16.20.0\n");
        let checks = typescript_checks(&vieille);
        assert_eq!(checks[0].status, Status::Missing);
        assert_eq!(checks[1].status, Status::Missing);
        assert!(checks[1].fix.as_ref().unwrap().contains("libclang-dev"));
    }
}
