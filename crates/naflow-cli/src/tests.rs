//! Tests de bout en bout de la CLI, sur une machine simulée et de vrais dossiers temporaires.

use std::path::{Path, PathBuf};

use crate::host::fake::FakeHost;
use crate::*;

fn args(line: &str) -> Vec<String> {
    line.split_whitespace().map(str::to_string).collect()
}

/// Lance `naflow <line>` ; renvoie (code, sortie, erreurs).
fn naflow(line: &str, host: &FakeHost, cwd: &Path) -> (i32, String, String) {
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = run(args(line), host, cwd, &mut out, &mut err);
    (code, String::from_utf8(out).unwrap(), String::from_utf8(err).unwrap())
}

/// Dossier temporaire propre à un test.
fn temp(test: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("naflow-cli-{test}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn machine_android() -> FakeHost {
    FakeHost::new()
        .dir("/opt/android-sdk/ndk/27.2.12479018")
        .dir("/opt/android-sdk/build-tools/34.0.0")
        .dir("/opt/android-sdk/platforms/android-34")
        .file("/opt/android-sdk/platform-tools/adb")
        .file("/home/dev/.android/naflow-dev.keystore")
        .env("CARGO_TARGET_DIR", "/cible")
}

#[test]
fn analyse_des_commandes() {
    assert_eq!(parse(args("")).unwrap().command, Command::Help);
    assert_eq!(parse(args("--version")).unwrap().command, Command::Version);
    assert_eq!(parse(args("doctor --corriger")).unwrap().command, Command::Doctor { fix: true });
    assert_eq!(parse(args("sync --check")).unwrap().command, Command::Sync { check_only: true });
    let i = parse(args("-C apps/caisse build android --debug --architecture x86_64")).unwrap();
    assert_eq!(i.dir, Some(PathBuf::from("apps/caisse")));
    assert_eq!(i.command, Command::BuildAndroid(android::BuildOptions { debug: true, abi: Some(AndroidAbi::X86_64) }));
    assert_eq!(
        parse(args("run android --appareil emulator-5554 --journaux")).unwrap().command,
        Command::RunAndroid { build: Default::default(), device: Some("emulator-5554".into()), logs: true }
    );
    let Command::New(o) = parse(args("new caisse --id fr.boulangerie.caisse")).unwrap().command else { panic!() };
    assert_eq!((o.name.as_str(), o.id.as_deref()), ("caisse", Some("fr.boulangerie.caisse")));
}

#[test]
fn commandes_mal_ecrites() {
    for (line, attendu) in [
        ("lancement", "inconnue"),
        ("new", "donne un nom"),
        ("new a b", "en trop"),
        ("build", "précise la plateforme"),
        ("build windows", "inconnue"),
        ("build android --architecture mips", "mips"),
        ("build android --journaux", "option inconnue"),
        ("new app --id", "attend une valeur"),
    ] {
        let e = parse(args(line)).unwrap_err();
        assert_eq!(e.code, 2, "{line}");
        assert!(e.to_string().contains(attendu), "{line} : {e}");
    }
    // iOS : expliqué, pas une faute de frappe.
    let e = parse(args("build ios")).unwrap_err();
    assert_eq!(e.code, 1);
    assert!(e.to_string().contains("Mac"));
}

#[test]
fn aide_version_et_erreurs() {
    let host = FakeHost::new();
    let (code, out, _) = naflow("aide", &host, Path::new("/"));
    assert_eq!(code, 0);
    assert!(out.contains("new <nom>") && out.contains("run android"));
    assert_eq!(naflow("version", &host, Path::new("/")).1, format!("naflow {VERSION}\n"));
    let (code, _, err) = naflow("voler", &host, Path::new("/"));
    assert_eq!(code, 2);
    assert!(err.contains("erreur : commande « voler » inconnue") && err.contains("naflow aide"), "{err}");
}

#[test]
fn new_puis_check_puis_sync() {
    let dir = temp("new-check");
    let host = FakeHost::new();
    let (code, out, err) = naflow("new mon-app", &host, &dir);
    assert_eq!(code, 0, "{err}");
    assert!(out.contains("cd mon-app") && out.contains("com.example"), "{out}");

    let app = dir.join("mon-app");
    let (code, out, err) = naflow("check", &host, &app.join("src"));
    assert_eq!(code, 0, "{err}");
    assert!(out.contains("« Mon App » (com.example.monapp) version 0.1.0"), "{out}");
    assert!(out.contains("refusé par Google Play"), "{out}");
    assert!(out.contains("✅ Cargo.toml à jour"), "{out}");

    // On ajoute un module : Cargo.toml n'est plus à jour, puis sync le corrige.
    let toml = std::fs::read_to_string(app.join("naflow.toml")).unwrap();
    let toml = toml
        .replace("# [modules]\n# camera", "[modules]\ncamera")
        .replace("[android]", "[android]\n")
        .replace("version = \"0.1.0\"", "version = \"0.2.0\"");
    std::fs::write(app.join("naflow.toml"), toml).unwrap();
    assert!(naflow("check", &host, &app).1.contains("n'est pas à jour"));
    let (code, _, err) = naflow("sync --verifier", &host, &app);
    assert_eq!(code, 1);
    assert!(err.contains("lance `naflow sync`"), "{err}");
    let (code, out, err) = naflow("-C mon-app sync", &host, &dir);
    assert_eq!(code, 0, "{err}");
    assert!(out.contains("0.1.0 → 0.2.0") && out.contains("mis à jour"), "{out}");
    let cargo = std::fs::read_to_string(app.join("Cargo.toml")).unwrap();
    assert!(cargo.contains("android.permission.CAMERA"));
    assert_eq!(naflow("sync --verifier", &host, &app).0, 0);

    // Un projet ne s'écrase pas.
    let (code, _, err) = naflow("new mon-app", &host, &dir);
    assert_eq!(code, 1);
    assert!(err.contains("existe déjà"));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn erreurs_de_naflow_toml_listees() {
    let dir = temp("erreurs");
    std::fs::write(dir.join("naflow.toml"), "[app]\nnom = \"\"\nidentifiant = \"x\"\nversion = \"1\"\n").unwrap();
    std::fs::write(dir.join("Cargo.toml"), "[package]\nname = \"a\"\nversion = \"0.1.0\"\n").unwrap();
    let (code, _, err) = naflow("check", &FakeHost::new(), &dir);
    assert_eq!(code, 1);
    assert!(err.contains("naflow.toml contient 3 erreur(s)") && err.contains("✗ app.identifiant"), "{err}");
    let (code, _, err) = naflow("check", &FakeHost::new(), Path::new("/"));
    assert_eq!(code, 1);
    assert!(err.contains("naflow new"), "{err}");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn build_android_de_bout_en_bout() {
    let dir = temp("build");
    assert_eq!(naflow("new appli --id fr.exemple.appli", &FakeHost::new(), &dir).0, 0);
    let app = dir.join("appli");
    let host = machine_android();
    let (code, out, err) = naflow("build android", &host, &app);
    assert_eq!(code, 0, "{err}");
    let ran = host.ran.borrow();
    assert_eq!(ran.len(), 1, "clé déjà présente : seule la compilation est lancée");
    assert_eq!(ran[0].display(), "cargo apk build -p appli --lib --release");
    assert_eq!(ran[0].cwd.as_deref(), Some(app.as_path()));
    assert!(ran[0]
        .env
        .contains(&("CARGO_APK_RELEASE_KEYSTORE".into(), "/home/dev/.android/naflow-dev.keystore".into())));
    assert!(out.contains("clé de développement") && out.contains("✅ APK : /cible/release/apk/appli.apk"), "{out}");
    std::fs::remove_dir_all(&dir).unwrap();
}

/// B-107b : `naflow bundle` compile le TypeScript (esbuild), sans lancer cargo ; refusé hors
/// d'une app TypeScript.
#[test]
fn naflow_bundle_compile_le_typescript_sans_cargo() {
    assert_eq!(parse(args("-C mobile bundle")).unwrap().command, Command::Bundle);
    assert!(parse(args("bundle --vite")).is_err());
    let dir = temp("bundle");
    assert_eq!(naflow("new appli --typescript --id fr.exemple.appli", &FakeHost::new(), &dir).0, 0);
    let app = dir.join("appli");
    let host = FakeHost::new();
    let (code, out, err) = naflow("bundle", &host, &app);
    assert_eq!(code, 0, "{err}");
    let ran = host.ran.borrow();
    assert_eq!(ran.len(), 1, "esbuild seulement : {:?}", ran.iter().map(|c| c.display()).collect::<Vec<_>>());
    assert!(
        ran[0].display().contains("esbuild") && ran[0].display().contains("--alias:@naflow/bridge"),
        "{}",
        ran[0].display()
    );
    assert!(app.join(".naflow/lib.rs").is_file() && app.join(".naflow/entry.tsx").is_file());
    assert!(out.contains("✅ .naflow/bundle.js à jour"), "{out}");
    drop(ran);

    assert_eq!(naflow("new rust --id fr.exemple.rust", &FakeHost::new(), &dir).0, 0);
    let (code, _, err) = naflow("bundle", &FakeHost::new(), &dir.join("rust"));
    assert_eq!(code, 1);
    assert!(err.contains("pas d'app TypeScript ici"), "{err}");
    std::fs::remove_dir_all(&dir).unwrap();
}

/// ADR 0018 : chaque app générée porte le `[patch]` de `wgpu-hal` (simulateur iOS) ; un
/// `[patch]` de l'espace de travail de Naflow ne s'appliquerait pas à elle.
#[test]
fn les_apps_generees_portent_le_correctif_wgpu_hal() {
    let dir = temp("patch-wgpu");
    for (commande, nom) in [("new rust --id fr.ex.rust", "rust"), ("new ts --typescript --id fr.ex.ts", "ts")] {
        assert_eq!(naflow(commande, &FakeHost::new(), &dir).0, 0);
        let cargo = std::fs::read_to_string(dir.join(nom).join("Cargo.toml")).unwrap();
        assert!(
            cargo.contains("[patch.crates-io]\nwgpu-hal = { git = \"https://github.com/Quentindurant/Naflow\" }\n"),
            "{cargo}"
        );
    }
    assert_eq!(
        naflow("new locale --typescript --id fr.ex.l --naflow-local /src/naflow/crates/naflow", &FakeHost::new(), &dir)
            .0,
        0
    );
    let cargo = std::fs::read_to_string(dir.join("locale/Cargo.toml")).unwrap();
    assert!(cargo.contains("wgpu-hal = { path = \"/src/naflow/vendor/wgpu-hal\" }"), "{cargo}");
    // L'exemple TypeScript du dépôt aussi.
    let exemple =
        std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples/typescript/Cargo.toml")).unwrap();
    assert!(exemple.contains("wgpu-hal = { path = \"../../vendor/wgpu-hal\" }"), "{exemple}");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn analyse_de_naflow_web() {
    let Command::Web { new, build, site } =
        parse(args("web https://www.ma-boulangerie.fr/carte --debug --architecture x86_64")).unwrap().command
    else {
        panic!()
    };
    assert_eq!(new.name, "ma-boulangerie-fr", "nom tiré de l'adresse");
    assert_eq!(new.web.as_deref(), Some("https://www.ma-boulangerie.fr/carte"));
    assert_eq!(build, android::BuildOptions { debug: true, abi: Some(AndroidAbi::X86_64) });
    assert!(site, "le site est lu par défaut");
    let Command::Web { site, .. } = parse(args("web https://monsite.fr --sans-site")).unwrap().command else {
        panic!()
    };
    assert!(!site);
    let Command::Web { new, .. } =
        parse(args("web https://monsite.fr --nom caisse --id fr.monsite.caisse")).unwrap().command
    else {
        panic!()
    };
    assert_eq!((new.name.as_str(), new.id.as_deref()), ("caisse", Some("fr.monsite.caisse")));
    let Command::New(o) = parse(args("new vitrine --web https://monsite.fr")).unwrap().command else { panic!() };
    assert_eq!(o.web.as_deref(), Some("https://monsite.fr"));

    for (line, attendu) in [
        ("web", "quel site"),
        ("web https://a.fr https://b.fr", "en trop"),
        ("web https://a.fr --journaux", "option inconnue"),
        ("web https://a.fr --architecture mips", "mips"),
        ("web ://", "--nom"),
        ("new vitrine --web", "attend une valeur"),
    ] {
        let e = parse(args(line)).unwrap_err();
        assert_eq!(e.code, 2, "{line}");
        assert!(e.to_string().contains(attendu), "{line} : {e}");
    }
}

#[test]
fn naflow_web_cree_le_projet_et_construit_l_apk() {
    let dir = temp("web");
    let host = machine_android();
    let (code, out, err) = naflow("web https://www.ma-boulangerie.fr/ --id fr.boulangerie.app", &host, &dir);
    assert_eq!(code, 0, "{err}");
    let app = dir.join("ma-boulangerie-fr");
    // Le projet est une coque web, déjà synchronisée, et se recharge.
    let projet = crate::project::load(&app).unwrap();
    assert_eq!(projet.config.web().unwrap().start_url().as_str(), "https://www.ma-boulangerie.fr/");
    assert!(!projet.synced().unwrap().changed);
    // Puis l'APK release, dans le dossier du projet.
    let ran = host.ran.borrow();
    assert_eq!(ran.len(), 1);
    assert_eq!(ran[0].display(), "cargo apk build -p ma-boulangerie-fr --lib --release");
    assert_eq!(ran[0].cwd.as_deref(), Some(app.as_path()));
    assert!(out.contains("coque web") && out.contains("✅ APK : /cible/release/apk/ma-boulangerie-fr.apk"), "{out}");
    assert!(!out.contains("com.example"), "identifiant fourni : pas d'avertissement");
    drop(ran);

    // Dossier déjà pris : rien n'est écrasé, rien n'est compilé.
    let host = machine_android();
    let (code, _, err) = naflow("web https://ma-boulangerie.fr", &host, &dir);
    assert_eq!(code, 1);
    assert!(err.contains("existe déjà"), "{err}");
    assert!(host.ran.borrow().is_empty());
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Un PNG minimal (en-tête lu par `icon::png_size`) de `side` × `side` px.
fn png(side: u32) -> Vec<u8> {
    let mut b = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0, 0, 0, 13];
    b.extend_from_slice(b"IHDR");
    b.extend_from_slice(&side.to_be_bytes());
    b.extend_from_slice(&side.to_be_bytes());
    b.extend_from_slice(&[8, 6, 0, 0, 0]);
    b
}

#[test]
fn naflow_web_prend_nom_icone_et_couleur_sur_le_site() {
    let dir = temp("web-site");
    let host = machine_android()
        .page("https://boulangerie.fr/", r#"<title>Accueil</title><link rel="manifest" href="/manifest.json">"#)
        .page(
            "https://boulangerie.fr/manifest.json",
            r##"{"short_name": "Boulangerie", "background_color": "#F5E6D3",
                 "icons": [{"src": "/icone-512.png", "sizes": "512x512", "type": "image/png"},
                           {"src": "/masque.png", "sizes": "432x432", "type": "image/png", "purpose": "maskable"}]}"##,
        )
        .page("https://boulangerie.fr/icone-512.png", png(512))
        .page("https://boulangerie.fr/masque.png", png(432));
    let (code, out, err) = naflow("web https://boulangerie.fr/ --id fr.boulangerie.app", &host, &dir);
    assert_eq!(code, 0, "{err}");
    assert!(out.contains("manifeste lu") && out.contains("icône 512 × 512 px"), "{out}");
    let app = dir.join("boulangerie-fr");
    let projet = crate::project::load(&app).unwrap();
    assert_eq!(projet.config.name(), "Boulangerie", "short_name du manifeste");
    let toml = std::fs::read_to_string(app.join("naflow.toml")).unwrap();
    assert!(toml.contains("icone = \"assets/icone.png\""), "{toml}");
    assert!(toml.contains("fond = \"#F5E6D3\""), "{toml}");
    assert_eq!(std::fs::read(app.join("assets/icone.png")).unwrap(), png(512));
    assert!(!projet.synced().unwrap().changed, "projet synchronisé, icône comprise");
    assert!(app.join(".naflow/android/res/mipmap-xxxhdpi/ic_launcher.png").is_file(), "icône Android générée");
    // Icône adaptative : l'icône « maskable » du site, sur la couleur de lancement.
    assert!(toml.contains("icone_adaptative = \"assets/icone-adaptative.png\""), "{toml}");
    assert!(toml.contains("fond_icone = \"#F5E6D3\""), "{toml}");
    assert_eq!(std::fs::read(app.join("assets/icone-adaptative.png")).unwrap(), png(432));
    let res = app.join(".naflow/android/res");
    assert!(res.join("mipmap-xxxhdpi/ic_launcher_foreground.png").is_file());
    assert!(res.join("mipmap-anydpi-v26/ic_launcher.xml").is_file());
    let (code, out, err) = naflow("check", &FakeHost::new(), &app);
    assert_eq!(code, 0, "{err}");
    assert!(
        out.contains(
            "Icône adaptative (Android 8 et plus) : assets/icone-adaptative.png (432 × 432 px) sur fond #F5E6D3"
        ),
        "{out}"
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn naflow_web_sans_site_ou_site_refuse_ne_contacte_rien() {
    let dir = temp("web-sans-site");
    let host = machine_android().page("https://monsite.fr/", "<title>Ne pas lire</title>");
    let (code, out, err) = naflow("web https://monsite.fr --sans-site --id fr.monsite.app", &host, &dir);
    assert_eq!(code, 0, "{err}");
    assert!(host.fetched.borrow().is_empty(), "--sans-site : aucune requête");
    assert!(!out.contains("Lecture du site"), "{out}");
    let toml = std::fs::read_to_string(dir.join("monsite-fr/naflow.toml")).unwrap();
    assert!(!toml.contains("Ne pas lire") && !toml.contains("\nicone = "), "rien pris sur le site : {toml}");

    // Adresse refusée : rien n'est demandé au réseau.
    let host = machine_android();
    let (code, _, _) = naflow("web http://autre.fr", &host, &dir);
    assert_eq!(code, 1);
    assert!(host.fetched.borrow().is_empty(), "site non chiffré : pas contacté");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn naflow_web_refuse_un_site_non_securise_et_guide_si_le_build_echoue() {
    let dir = temp("web-echec");
    // http:// hors développement local : refusé avant d'écrire quoi que ce soit.
    let (code, _, err) = naflow("web http://monsite.fr", &machine_android(), &dir);
    assert_eq!(code, 1);
    assert!(err.contains("n'est pas chiffrée"), "{err}");
    assert!(!dir.join("monsite-fr").exists());

    // Sans SDK : le projet reste créé, et on dit comment reprendre.
    let (code, out, err) = naflow("web https://monsite.fr", &FakeHost::new(), &dir);
    assert_eq!(code, 1);
    assert!(out.contains("com.example.monsitefr"), "identifiant provisoire signalé : {out}");
    assert!(err.contains("SDK Android introuvable") && err.contains("build android"), "{err}");
    assert!(dir.join("monsite-fr/naflow.toml").is_file());
    std::fs::remove_dir_all(&dir).unwrap();
}

/// B-106d2 : `naflow check` lit les adresses de `fetch` écrites en dur dans le code
/// TypeScript de l'app, et échoue sur un hôte non déclaré ou du `http://` hors développement.
#[test]
fn check_verifie_les_adresses_de_fetch() {
    let dir = temp("check-fetch");
    assert_eq!(naflow("new appli --typescript --id fr.exemple.appli", &FakeHost::new(), &dir).0, 0);
    let app = dir.join("appli");
    let (code, out, err) = naflow("check", &FakeHost::new(), &app);
    assert_eq!(code, 0, "{err}");
    assert!(!out.contains("fetch"), "le modèle n'a pas de fetch : {out}");

    let toml = std::fs::read_to_string(app.join("naflow.toml")).unwrap();
    std::fs::write(
        app.join("naflow.toml"),
        format!("{toml}\n[modules]\nfetch = {{ hotes = [\"api.boulangerie.fr\", \"*.cdn.boulangerie.fr\"] }}\n"),
    )
    .unwrap();
    std::fs::create_dir_all(app.join("components")).unwrap();
    std::fs::write(
        app.join("components/prix.ts"),
        "export const API = \"https://x\";\nexport function prix(id: string) {\n  fetch(\"https://API.boulangerie.fr/prix\");\n  fetch(`https://img.cdn.boulangerie.fr/${id}.png`);\n  fetch(\"http://localhost:4000/dev\");\n  fetch(`${API}/x`);\n  return fetch(\"https://boutique.fr/prix\");\n}\n",
    )
    .unwrap();
    // Le code généré, les dépendances et un `fetch` local ne sont pas lus.
    for (chemin, contenu) in [
        ("node_modules/lib/index.js", "fetch(\"https://ailleurs.fr/\");\n"),
        (".naflow/autre.ts", "fetch(\"https://ailleurs.fr/\");\n"),
        ("components/local.ts", "function fetch(x: string) { return x; }\nfetch(\"https://ailleurs.fr/\");\n"),
        ("components/types.d.ts", "declare function f(): void;\n"),
    ] {
        std::fs::create_dir_all(app.join(chemin).parent().unwrap()).unwrap();
        std::fs::write(app.join(chemin), contenu).unwrap();
    }
    let (code, out, err) = naflow("check", &FakeHost::new(), &app);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("ℹ️  fetch : 1 adresse(s) construite(s) à l'exécution"), "{out}");
    assert!(err.contains("fetch : 1 adresse(s) écrite(s) en dur refusée(s)"), "{err}");
    assert!(
        err.contains("components/prix.ts:7 : hôte « boutique.fr » non déclaré : ajoute-le à `[modules] fetch = { hotes = [\"boutique.fr\"] }`"),
        "{err}"
    );
    assert!(!err.contains("ailleurs.fr"), "{err}");

    // http:// hors développement : refusé, même si l'hôte est déclaré.
    std::fs::write(app.join("components/prix.ts"), "fetch(\"http://api.boulangerie.fr/prix\");\n").unwrap();
    let (code, _, err) = naflow("check", &FakeHost::new(), &app);
    assert_eq!(code, 1);
    assert!(
        err.contains("components/prix.ts:1 : « http://api.boulangerie.fr » est refusé dans un build de publication"),
        "{err}"
    );

    std::fs::write(
        app.join("components/prix.ts"),
        "fetch(\"https://api.boulangerie.fr/prix\");\nfetch(\"https://a.cdn.boulangerie.fr/\");\n",
    )
    .unwrap();
    let (code, out, err) = naflow("check", &FakeHost::new(), &app);
    assert_eq!(code, 0, "{err}");
    assert!(out.contains("✅ fetch : 2 adresse(s) écrite(s) en dur, hôtes déclarés"), "{out}");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn icone_de_l_app_jusqu_a_l_apk() {
    let dir = temp("icone");
    assert_eq!(naflow("new appli --id fr.exemple.appli", &FakeHost::new(), &dir).0, 0);
    let app = dir.join("appli");
    let (_, out, _) = naflow("check", &FakeHost::new(), &app);
    assert!(out.contains("Icône : celle d'Android par défaut"), "{out}");

    // Une icône déclarée mais absente : erreur claire, rien n'est compilé.
    let toml = std::fs::read_to_string(app.join("naflow.toml")).unwrap();
    let toml = toml.replace("orientation = \"auto\"", "orientation = \"auto\"\nicone = \"assets/icone.png\"");
    std::fs::write(app.join("naflow.toml"), toml).unwrap();
    let host = machine_android();
    let (code, _, err) = naflow("build android", &host, &app);
    assert_eq!(code, 1);
    assert!(err.contains("app.icone") && err.contains("introuvable"), "{err}");
    assert!(host.ran.borrow().is_empty());

    // Icône de 256 px : contrôlée par check, placée en xxxhdpi, référencée par Cargo.toml.
    std::fs::create_dir_all(app.join("assets")).unwrap();
    std::fs::write(app.join("assets/icone.png"), crate::icon::test_png(256, 256)).unwrap();
    let (code, out, err) = naflow("check", &FakeHost::new(), &app);
    assert_eq!(code, 0, "{err}");
    assert!(out.contains("Icône : assets/icone.png (256 × 256 px)") && out.contains("Google Play"), "{out}");
    let host = machine_android();
    let (code, _, err) = naflow("build android", &host, &app);
    assert_eq!(code, 0, "{err}");
    assert_eq!(host.ran.borrow().len(), 1);
    let res = app.join(".naflow/android/res/mipmap-xxxhdpi/ic_launcher.png");
    assert_eq!(std::fs::read(res).unwrap(), crate::icon::test_png(256, 256));
    let cargo = std::fs::read_to_string(app.join("Cargo.toml")).unwrap();
    assert!(cargo.contains("resources = \".naflow/android/res\"") && cargo.contains("icon = \"@mipmap/ic_launcher\""));
    assert_eq!(naflow("sync --verifier", &FakeHost::new(), &app).0, 0);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn build_android_sans_sdk_ou_qui_echoue() {
    let dir = temp("build-echec");
    assert_eq!(naflow("new appli", &FakeHost::new(), &dir).0, 0);
    let app = dir.join("appli");
    let (code, _, err) = naflow("build android", &FakeHost::new(), &app);
    assert_eq!(code, 1);
    assert!(err.contains("SDK Android introuvable") && err.contains("naflow doctor"), "{err}");

    let mut host = machine_android();
    host.fail.insert("cargo".into());
    let (code, _, err) = naflow("build android --debug", &host, &app);
    assert_eq!(code, 1);
    assert!(err.contains("compilation Android a échoué"), "{err}");
    assert_eq!(host.ran.borrow()[0].display(), "cargo apk build -p appli --lib");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn premiere_cle_de_developpement_creee() {
    let dir = temp("cle");
    assert_eq!(naflow("new appli", &FakeHost::new(), &dir).0, 0);
    let mut host = machine_android();
    host.files.retain(|f| !f.ends_with("naflow-dev.keystore"));
    host.home = Some(dir.join("maison"));
    let (code, out, err) = naflow("build android", &host, &dir.join("appli"));
    assert_eq!(code, 0, "{err}");
    let ran = host.ran.borrow();
    assert_eq!(ran[0].program, "keytool");
    assert!(dir.join("maison/.android").is_dir(), "dossier de la clé créé");
    assert!(out.contains("Création d'une clé de signature de développement"), "{out}");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn run_android_installe_et_lance() {
    let dir = temp("run");
    assert_eq!(naflow("new appli --id fr.exemple.appli", &FakeHost::new(), &dir).0, 0);
    let app = dir.join("appli");
    let adb = "/opt/android-sdk/platform-tools/adb";

    // Aucun téléphone.
    let host = machine_android().output(&format!("{adb} devices"), "List of devices attached\n\n");
    let (code, _, err) = naflow("run android", &host, &app);
    assert_eq!(code, 1);
    assert!(err.contains("débogage USB"), "{err}");

    // Deux appareils : le premier est choisi, puis journaux.
    let host = machine_android()
        .output(&format!("{adb} devices"), "List of devices attached\nemulator-5554\tdevice\nR58M\tdevice\n")
        .output(&format!("{adb} -s emulator-5554 shell pidof -s fr.exemple.appli"), "4242\n");
    let (code, out, err) = naflow("run android --journaux", &host, &app);
    assert_eq!(code, 0, "{err}");
    let ran: Vec<String> = host.ran.borrow().iter().map(|c| c.display()).collect();
    assert_eq!(
        ran[1..],
        [
            format!("{adb} -s emulator-5554 install -r /cible/release/apk/appli.apk"),
            format!("{adb} -s emulator-5554 shell am start -n fr.exemple.appli/android.app.NativeActivity"),
            format!("{adb} -s emulator-5554 logcat --pid=4242"),
        ]
    );
    assert!(out.contains("Plusieurs appareils") && out.contains("est lancée sur emulator-5554"), "{out}");

    // Appareil choisi mais absent.
    let (code, _, err) = naflow("run android --appareil ABC", &host, &app);
    assert_eq!(code, 1);
    assert!(err.contains("« ABC » non connecté"), "{err}");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn doctor_corrige_ce_qu_il_peut() {
    let host =
        FakeHost::new().output("rustc --version", "rustc 1.97.0 (x)\n").output("rustup target list --installed", "");
    let (code, out, err) = naflow("doctor --corriger", &host, Path::new("/"));
    assert_eq!(code, 1, "il manque encore le SDK");
    assert!(err.contains("installation incomplète"));
    let ran: Vec<String> = host.ran.borrow().iter().map(|c| c.display()).collect();
    assert_eq!(ran, ["rustup target add aarch64-linux-android", "cargo install cargo-apk --version 0.10.0 --locked"]);
    assert!(out.contains("▶ rustup target add aarch64-linux-android"), "{out}");
}

#[test]
fn la_demo_du_depot_est_synchronisee() {
    // Le Cargo.toml de la démo est généré par `naflow sync` : il doit le rester.
    let demo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/demo");
    let (code, out, err) = naflow("sync --verifier", &FakeHost::new(), &demo);
    assert_eq!(code, 0, "{out}{err}");
}

#[test]
fn add_active_un_module_et_met_cargo_toml_a_jour() {
    let dir = temp("add");
    assert_eq!(naflow("new appli --id fr.exemple.appli", &FakeHost::new(), &dir).0, 0);
    let app = dir.join("appli");
    let host = FakeHost::new();

    // Raison obligatoire pour la caméra.
    let (code, _, err) = naflow("add camera", &host, &app);
    assert_eq!(code, 1);
    assert!(err.contains("--raison"), "{err}");

    let args: Vec<String> = ["add", "camera", "--raison", "Scanner les tickets de caisse"].map(String::from).to_vec();
    let (mut out, mut err) = (Vec::new(), Vec::new());
    assert_eq!(run(args, &host, &app, &mut out, &mut err), 0, "{}", String::from_utf8_lossy(&err));
    let out = String::from_utf8(out).unwrap();
    assert!(out.contains("Module « camera » activé") && out.contains("android.permission.CAMERA"), "{out}");
    assert!(out.contains("NSCameraUsageDescription") && out.contains("Cargo.toml mis à jour"), "{out}");
    let cargo = std::fs::read_to_string(app.join("Cargo.toml")).unwrap();
    assert!(cargo.contains("android.permission.CAMERA"));
    assert_eq!(naflow("sync --verifier", &host, &app).0, 0);

    // Un module sans permission, et une faute de frappe.
    let (code, out, _) = naflow("add haptics", &host, &app);
    assert_eq!(code, 0);
    assert!(out.contains("android.permission.VIBRATE"), "{out}");
    let (code, _, err) = naflow("add camra", &host, &app);
    assert_eq!(code, 1);
    assert!(err.contains("vouliez-vous dire « camera »"), "{err}");
    assert_eq!(parse(args_of("add")).unwrap_err().code, 2);
    std::fs::remove_dir_all(&dir).unwrap();
}

fn args_of(line: &str) -> Vec<String> {
    line.split_whitespace().map(str::to_string).collect()
}

#[test]
fn analyser_un_projet_next() {
    assert_eq!(
        parse(args("analyser apps/web")).unwrap().command,
        Command::Analyze { project: Some(PathBuf::from("apps/web")), format: ReportFormat::Text, embedded: vec![] }
    );
    assert_eq!(
        parse(args("analyze --json")).unwrap().command,
        Command::Analyze { project: None, format: ReportFormat::Json, embedded: vec![] }
    );
    assert_eq!(
        parse(args("analyser --markdown .")).unwrap().command,
        Command::Analyze { project: Some(PathBuf::from(".")), format: ReportFormat::Markdown, embedded: vec![] }
    );
    assert_eq!(parse(args("analyser --json --markdown")).unwrap_err().code, 2);
    assert_eq!(
        parse(args("analyser --natif apps/web")).unwrap().command,
        Command::Analyze { project: Some(PathBuf::from("apps/web")), format: ReportFormat::Native, embedded: vec![] }
    );
    assert_eq!(parse(args("analyser --natif --json")).unwrap_err().code, 2);
    assert_eq!(parse(args("analyser --jsn")).unwrap_err().code, 2);
    assert_eq!(parse(args("analyser a b")).unwrap_err().code, 2);
    assert_eq!(
        parse(args("analyser --embarquee / apps/web --embarquee /produits/[id]")).unwrap().command,
        Command::Analyze {
            project: Some(PathBuf::from("apps/web")),
            format: ReportFormat::Text,
            embedded: vec!["/".into(), "/produits/[id]".into()],
        }
    );
    assert_eq!(parse(args("analyser --embarquee")).unwrap_err().code, 2);
    assert_eq!(parse(args("analyser --embarquee produits")).unwrap_err().code, 2, "une route commence par /");

    // Le projet de référence, depuis la racine du monorepo.
    let exemple = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/next-nest");
    let (code, out, err) = naflow("analyser apps/web", &FakeHost::new(), &exemple);
    assert_eq!(code, 0, "{err}");
    assert!(out.contains("apps/web : app/ (App Router)"), "{out}");
    assert!(out.contains("✅ /produits/[id]") && out.contains("embarquée"), "{out}");
    assert!(
        out.contains("🌐 /compte") && out.contains("`cookies()` dépend de la requête — app/compte/page.tsx:5"),
        "{out}"
    );
    assert!(out.contains("3 embarquée(s), 3 connectée(s), 1 route(s) API sur le serveur"), "{out}");

    // En JSON : rien d'autre que le rapport sur la sortie, lisible par un outil.
    let (code, out, err) = naflow("analyser apps/web --json", &FakeHost::new(), &exemple);
    assert_eq!(code, 0, "{err}");
    let rapport: serde_json::Value = serde_json::from_str(&out).expect("JSON seul sur la sortie");
    assert_eq!(rapport["version"], 1);
    assert_eq!(rapport["summary"], serde_json::json!({"embarquee": 3, "connectee": 3, "serveur": 1}));
    let compte = rapport["routes"].as_array().unwrap().iter().find(|r| r["path"] == "/compte").unwrap();
    assert_eq!(compte["verdict"], "connectee");
    assert_eq!(
        compte["reasons"][0],
        serde_json::json!({
            "code": "request_api",
            "detail": "cookies",
            "message": "`cookies()` dépend de la requête",
            "file": "app/compte/page.tsx",
            "line": 5,
        })
    );

    // En Markdown : le résumé d'un job GitHub Actions.
    let (code, out, err) = naflow("analyser apps/web --markdown", &FakeHost::new(), &exemple);
    assert_eq!(code, 0, "{err}");
    assert!(out.starts_with("### 🔎 Next.js : 3 embarquée(s), 3 connectée(s), 1 route(s) API\n"), "{out}");
    assert!(
        out.contains("| `/compte` | 🌐 connectée | `cookies()` dépend de la requête (`app/compte/page.tsx:5`) |"),
        "{out}"
    );

    // Portage natif (B-101) : ce qu'il faut réécrire, fichier par fichier.
    let (code, out, err) = naflow("analyser apps/web --natif", &FakeHost::new(), &exemple);
    assert_eq!(code, 0, "{err}");
    assert!(out.starts_with("📱 Portage natif (@naflow/ui) : 3 route(s) embarquée(s)"), "{out}");
    assert!(out.contains("app/produits/ajouter.tsx\n  ↳ `useState` de React — ligne 3 → signal\n"), "{out}");

    // Routes attendues embarquées : succès si elles le sont, sinon échec après le rapport.
    let (code, _, err) =
        naflow("analyser apps/web --embarquee / --embarquee /produits/[id]", &FakeHost::new(), &exemple);
    assert_eq!(code, 0, "{err}");
    let (code, out, err) =
        naflow("analyser apps/web --json --embarquee /produits --embarquee /compte", &FakeHost::new(), &exemple);
    assert_eq!(code, 1);
    let rapport: serde_json::Value = serde_json::from_str(&out).expect("le rapport est écrit malgré l'échec");
    assert_eq!(rapport["summary"]["embarquee"], 3);
    assert!(err.contains("1 route(s) attendue(s) embarquée(s) ne le sont pas"), "{err}");
    assert!(err.contains("/compte : connectée (`cookies()` dépend de la requête — app/compte/page.tsx:5)"), "{err}");
    assert!(!err.contains("/produits :"), "{err}");

    // Pas un projet Next.js : erreur claire.
    let dir = temp("analyser");
    let (code, _, err) = naflow("analyser", &FakeHost::new(), &dir);
    assert_eq!(code, 1);
    assert!(err.contains("pas de dossier app/"), "{err}");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn naflow_init_ajoute_l_app_mobile_a_un_depot_next() {
    // Copie du projet de référence (sources seulement) : un vrai dépôt Next.js + NestJS.
    let dir = temp("init");
    let exemple = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/next-nest");
    fn copier(de: &Path, vers: &Path) {
        std::fs::create_dir_all(vers).unwrap();
        for entree in std::fs::read_dir(de).unwrap() {
            let entree = entree.unwrap();
            let nom = entree.file_name();
            if ["node_modules", ".next", "dist"].iter().any(|n| nom == *n) {
                continue;
            }
            if entree.path().is_dir() {
                copier(&entree.path(), &vers.join(&nom));
            } else {
                std::fs::copy(entree.path(), vers.join(&nom)).unwrap();
            }
        }
    }
    copier(&exemple, &dir);
    let host = FakeHost::new().page("https://boulangerie.example/", r#"<link rel="manifest" href="/m.json">"#).page(
        "https://boulangerie.example/m.json",
        r##"{"short_name": "Boulangerie", "background_color": "#F5E6D3"}"##,
    );
    let (code, out, err) = naflow("init https://boulangerie.example/ --id fr.boulangerie.app", &host, &dir);
    assert_eq!(code, 0, "{err}");
    assert!(out.contains("App mobile (coque web) créée dans mobile/"), "{out}");
    assert!(out.contains(".github/workflows/naflow-android.yml : un APK à chaque push"), "{out}");
    assert!(out.contains("Projet Next.js trouvé (apps/web)"), "{out}");
    assert!(out.contains("🌐 /compte") && out.contains("3 embarquée(s), 3 connectée(s)"), "{out}");
    assert!(out.contains("naflow analyser apps/web --natif"), "piste vers le portage natif : {out}");

    // L'app : nom pris sur le site, synchronisée, sans workflow inutile dans mobile/.
    let projet = crate::project::load(&dir.join("mobile")).unwrap();
    assert_eq!(projet.config.name(), "Boulangerie");
    assert_eq!(projet.config.web().unwrap().start_url().as_str(), "https://boulangerie.example/");
    assert!(!dir.join("mobile/.github").exists());
    assert_eq!(naflow("-C mobile sync --verifier", &FakeHost::new(), &dir).0, 0);
    let workflow = std::fs::read_to_string(dir.join(".github/workflows/naflow-android.yml")).unwrap();
    assert!(workflow.contains("project: mobile\n          next: apps/web\n"), "{workflow}");
    // Le code web n'a pas bougé.
    assert_eq!(
        std::fs::read_to_string(dir.join("apps/web/app/page.tsx")).unwrap(),
        std::fs::read_to_string(exemple.join("apps/web/app/page.tsx")).unwrap()
    );

    // Deuxième fois : refus clair, rien n'est touché.
    let (code, _, err) = naflow("init https://boulangerie.example/ --sans-site", &host, &dir);
    assert_eq!(code, 1);
    assert!(err.contains("mobile") && err.contains("existe déjà"), "{err}");
    std::fs::remove_dir_all(&dir).unwrap();

    // Hors d'un dépôt web : refus avant toute requête.
    let vide = temp("init-vide");
    let host = FakeHost::new().page("https://monsite.fr/", "<title>Ne pas lire</title>");
    let (code, _, err) = naflow("init https://monsite.fr", &host, &vide);
    assert_eq!(code, 1);
    assert!(err.contains("pas de package.json"), "{err}");
    assert!(host.fetched.borrow().is_empty(), "aucune requête");
    assert!(!vide.join("mobile").exists());
    std::fs::remove_dir_all(&vide).unwrap();
}

#[test]
fn check_avertit_si_le_pont_demande_des_permissions_sans_module() {
    // Copie de l'app d'essai de la coque web : elle ouvre permissions.request et déclare camera.
    let exemple = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/web-shell-essai");
    let dir = temp("check-permissions");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::copy(exemple.join("naflow.toml"), dir.join("naflow.toml")).unwrap();
    // L'exemple hérite de l'espace de travail : un Cargo.toml autonome suffit pour `check`.
    std::fs::write(dir.join("Cargo.toml"), "[package]\nname = \"essai\"\nversion = \"0.1.0\"\nedition = \"2021\"\n")
        .unwrap();
    let (code, out, err) = naflow("check", &FakeHost::new(), &dir);
    assert_eq!(code, 0, "{err}");
    assert!(!out.contains("permissions.request"), "camera déclarée : pas d'avertissement\n{out}");

    // Sans module à permission : avertissement (les demandes seraient refusées, not_declared).
    let toml = std::fs::read_to_string(dir.join("naflow.toml")).unwrap();
    let sans = toml.replace("camera = { raison = \"Essai de la demande de permission par le pont\" }\n", "");
    assert_ne!(sans, toml, "ligne camera trouvée");
    std::fs::write(dir.join("naflow.toml"), sans).unwrap();
    let (code, out, err) = naflow("check", &FakeHost::new(), &dir);
    assert_eq!(code, 0, "{err}");
    assert!(
        out.contains("⚠️  web.pont ouvre permissions.request, mais aucun module à permission")
            && out.contains("not_declared"),
        "{out}"
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn naflow_init_natif_reprend_les_routes_du_site() {
    let dir = temp("init-natif");
    let exemple = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/next-nest");
    fn copier(de: &Path, vers: &Path) {
        std::fs::create_dir_all(vers).unwrap();
        for entree in std::fs::read_dir(de).unwrap() {
            let entree = entree.unwrap();
            let nom = entree.file_name();
            if ["node_modules", ".next", "dist"].iter().any(|n| nom == *n) {
                continue;
            }
            if entree.path().is_dir() {
                copier(&entree.path(), &vers.join(&nom));
            } else {
                std::fs::copy(entree.path(), vers.join(&nom)).unwrap();
            }
        }
    }
    copier(&exemple, &dir);
    let (code, out, err) =
        naflow("init --natif --id fr.boulangerie.app --nom-affiche Boulangerie", &FakeHost::new(), &dir);
    assert_eq!(code, 0, "{err}");
    assert!(
        out.contains("App mobile native (TypeScript) créée dans mobile/ : 3 écran(s) repris du site (/, /produits, /produits/[id])"),
        "{out}"
    );
    assert!(out.contains("Restent sur le site : /api/sante, /commandes/[id], /compte, /contact"), "{out}");

    let mobile = dir.join("mobile");
    let mut ecrans: Vec<String> = Vec::new();
    fn lister(dossier: &Path, base: &Path, out: &mut Vec<String>) {
        for e in std::fs::read_dir(dossier).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() {
                lister(&p, base, out);
            } else {
                out.push(p.strip_prefix(base).unwrap().display().to_string().replace('\\', "/"));
            }
        }
    }
    lister(&mobile.join("app"), &mobile, &mut ecrans);
    ecrans.sort();
    assert_eq!(ecrans, ["app/layout.tsx", "app/page.tsx", "app/produits/[id]/page.tsx", "app/produits/page.tsx"]);
    assert!(!mobile.join("components").exists(), "l'exemple du modèle est retiré");
    let fiche = std::fs::read_to_string(mobile.join("app/produits/[id]/page.tsx")).unwrap();
    assert!(fiche.contains("depuis apps/web/app/produits/[id]/page.tsx"), "{fiche}");
    assert!(
        fiche.contains("//   - apps/web/app/produits/[id]/page.tsx:1 : `notFound` de `next/navigation`"),
        "{fiche}"
    );
    assert!(!fiche.contains("apps/web/app/layout.tsx"), "les réécritures du layout vont dans le layout");
    assert!(fiche.contains("// Conversion automatique impossible : notFound de next/navigation."), "{fiche}");
    // B-101c1 : la page d'accueil, faite de balises et de texte, est convertie.
    // B-101c5 et B-101c6 : /produits (process.env, @naflow/bridge) se convertit aussi.
    assert!(out.contains("2 écran(s) converti(s) automatiquement"), "{out}");
    let accueil = std::fs::read_to_string(mobile.join("app/page.tsx")).unwrap();
    assert!(
        accueil
            .starts_with("// Écran natif de « / », converti par `naflow init --natif` depuis apps/web/app/page.tsx.\n"),
        "{accueil}"
    );
    assert!(accueil.contains("import { Col, Text } from \"@naflow/ui\";"), "{accueil}");
    assert!(accueil.contains("<Text size={28} bold>Boulangerie de la Gare</Text>"), "{accueil}");
    let liste = std::fs::read_to_string(mobile.join("app/produits/page.tsx")).unwrap();
    assert!(liste.contains("converti par `naflow init --natif` depuis apps/web/app/produits/page.tsx"), "{liste}");
    assert!(liste.contains("import { Ajouter } from \"../../site/apps/web/app/produits/ajouter\";"), "{liste}");
    // Le bouton garde son import de @naflow/bridge : l'app le sert par @naflow/ui.
    let ajouter = std::fs::read_to_string(mobile.join("site/apps/web/app/produits/ajouter.tsx")).unwrap();
    assert!(ajouter.contains("import { haptics, isNaflow } from \"@naflow/bridge\";"), "{ajouter}");
    assert!(ajouter.contains("await haptics.impact(\"light\");"), "{ajouter}");
    assert!(mobile.join(".naflow/ui/bridge.ts").is_file());
    let tsconfig = std::fs::read_to_string(mobile.join("tsconfig.json")).unwrap();
    assert!(tsconfig.contains("\"@naflow/bridge\": [\"./.naflow/ui/bridge.ts\"]"), "{tsconfig}");
    let cadre = std::fs::read_to_string(mobile.join("app/layout.tsx")).unwrap();
    assert!(cadre.contains("//   - apps/web/app/layout.tsx:15 : balise HTML `<a>` ×4 → Link de next/link"), "{cadre}");
    assert!(cadre.contains("<Link href={\"/produits\"}>{\"produits\"}</Link>"), "{cadre}");
    assert!(!cadre.contains("[id]\"}>"), "pas de lien vers une route à paramètre");
    let entree = std::fs::read_to_string(mobile.join(".naflow/entry.tsx")).unwrap();
    assert!(entree.contains("{ path: \"/produits/[id]\", page: Page2 }"), "{entree}");

    // L'app est une vraie app TypeScript Naflow : configuration valide, Cargo.toml à jour.
    let projet = crate::project::load(&mobile).unwrap();
    assert_eq!(projet.config.name(), "Boulangerie");
    assert!(projet.config.web().is_none(), "pas de coque web");
    assert_eq!(naflow("-C mobile sync --verifier", &FakeHost::new(), &dir).0, 0);
    let workflow = std::fs::read_to_string(dir.join(".github/workflows/naflow-android.yml")).unwrap();
    assert!(workflow.contains("project: mobile\n          next: apps/web\n"), "{workflow}");
    std::fs::remove_dir_all(&dir).unwrap();

    // Sans app Next.js : refus clair.
    let vite = temp("init-natif-vite");
    std::fs::write(vite.join("package.json"), r#"{"dependencies": {"vite": "7"}}"#).unwrap();
    let (code, _, err) = naflow("init --natif", &FakeHost::new(), &vite);
    assert_eq!(code, 1);
    assert!(err.contains("aucune trouvée"), "{err}");
    std::fs::remove_dir_all(&vite).unwrap();
}

/// B-102 : un nom de dossier ou un import du dépôt analysé ne doit jamais sortir d'un
/// commentaire du code généré (saut de ligne permis dans un nom de fichier sous Linux).
#[cfg(unix)]
#[test]
fn naflow_init_natif_ne_laisse_pas_injecter_de_code() {
    let dir = temp("init-natif-injection");
    let piege = "x\nfoo();//\u{2028}bar();//";
    std::fs::write(dir.join("package.json"), r#"{"dependencies": {"next": "16"}}"#).unwrap();
    std::fs::create_dir_all(dir.join("app").join(piege)).unwrap();
    std::fs::write(
        dir.join("app/page.tsx"),
        "import x from \"next/a\\nfoo();//\";\nexport default function P() { return <p>{x}</p>; }\n",
    )
    .unwrap();
    std::fs::write(dir.join("app").join(piege).join("page.tsx"), "export default function P() { return null; }\n")
        .unwrap();
    let (code, _, err) = naflow("init --natif --id fr.exemple.app", &FakeHost::new(), &dir);
    assert_eq!(code, 0, "{err}");

    let app = dir.join("mobile/app");
    let accueil = std::fs::read_to_string(app.join("page.tsx")).unwrap();
    let piege_ecran = std::fs::read_to_string(app.join(piege).join("page.tsx")).unwrap();
    let cadre = std::fs::read_to_string(app.join("layout.tsx")).unwrap();
    assert!(accueil.contains("module `next/a\\u{a}foo();//`"), "{accueil}");
    for (nom, contenu) in [("accueil", &accueil), ("écran piégé", &piege_ecran), ("layout", &cadre)] {
        for ligne in contenu.lines() {
            let debut = ligne.trim_start();
            assert!(!debut.starts_with("foo()") && !debut.starts_with("bar()"), "{nom} : code injecté : {ligne:?}");
            if debut.starts_with("//") {
                assert!(
                    !ligne.chars().any(|c| c.is_control() || c == '\u{2028}' || c == '\u{2029}'),
                    "{nom} : fin de ligne dans un commentaire : {ligne:?}"
                );
            }
        }
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

/// B-105a : un attribut de comportement perdu par la conversion est signalé, dans l'écran
/// et dans le terminal ; `disabled` est gardé.
#[test]
fn naflow_init_natif_signale_les_comportements_perdus() {
    let dir = temp("init-natif-comportements");
    std::fs::write(dir.join("package.json"), r#"{"dependencies": {"next": "16"}}"#).unwrap();
    std::fs::create_dir_all(dir.join("app/contact")).unwrap();
    std::fs::write(dir.join("app/page.tsx"), "export default function P() { return <p>Accueil</p>; }\n").unwrap();
    std::fs::write(
        dir.join("app/contact/page.tsx"),
        "export default function C() {\n  return <form onSubmit={envoyer}><button type=\"submit\" disabled>Envoyer</button></form>;\n}\nfunction envoyer() {}\n",
    )
    .unwrap();
    let (code, out, err) = naflow("init --natif --id fr.exemple.app", &FakeHost::new(), &dir);
    assert_eq!(code, 0, "{err}");
    assert!(out.contains("2 écran(s) converti(s) automatiquement"), "{out}");
    assert!(
        out.contains("⚠️  /contact : comportements perdus (onSubmit, type) : à réécrire, voir l'en-tête de l'écran"),
        "{out}"
    );
    assert!(!out.contains("⚠️  / :"), "l'accueil ne perd rien : {out}");
    let contact = std::fs::read_to_string(dir.join("mobile/app/contact/page.tsx")).unwrap();
    assert!(
        contact.contains(
            "// ⚠️ Comportements perdus, à réécrire (l'écran ne fait plus ce que faisait la page) : onSubmit, type.\n"
        ),
        "{contact}"
    );
    assert!(!contact.contains("Attributs de style retirés"), "{contact}");
    assert!(contact.contains("<Button disabled>Envoyer</Button>"), "{contact}");
    std::fs::remove_dir_all(&dir).unwrap();
}

/// B-101c3 : les fichiers du site importés par un écran converti sont repris dans
/// `mobile/site/`, convertis, avec un en-tête qui dit d'où ils viennent.
#[test]
fn naflow_init_natif_reprend_les_fichiers_importes() {
    let dir = temp("init-natif-fichiers");
    std::fs::write(dir.join("package.json"), r#"{"dependencies": {"next": "16"}}"#).unwrap();
    for (chemin, contenu) in [
        ("app/page.tsx", "import { Titre } from \"@/components/titre\";\nexport default function P() { return <main><Titre /></main>; }\n"),
        ("app/a-propos/page.tsx", "import { Titre } from \"../../components/titre\";\nexport default function A() { return <main><Titre /><p>Nous</p></main>; }\n"),
        ("components/titre.tsx", "export function Titre() { return <h1 className=\"t\">Boulangerie</h1>; }\n"),
    ] {
        std::fs::create_dir_all(dir.join(chemin).parent().unwrap()).unwrap();
        std::fs::write(dir.join(chemin), contenu).unwrap();
    }
    let (code, out, err) = naflow("init --natif --id fr.exemple.app", &FakeHost::new(), &dir);
    assert_eq!(code, 0, "{err}");
    assert!(out.contains("2 écran(s) converti(s) automatiquement"), "{out}");
    let mobile = dir.join("mobile");
    let titre = std::fs::read_to_string(mobile.join("site/components/titre.tsx")).unwrap();
    assert!(
        titre.starts_with(
            "// Repris du site (components/titre.tsx) par `naflow init --natif`, importé par un écran converti.\n"
        ),
        "{titre}"
    );
    assert!(titre.contains("export function Titre() { return <Text size={28} bold>Boulangerie</Text>; }"), "{titre}");
    let accueil = std::fs::read_to_string(mobile.join("app/page.tsx")).unwrap();
    assert!(accueil.contains("import { Titre } from \"../site/components/titre\";"), "{accueil}");
    let a_propos = std::fs::read_to_string(mobile.join("app/a-propos/page.tsx")).unwrap();
    assert!(a_propos.contains("import { Titre } from \"../../site/components/titre\";"), "{a_propos}");
    std::fs::remove_dir_all(&dir).unwrap();
}

/// B-106d1 : `fetch` est gardé par la conversion, et `init --natif` déclare dans
/// `mobile/naflow.toml` les hôtes trouvés ; l'app générée les installe au démarrage.
#[test]
fn naflow_init_natif_declare_les_hotes_de_fetch() {
    let dir = temp("init-natif-fetch");
    std::fs::write(dir.join("package.json"), r#"{"dependencies": {"next": "16"}}"#).unwrap();
    for (chemin, contenu) in [
        (
            "app/page.tsx",
            "\"use client\";\nimport { useEffect, useState } from \"react\";\nexport default function P() {\n  const [n, setN] = useState(0);\n  useEffect(() => {\n    fetch(\"https://api.boulangerie.fr/compteur\").then((r) => r.json()).then((v) => setN(v.n));\n  }, []);\n  return <p>{n}</p>;\n}\n",
        ),
        (
            "app/stock/page.tsx",
            "const API = \"https://x\";\nexport default function S() {\n  fetch(`${API}/stock`);\n  fetch(\"http://vieux.boulangerie.fr/stock\");\n  return <p>Stock</p>;\n}\n",
        ),
    ] {
        std::fs::create_dir_all(dir.join(chemin).parent().unwrap()).unwrap();
        std::fs::write(dir.join(chemin), contenu).unwrap();
    }
    let (code, out, err) = naflow("init --natif --id fr.exemple.app", &FakeHost::new(), &dir);
    assert_eq!(code, 0, "{err}");
    assert!(out.contains("🌐 fetch : hôtes déclarés dans mobile/naflow.toml (api.boulangerie.fr)"), "{out}");
    assert!(
        out.contains("/stock : fetch en http:// vers vieux.boulangerie.fr (refusé en publication : passe en https)"),
        "{out}"
    );
    assert!(out.contains("/stock : adresse de fetch construite à l'exécution ou relative au site"), "{out}");
    let config = std::fs::read_to_string(dir.join("mobile/naflow.toml")).unwrap();
    assert!(config.contains("fetch = { hotes = [\"api.boulangerie.fr\"] }"), "{config}");
    let lib = std::fs::read_to_string(dir.join("mobile/.naflow/lib.rs")).unwrap();
    assert!(lib.contains("Policy::new(&[\"api.boulangerie.fr\".to_string()], cfg!(debug_assertions))"), "{lib}");
    let accueil = std::fs::read_to_string(dir.join("mobile/app/page.tsx")).unwrap();
    assert!(accueil.contains("fetch(\"https://api.boulangerie.fr/compteur\")"), "{accueil}");
    // naflow.toml est valide ; le fetch en http:// gardé par la conversion est refusé (B-106d2).
    let (code, out, err) = naflow("-C mobile check", &FakeHost::new(), &dir);
    assert!(out.contains("✅ naflow.toml valide"), "{out}");
    assert_eq!(code, 1, "{out}");
    assert!(err.contains("app/stock/page.tsx:8 : « http://vieux.boulangerie.fr » est refusé"), "{err}");
    assert!(!err.contains("api.boulangerie.fr"), "hôte déclaré : {err}");
    std::fs::remove_dir_all(&dir).unwrap();
}

/// B-101c5 : `init --natif` remplace `process.env.NEXT_PUBLIC_*` par les valeurs du build de
/// production du site, déclare l'hôte de l'API qu'elles donnent, et ne reprend jamais une
/// variable du serveur.
#[test]
fn naflow_init_natif_reprend_les_variables_next_public() {
    let dir = temp("init-natif-env");
    std::fs::write(dir.join("package.json"), r#"{"dependencies": {"next": "16"}}"#).unwrap();
    for (chemin, contenu) in [
        (".env.production", "NEXT_PUBLIC_API_URL=https://api.boulangerie.fr\n"),
        (".env.local", "SECRET_STRIPE=sk_live_jamais\nNEXT_PUBLIC_NOM=Boulangerie de la Gare\n"),
        ("lib/api.ts", "export const API_URL = process.env.NEXT_PUBLIC_API_URL ?? \"http://localhost:4000\";\n"),
        (
            "app/page.tsx",
            "\"use client\";\nimport { useEffect, useState } from \"react\";\nimport { API_URL } from \"../lib/api\";\nexport default function P() {\n  const [prix, setPrix] = useState(\"…\");\n  useEffect(() => {\n    fetch(`${API_URL}/prix`).then((r) => r.text()).then((t) => setPrix(t));\n  }, []);\n  return <p>{process.env.NEXT_PUBLIC_NOM} {process.env.NEXT_PUBLIC_PROMO} {prix}</p>;\n}\n",
        ),
    ] {
        std::fs::create_dir_all(dir.join(chemin).parent().unwrap()).unwrap();
        std::fs::write(dir.join(chemin), contenu).unwrap();
    }
    let (code, out, err) = naflow("init --natif --id fr.exemple.app", &FakeHost::new(), &dir);
    assert_eq!(code, 0, "{err}");
    assert!(out.contains("🌐 fetch : hôtes déclarés dans mobile/naflow.toml (api.boulangerie.fr)"), "{out}");
    assert!(out.contains("/ : NEXT_PUBLIC_PROMO n'est définie dans aucun fichier .env du site"), "{out}");
    let accueil = std::fs::read_to_string(dir.join("mobile/app/page.tsx")).unwrap();
    assert!(accueil.contains("{publicEnv.NEXT_PUBLIC_NOM} {publicEnv.NEXT_PUBLIC_PROMO}"), "{accueil}");
    assert!(
        accueil.contains("// Variables process.env lues dans public-env.ts (valeurs du build de production du site) : NEXT_PUBLIC_NOM, NEXT_PUBLIC_PROMO (définie dans aucun fichier : undefined)."),
        "{accueil}"
    );
    let lib = std::fs::read_to_string(dir.join("mobile/site/lib/api.ts")).unwrap();
    assert!(lib.contains("publicEnv.NEXT_PUBLIC_API_URL ?? \"http://localhost:4000\""), "{lib}");
    let env = std::fs::read_to_string(dir.join("mobile/public-env.ts")).unwrap();
    assert!(
        env.contains("  NEXT_PUBLIC_API_URL: \"https://api.boulangerie.fr\",\n  NEXT_PUBLIC_NOM: \"Boulangerie de la Gare\",\n  NEXT_PUBLIC_PROMO: undefined,\n"),
        "{env}"
    );
    // Aucune variable du serveur dans l'app générée.
    fn fichiers(dir: &Path, out: &mut Vec<PathBuf>) {
        for e in std::fs::read_dir(dir).unwrap().flatten() {
            if e.file_type().unwrap().is_dir() {
                fichiers(&e.path(), out)
            } else {
                out.push(e.path())
            }
        }
    }
    let mut tous = Vec::new();
    fichiers(&dir.join("mobile"), &mut tous);
    for f in tous {
        let texte = String::from_utf8_lossy(&std::fs::read(&f).unwrap()).into_owned();
        assert!(!texte.contains("sk_live") && !texte.contains("SECRET_STRIPE"), "{}", f.display());
    }
    let (code, out, err) = naflow("-C mobile check", &FakeHost::new(), &dir);
    assert_eq!(code, 0, "{out}{err}");
    assert!(out.contains("1 adresse(s) construite(s) à l'exécution"), "{out}");
    std::fs::remove_dir_all(&dir).unwrap();
}

/// B-106d1b : une IP ou une adresse mal formée dans un `fetch` ne fait plus échouer
/// `init --natif` ; l'hôte est écarté, signalé dans le terminal et en tête de l'écran, et
/// les hôtes valides sont déclarés.
#[test]
fn naflow_init_natif_ecarte_les_hotes_non_declarables() {
    let dir = temp("init-natif-fetch-ip");
    std::fs::write(dir.join("package.json"), r#"{"dependencies": {"next": "16"}}"#).unwrap();
    std::fs::create_dir_all(dir.join("app")).unwrap();
    std::fs::write(
        dir.join("app/page.tsx"),
        "\"use client\";\nimport { useEffect, useState } from \"react\";\nexport default function P() {\n  const [p, setP] = useState(\"\");\n  useEffect(() => {\n    fetch(\"https://api.boulangerie.fr/prix\").then((r) => r.text()).then((v) => setP(v));\n    fetch(\"https://192.168.1.10/x\");\n    fetch(\"https://ÉVIL.exemple.fr\\\"]\\nmalin = true\\n#/x\");\n    fetch(\"https://intranet/x\");\n  }, []);\n  return <p>{p}</p>;\n}\n",
    )
    .unwrap();
    let (code, out, err) = naflow("init --natif --id fr.exemple.app", &FakeHost::new(), &dir);
    assert_eq!(code, 0, "{err}");
    assert!(out.contains("🌐 fetch : hôtes déclarés dans mobile/naflow.toml (api.boulangerie.fr)"), "{out}");
    assert!(
        out.contains("fetch vers « 192.168.1.10 », hôte non déclarable, refusé à l'exécution (une adresse IP"),
        "{out}"
    );
    assert!(out.contains("fetch vers « intranet », hôte non déclarable, refusé"), "{out}");
    assert!(out.contains("fetch vers « ÉVIL.exemple.fr\"]"), "{out}");
    assert!(!out.contains("malin = true\n"), "une fin de ligne de l'adresse n'atteint pas le terminal : {out}");
    let config = std::fs::read_to_string(dir.join("mobile/naflow.toml")).unwrap();
    assert!(config.contains("fetch = { hotes = [\"api.boulangerie.fr\"] }"), "{config}");
    assert!(!config.contains("malin"), "{config}");
    let accueil = std::fs::read_to_string(dir.join("mobile/app/page.tsx")).unwrap();
    let tete = accueil.split("\n\n").next().unwrap();
    assert!(tete.contains("// ⚠️ fetch vers des hôtes non déclarables, donc refusés à l'exécution : "), "{accueil}");
    assert!(tete.contains("192.168.1.10 (une adresse IP"), "{accueil}");
    assert!(tete.lines().all(|l| l.starts_with("//")), "l'en-tête reste un commentaire : {tete}");
    assert!(dir.join(".github/workflows").is_dir());
    assert!(!dir.join(init::MOBILE_STAGING_DIR).exists());
    // Les hôtes écartés restent dans le code : `naflow check` les refuse (B-106d2).
    let (code, out, err) = naflow("-C mobile check", &FakeHost::new(), &dir);
    assert!(out.contains("✅ naflow.toml valide"), "{out}");
    assert_eq!(code, 1, "{out}");
    assert!(err.contains("app/page.tsx:11 : hôte « 192.168.1.10 » non déclarable"), "{err}");
    assert!(err.contains("app/page.tsx:13 : hôte « intranet » non déclarable (nom de domaine invalide"), "{err}");
    assert!(!err.contains("malin = true\n"), "{err}");
    std::fs::remove_dir_all(&dir).unwrap();
}

/// B-106d1b : une erreur en cours d'écriture ne laisse aucun fichier : le dossier préparé
/// est effacé et la cible n'est pas créée ; un reste d'une commande interrompue est remplacé.
#[test]
fn init_natif_ecrit_tout_ou_rien() {
    let dir = temp("init-natif-atomique");
    let (staging, mobile) = (dir.join(init::MOBILE_STAGING_DIR), dir.join("mobile"));
    let e = crate::staged(&staging, &mobile, |p| {
        std::fs::create_dir_all(p.join("app")).unwrap();
        std::fs::write(p.join("app/page.tsx"), "x").unwrap();
        Err(CliError::new("échec forcé"))
    })
    .unwrap_err()
    .to_string();
    assert!(e.contains("échec forcé") && e.contains("rien n'a été écrit"), "{e}");
    assert!(!mobile.exists() && !staging.exists());
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0, "aucun fichier partiel");

    std::fs::create_dir_all(staging.join("vieux")).unwrap();
    crate::staged(&staging, &mobile, |p| {
        std::fs::create_dir_all(p).unwrap();
        std::fs::write(p.join("naflow.toml"), "ok").unwrap();
        Ok(())
    })
    .unwrap();
    assert!(mobile.join("naflow.toml").is_file() && !mobile.join("vieux").exists() && !staging.exists());
    std::fs::remove_dir_all(&dir).unwrap();
}

/// B-103 : un dépôt dont le dossier porte un mot réservé de Java (`class`) ; avant, `naflow
/// init --natif` s'arrêtait sur « com.example.class contient un mot réservé de Java ».
#[test]
fn naflow_init_natif_dans_un_dossier_au_nom_reserve() {
    let parent = temp("init-reserve");
    let dir = parent.join("class");
    std::fs::create_dir_all(dir.join("app")).unwrap();
    std::fs::write(dir.join("package.json"), r#"{"dependencies": {"next": "16"}}"#).unwrap();
    std::fs::write(dir.join("app/page.tsx"), "export default function P() { return <p>ok</p>; }\n").unwrap();
    let (code, out, err) = naflow("init --natif", &FakeHost::new(), &dir);
    assert_eq!(code, 0, "{err}");
    assert!(out.contains("Identifiant provisoire « com.example.classapp »"), "{out}");
    assert_eq!(naflow("-C mobile check", &FakeHost::new(), &dir).0, 0, "naflow.toml valide");
    std::fs::remove_dir_all(&parent).unwrap();
}
