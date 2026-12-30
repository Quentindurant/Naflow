use super::*;

const COMPLET: &str = r##"
[app]
nom = "Mon App"
identifiant = "fr.exemple.monapp"
version = "1.2.3"
icone = "assets/icone.png"
couleur = "#4F46E5"
orientation = "portrait"

[ecran_de_lancement]
image = "assets/logo.png"
fond = "#FFFFFF"

[modules]
camera = { raison = "Scanner les tickets de caisse" }
location = { raison = "Trouver le magasin le plus proche" }
haptics = true
secure_store = true
contacts = false

[liens]
schema = "monapp"
domaines = ["monapp.exemple.fr", "*.exemple.fr"]

[android]
sdk_min = 28
"##;

fn erreurs(toml: &str) -> Errors {
    AppConfig::from_toml(toml).expect_err("la configuration aurait dû être refusée")
}

fn app(extra: &str) -> String {
    format!("[app]\nnom = \"App\"\nidentifiant = \"fr.exemple.app\"\nversion = \"1.0.0\"\n{extra}")
}

#[test]
fn configuration_complete_lue_et_validee() {
    let c = AppConfig::from_toml(COMPLET).unwrap();
    assert_eq!(c.name(), "Mon App");
    assert_eq!(c.id(), "fr.exemple.monapp");
    assert_eq!(c.version().to_string(), "1.2.3");
    assert_eq!(c.version().android_version_code(), 1 << 24 | 1 << 16 | 2 << 8 | 3);
    assert_eq!(c.icon(), Some("assets/icone.png"));
    assert_eq!(c.color().unwrap().to_hex(), "#4F46E5FF");
    assert_eq!(c.orientation(), Orientation::Portrait);
    assert_eq!(c.splash().unwrap().background.unwrap().to_hex(), "#FFFFFFFF");
    assert_eq!(c.launch_background().unwrap().to_argb(), 0xFFFF_FFFF);
    assert!(c.has_module(Module::Camera));
    assert!(c.has_module(Module::Haptics));
    assert!(!c.has_module(Module::Contacts), "contacts = false désactive le module");
    assert_eq!(c.links().scheme.as_deref(), Some("monapp"));
    assert_eq!(c.android().min_sdk, 28);
    assert_eq!(c.android().target_sdk, 34);
    assert!(c.web().is_none());
}

#[test]
fn noms_de_champs_en_anglais_acceptes() {
    let c = AppConfig::from_toml(
        r##"
        [app]
        name = "My App"
        id = "com.example.myapp"
        version = "0.1.0"
        color = "#000000"
        orientation = "landscape"
        [splash]
        background = "#112233"
        [modules]
        microphone = { reason = "Record voice notes" }
        [links]
        scheme = "myapp"
        domains = ["myapp.example.com"]
        "##,
    )
    .unwrap();
    assert_eq!(c.name(), "My App");
    assert_eq!(c.orientation(), Orientation::Landscape);
    assert_eq!(c.modules()[&Module::Microphone].reason.as_deref(), Some("Record voice notes"));
}

#[test]
fn permissions_android_minimales() {
    let c = AppConfig::from_toml(COMPLET).unwrap();
    let perms: Vec<_> = c.android_permissions().into_iter().collect();
    assert_eq!(
        perms,
        [
            "android.permission.ACCESS_COARSE_LOCATION",
            "android.permission.ACCESS_FINE_LOCATION",
            "android.permission.CAMERA",
            "android.permission.VIBRATE",
        ]
    );
    // Sans module, aucune permission.
    let vide = AppConfig::from_toml(&app("")).unwrap();
    assert!(vide.android_permissions().is_empty());
}

#[test]
fn modules_sans_permission() {
    // Écran allumé : drapeau de la fenêtre, pas de `WAKE_LOCK` ; presse-papiers et liens :
    // rien à déclarer.
    let c = AppConfig::from_toml(&app("[modules]\nkeep_awake = true\nclipboard = true\nlinking = true\n")).unwrap();
    assert!(c.android_permissions().is_empty(), "{:?}", c.android_permissions());
    assert!(Module::KeepAwake.android_permissions().is_empty());
}

#[test]
fn metadonnees_cargo_apk() {
    let c = AppConfig::from_toml(COMPLET).unwrap();
    let meta = c.cargo_apk_metadata();
    let parsed: toml::Table = toml::from_str(&meta).expect("TOML généré invalide");
    let android = &parsed["package"]["metadata"]["android"];
    assert_eq!(android["package"].as_str(), Some("fr.exemple.monapp"));
    assert_eq!(android["sdk"]["min_sdk_version"].as_integer(), Some(28));
    assert_eq!(android["sdk"]["target_sdk_version"].as_integer(), Some(34));
    assert_eq!(android["uses_permission"].as_array().unwrap().len(), 4);
    // cargo-apk refuse version_code / version_name dans le TOML.
    assert!(android.get("version_code").is_none() && android.get("version_name").is_none());
    let application = &android["application"];
    assert_eq!(application["label"].as_str(), Some("Mon App"));
    assert_eq!(application["uses_cleartext_traffic"].as_bool(), Some(false));
    let activity = &application["activity"];
    assert_eq!(activity["orientation"].as_str(), Some("portrait"));
    let filters = activity["intent_filter"].as_array().unwrap();
    assert_eq!(filters.len(), 2, "un filtre pour le schéma, un pour les domaines");
    assert_eq!(filters[0]["data"][0]["scheme"].as_str(), Some("monapp"));
    assert_eq!(filters[1]["data"][1]["host"].as_str(), Some("*.exemple.fr"));
}

#[test]
fn icone_de_l_app_dans_les_metadonnees_android() {
    // Avec `icone` : ressource @mipmap/ic_launcher, dans le dossier généré par la CLI.
    let c = AppConfig::from_toml(COMPLET).unwrap();
    let parsed: toml::Table = toml::from_str(&c.cargo_apk_metadata()).unwrap();
    let android = &parsed["package"]["metadata"]["android"];
    assert_eq!(android["resources"].as_str(), Some(ANDROID_RES_DIR));
    assert_eq!(android["application"]["icon"].as_str(), Some("@mipmap/ic_launcher"));
    // Sans icône : ni ressources ni icône (l'icône par défaut d'Android).
    let parsed: toml::Table = toml::from_str(&AppConfig::from_toml(&app("")).unwrap().cargo_apk_metadata()).unwrap();
    let android = &parsed["package"]["metadata"]["android"];
    assert!(android.get("resources").is_none() && android["application"].get("icon").is_none());
}

#[test]
fn icone_adaptative_lue_et_validee() {
    let c = AppConfig::from_toml(&app("icone_adaptative = \"assets/masque.png\"\nfond_icone = \"#1E3A5F\"\n")).unwrap();
    let a = c.adaptive_icon().unwrap();
    assert_eq!(a.foreground, "assets/masque.png");
    assert_eq!(a.background, Color { r: 0x1E, g: 0x3A, b: 0x5F, a: 255 });
    assert!(c.has_icon() && c.icon().is_none());
    // Seule, elle suffit à déclarer les ressources et l'icône.
    let parsed: toml::Table = toml::from_str(&c.cargo_apk_metadata()).unwrap();
    let android = &parsed["package"]["metadata"]["android"];
    assert_eq!(android["resources"].as_str(), Some(ANDROID_RES_DIR));
    assert_eq!(android["application"]["icon"].as_str(), Some("@mipmap/ic_launcher"));
    // Fond blanc par défaut ; alias anglais.
    let c = AppConfig::from_toml(&app("adaptive_icon = \"assets/masque.png\"\n")).unwrap();
    assert_eq!(c.adaptive_icon().unwrap().background, Color { r: 255, g: 255, b: 255, a: 255 });
}

#[test]
fn icone_adaptative_refusee() {
    assert!(erreurs(&app("icone_adaptative = \"../masque.png\"\n")).concerns("app.icone_adaptative"));
    assert!(erreurs(&app("icone_adaptative = \"assets/m.png\"\nfond_icone = \"bleu\"\n")).concerns("app.fond_icone"));
    let e = erreurs(&app("fond_icone = \"#FFFFFF\"\n"));
    assert!(e.concerns("app.fond_icone"), "fond sans icône adaptative");
    // Seule, sous Android 8 : refusée ; avec l'icône classique en plus : acceptée.
    let bas = "icone_adaptative = \"assets/m.png\"\n[android]\nsdk_min = 24\n";
    assert!(erreurs(&app(bas)).concerns("app.icone_adaptative"));
    AppConfig::from_toml(&app(&format!("icone = \"assets/i.png\"\n{bas}"))).unwrap();
}

#[test]
fn info_plist_ios() {
    let c = AppConfig::from_toml(COMPLET).unwrap();
    let plist = c.ios_info_plist();
    assert!(plist.starts_with("<?xml"));
    assert!(plist.contains("<key>CFBundleIdentifier</key><string>fr.exemple.monapp</string>"));
    assert!(plist.contains("<key>CFBundleShortVersionString</key><string>1.2.3</string>"));
    assert!(plist.contains("<key>NSCameraUsageDescription</key><string>Scanner les tickets de caisse</string>"));
    assert!(plist.contains("NSLocationWhenInUseUsageDescription"));
    assert!(plist.contains("<string>monapp</string>"));
    assert!(plist.contains("<array><string>UIInterfaceOrientationPortrait</string></array>"));
    assert!(!plist.contains("NSContactsUsageDescription"));
}

#[test]
fn texte_echappe_dans_le_plist() {
    let c = AppConfig::from_toml(&app("[modules]\ncamera = { raison = \"Photos <b>&</b> \\\"scans\\\"\" }\n")).unwrap();
    let plist = c.ios_info_plist();
    assert!(plist.contains("Photos &lt;b&gt;&amp;&lt;/b&gt; &quot;scans&quot;"));
}

#[test]
fn identifiants_invalides() {
    for id in [
        "monapp",
        "fr.exemple.mon-app",
        "fr.exemple.mon_app",
        "fr.exemple.1app",
        "fr..app",
        "fr.exemple.class",
        "fr.exemple.mon app",
        "fr.exemple.appé",
    ] {
        let e = erreurs(&format!("[app]\nnom = \"A\"\nidentifiant = \"{id}\"\nversion = \"1.0.0\"\n"));
        assert!(e.concerns("app.identifiant"), "{id} aurait dû être refusé : {e}");
    }
}

#[test]
fn versions_invalides() {
    for v in ["1.0", "1.0.0.0", "v1.0.0", "1.0.0-beta", "256.0.0", "1..0", ""] {
        let e = erreurs(&format!("[app]\nnom = \"A\"\nidentifiant = \"fr.a.b\"\nversion = \"{v}\"\n"));
        assert!(e.concerns("app.version"), "{v} aurait dû être refusée");
    }
}

#[test]
fn toutes_les_erreurs_signalees_en_une_fois() {
    let e = erreurs(
        r##"
        [app]
        nom = ""
        identifiant = "monapp"
        version = "1"
        couleur = "bleu"
        orientation = "diagonale"
        "##,
    );
    for champ in ["app.nom", "app.identifiant", "app.version", "app.couleur", "app.orientation"] {
        assert!(e.concerns(champ), "erreur manquante sur {champ} : {e}");
    }
    let texte = e.to_string();
    assert!(texte.starts_with("naflow.toml contient 5 erreurs :"), "{texte}");
}

#[test]
fn modules_inconnus_avec_suggestion() {
    let e = erreurs(&app("[modules]\ncamra = { raison = \"x\" }\n"));
    let msg = &e.0[0].message;
    assert_eq!(e.0[0].field, "modules.camra");
    assert!(msg.contains("« camera »"), "{msg}");
}

#[test]
fn raison_obligatoire_pour_les_modules_sensibles() {
    for module in ["camera", "location", "microphone", "contacts", "calendar", "media_library"] {
        let e = erreurs(&app(&format!("[modules]\n{module} = true\n")));
        assert!(e.concerns(&format!("modules.{module}")), "{module} sans raison accepté");
    }
    let e = erreurs(&app("[modules]\ncamera = { raison = \"  \" }\n"));
    assert!(e.0[0].message.contains("vide"));
    assert!(AppConfig::from_toml(&app("[modules]\nclipboard = true\nnotifications = true\n")).is_ok());
}

#[test]
fn champs_inconnus_refuses() {
    let e = erreurs(&app("icon_typo = \"x.png\"\n"));
    assert_eq!(e.0[0].field, "naflow.toml, ligne 5");
    assert!(
        e.0[0].message.starts_with("champ inconnu « icon_typo » (champs possibles : name, nom"),
        "{}",
        e.0[0].message
    );
    let manquant = erreurs("[app]\nnom = \"A\"\n");
    assert_eq!(manquant.0[0].message, "champ obligatoire manquant : « identifiant »");
    let syntaxe = erreurs("[app\nnom = 1");
    assert!(syntaxe.0[0].field.starts_with("naflow.toml"));
}

#[test]
fn chemins_hors_du_projet_refuses() {
    for p in [
        "/etc/passwd.png",
        "../icone.png",
        "assets/../../icone.png",
        "C:\\icone.png",
        "assets/icone.jpg",
        "https://cdn/icone.png",
    ] {
        let e = erreurs(&app(&format!("icone = '{p}'\n")));
        assert!(e.concerns("app.icone"), "{p} aurait dû être refusé");
    }
}

#[test]
fn schemas_et_domaines() {
    for s in ["https", "javascript", "Mon-App", "1app", "mon app"] {
        assert!(erreurs(&app(&format!("[liens]\nschema = \"{s}\"\n"))).concerns("liens.schema"), "{s}");
    }
    for d in ["https://exemple.fr", "exemple", "-x.fr", "EXEMPLE.FR", "a..fr"] {
        assert!(erreurs(&app(&format!("[liens]\ndomaines = [\"{d}\"]\n"))).concerns("liens.domaines"), "{d}");
    }
    assert!(erreurs(&app("[liens]\ndomaines = [\"a.fr\", \"a.fr\"]\n")).concerns("liens.domaines"));
}

#[test]
fn secrets_refuses_ou_qu_ils_soient() {
    // Champ dont le nom annonce un secret (même inconnu par ailleurs).
    let e = erreurs(&app("api_key = \"abc\"\n"));
    assert_eq!(e.0[0].field, "app.api_key");
    assert!(e.0[0].message.contains("secure_store"));
    // Valeurs qui ressemblent à des secrets connus, dans n'importe quel champ.
    for secret in [
        "ghp_0123456789abcdefghijABCDEFGHIJ012345",
        "github_pat_11AAAAAAA0123456789_abcdefghijklmnop",
        "sk_live_0123456789abcdef",
        "AKIAIOSFODNN7EXAMPLE",
        "AIzaSyA-0123456789abcdefghijklmnopqrstu",
        "-----BEGIN RSA PRIVATE KEY-----\nMIIE...",
    ] {
        let toml = app(&format!("[modules]\ncamera = {{ raison = '''{secret}''' }}\n"));
        let e = erreurs(&toml);
        assert!(e.concerns("modules.camera.raison"), "{secret} non détecté : {e}");
    }
}

#[test]
fn coque_web() {
    let c = AppConfig::from_toml(&app("[web]\nurl = \"https://monsite.fr/app/\"\nperimetre = \"/\"\n")).unwrap();
    assert_eq!(c.web().unwrap().scope().as_str(), "https://monsite.fr/");
    assert!(c.android_permissions().contains("android.permission.INTERNET"));
    assert!(!c.uses_cleartext_traffic());

    // http:// public : refusé (règle de naflow-web).
    let e = erreurs(&app("[web]\nurl = \"http://monsite.fr/\"\n"));
    assert!(e.concerns("web"), "{e}");
    // http:// local (développement) : accepté, et seul cas où le trafic clair est permis.
    let dev = AppConfig::from_toml(&app("[web]\nurl = \"http://10.0.2.2:3000/\"\n")).unwrap();
    assert!(dev.uses_cleartext_traffic());
    let meta: toml::Table = toml::from_str(&dev.cargo_apk_metadata()).unwrap();
    assert_eq!(meta["package"]["metadata"]["android"]["application"]["uses_cleartext_traffic"].as_bool(), Some(true));
}

#[test]
fn reglages_android_bornes() {
    assert!(erreurs(&app("[android]\nsdk_min = 19\n")).concerns("android.sdk_min"));
    assert!(erreurs(&app("[android]\nsdk_cible = 20\n")).concerns("android.sdk_cible"));
    assert!(erreurs(&app("[android]\nsdk_min = 30\nsdk_cible = 29\n")).concerns("android.sdk_cible"));
}

#[test]
fn fichier_illisible_ou_trop_gros() {
    let e = AppConfig::load("/chemin/qui/n/existe/pas/naflow.toml").unwrap_err();
    assert!(e.0[0].message.contains("illisible"));
    let dir = std::env::temp_dir().join(format!("naflow-config-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let gros = dir.join("naflow.toml");
    std::fs::write(&gros, "#".repeat(MAX_FILE_SIZE as usize + 1)).unwrap();
    assert!(AppConfig::load(&gros).unwrap_err().0[0].message.contains("trop gros"));
    std::fs::remove_dir_all(&dir).ok();
}

/// La démo a son `naflow.toml` : sa configuration Android générée doit correspondre à
/// ce que son `Cargo.toml` déclare (pas de dérive entre les deux).
#[test]
fn naflow_toml_de_la_demo_coherent_avec_son_cargo_toml() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/demo");
    let config = AppConfig::load(root.join("naflow.toml")).unwrap_or_else(|e| panic!("{e}"));
    let cargo: toml::Table = toml::from_str(&std::fs::read_to_string(root.join("Cargo.toml")).unwrap()).unwrap();
    let generated: toml::Table = toml::from_str(&config.cargo_apk_metadata()).unwrap();
    assert_eq!(
        cargo["package"]["version"].as_table().and_then(|t| t.get("workspace")).and_then(|v| v.as_bool()),
        Some(true)
    );
    // Toutes les valeurs générées doivent figurer à l'identique dans Cargo.toml.
    fn subset(path: &str, generated: &toml::Value, actual: Option<&toml::Value>) {
        let actual = actual.unwrap_or_else(|| panic!("{path} manque dans examples/demo/Cargo.toml"));
        match generated {
            toml::Value::Table(t) => {
                for (k, v) in t {
                    subset(&format!("{path}.{k}"), v, actual.get(k));
                }
            }
            other => assert_eq!(other, actual, "{path} diffère entre naflow.toml et Cargo.toml"),
        }
    }
    subset(
        "package.metadata.android",
        &generated["package"]["metadata"]["android"],
        cargo["package"].get("metadata").and_then(|m| m.get("android")),
    );
    // Et la version de naflow.toml est celle du workspace.
    let workspace: toml::Table =
        toml::from_str(&std::fs::read_to_string(root.join("../../Cargo.toml")).unwrap()).unwrap();
    assert_eq!(
        workspace["workspace"]["package"]["version"].as_str(),
        Some(config.version().to_string().as_str()),
        "la version de examples/demo/naflow.toml doit suivre celle du workspace"
    );
}

#[test]
fn architectures_android() {
    // Par défaut : ARM 64 bits seulement.
    let c = AppConfig::from_toml(&app("")).unwrap();
    assert_eq!(c.android().abis, vec![AndroidAbi::Arm64]);
    let meta: toml::Table = toml::from_str(&c.cargo_apk_metadata()).unwrap();
    assert_eq!(
        meta["package"]["metadata"]["android"]["build_targets"],
        toml::Value::Array(vec!["aarch64-linux-android".into()])
    );

    // Noms courts, noms Android ou cibles Rust.
    let c = AppConfig::from_toml(&app(
        "[android]\narchitectures = [\"arm64-v8a\", \"x86_64\", \"armv7-linux-androideabi\"]",
    ))
    .unwrap();
    assert_eq!(c.android().abis, vec![AndroidAbi::Arm64, AndroidAbi::X86_64, AndroidAbi::Armv7]);
    assert!(c.cargo_apk_metadata().contains("\"x86_64-linux-android\""));

    let e = erreurs(&app("[android]\narchitectures = [\"arm64\", \"mips\", \"arm64\"]"));
    assert!(e.concerns("android.architectures"));
    assert_eq!(e.0.len(), 2, "{e}");
    assert!(erreurs(&app("[android]\narchitectures = []")).concerns("android.architectures"));
}

#[test]
fn noms_des_architectures() {
    for abi in AndroidAbi::ALL {
        assert_eq!(AndroidAbi::from_name(abi.name()), Some(abi));
        assert_eq!(AndroidAbi::from_name(abi.rust_target()), Some(abi));
    }
    assert_eq!(AndroidAbi::from_name(" ARM64 "), Some(AndroidAbi::Arm64));
    assert_eq!(AndroidAbi::from_name("armeabi-v7a"), Some(AndroidAbi::Armv7));
    assert_eq!(AndroidAbi::from_name("riscv64"), None);
}

#[test]
fn couleur_au_format_argb_d_android() {
    let c = Color { r: 0x12, g: 0x34, b: 0x56, a: 0xFF };
    assert_eq!(c.to_argb(), 0xFF12_3456);
    let translucide = Color { r: 0xAB, g: 0xCD, b: 0xEF, a: 0x80 };
    assert_eq!(translucide.to_argb(), 0x80AB_CDEF);
}

#[test]
fn pas_de_couleur_de_lancement_sans_ecran_de_lancement() {
    let c = AppConfig::from_toml("[app]\nnom = \"A\"\nidentifiant = \"fr.exemple.a\"\nversion = \"1.0.0\"\n").unwrap();
    assert!(c.launch_background().is_none());
}

#[test]
fn methodes_du_pont_window_naflow() {
    let web = |extra: &str| app(&format!("[modules]\nhaptics = true\n\n[web]\nurl = \"https://monsite.fr/\"\n{extra}"));
    // Sans la clé : liste par défaut du pont (None) ; vide : pont coupé.
    assert_eq!(AppConfig::from_toml(&web("")).unwrap().web_bridge_methods(), None);
    assert_eq!(AppConfig::from_toml(&web("pont = []\n")).unwrap().web_bridge_methods(), Some(&[][..]));
    let c = AppConfig::from_toml(&web("pont = [\"clipboard.getString\", \"haptics.impact\"]\n")).unwrap();
    assert_eq!(c.web_bridge_methods().unwrap(), ["clipboard.getString", "haptics.impact"]);
    // Alias anglais.
    assert!(AppConfig::from_toml(&web("bridge = [\"device.info\"]\n")).unwrap().web_bridge_methods().is_some());
    // Méthode asynchrone acceptée (B-064d) : la demande de permission.
    let c = AppConfig::from_toml(&web("pont = [\"permissions.request\"]\n")).unwrap();
    assert_eq!(c.web_bridge_methods().unwrap(), ["permissions.request"]);
    // Refus : inconnue, doublon, vibration sans le module.
    for (pont, attendu) in [("[\"fichiers.lire\"]", "inconnue"), ("[\"device.info\", \"device.info\"]", "en double")] {
        let e = erreurs(&web(&format!("pont = {pont}\n")));
        assert!(e.concerns("web.pont") && e.to_string().contains(attendu), "{pont} : {e}");
    }
    let sans_module = app("[web]\nurl = \"https://monsite.fr/\"\npont = [\"haptics.selection\"]\n");
    let e = erreurs(&sans_module);
    assert!(e.concerns("web.pont") && e.to_string().contains("haptics = true"), "{e}");
}

/// `fetch` (RFC 0007, B-106b1) : les hôtes autorisés sont obligatoires et validés.
#[test]
fn hotes_de_fetch_declares_et_valides() {
    let c = AppConfig::from_toml(&app(
        "[modules]\nfetch = { hotes = [\"api.boulangerie.fr\", \"*.cdn.boulangerie.fr\"], taille_max = \"20 Mio\" }\n",
    ))
    .unwrap();
    let fetch = &c.modules()[&Module::Fetch];
    assert_eq!(fetch.hosts, ["api.boulangerie.fr", "*.cdn.boulangerie.fr"]);
    assert_eq!(fetch.max_response, Some(20 * 1024 * 1024));
    assert!(c.android_permissions().contains("android.permission.INTERNET"));
    // Noms anglais.
    let c =
        AppConfig::from_toml(&app("[modules]\nfetch = { hosts = [\"api.x.fr\"], max_size = \"512 KiB\" }\n")).unwrap();
    assert_eq!(c.modules()[&Module::Fetch].max_response, Some(512 * 1024));

    // Rien n'est autorisé par défaut : `fetch = true` est refusé, avec l'exemple.
    let e = erreurs(&app("[modules]\nfetch = true\n"));
    assert!(e.concerns("modules.fetch"));
    assert!(e.to_string().contains("fetch = { hotes = [\"api.monsite.fr\"] }"), "{e}");

    let refus = [
        ("[]", "liste vide"),
        ("[\"https://api.x.fr\"]", "sans schéma"),
        ("[\"api.x.fr:8443\"]", "sans port ni chemin"),
        ("[\"api.x.fr/v1\"]", "sans port ni chemin"),
        ("[\"API.x.fr\"]", "en minuscules : « api.x.fr »"),
        ("[\"localhost\"]", "permis en développement sans être déclaré"),
        ("[\"192.168.1.20\"]", "une adresse IP n'est pas permise"),
        ("[\"intranet\"]", "nom de domaine invalide"),
        ("[\"-x.fr\"]", "nom de domaine invalide"),
        ("[\"*\"]", "nom de domaine invalide"),
        ("[\"a.fr\", \"a.fr\"]", "déclaré deux fois"),
        ("[\"a\\nfoo.fr\"]", "nom de domaine invalide"),
    ];
    for (hotes, message) in refus {
        let e = erreurs(&app(&format!("[modules]\nfetch = {{ hotes = {hotes} }}\n")));
        assert!(e.concerns("modules.fetch.hotes"), "{hotes} : {e}");
        assert!(e.to_string().contains(message), "{hotes} : {e}");
    }
    for (taille, message) in
        [("\"20 Go\"", "écrivez par ex. « 20 Mio »"), ("\"0\"", "invalide"), ("\"200 Mio\"", "100 Mio au maximum")]
    {
        let e = erreurs(&app(&format!("[modules]\nfetch = {{ hotes = [\"a.fr\"], taille_max = {taille} }}\n")));
        assert!(e.concerns("modules.fetch.taille_max"), "{taille} : {e}");
        assert!(e.to_string().contains(message), "{taille} : {e}");
    }
    // `hotes` ne concerne que fetch.
    assert!(erreurs(&app("[modules]\nclipboard = { hotes = [\"a.fr\"] }\n")).concerns("modules.clipboard"));
}

/// B-106d2 : la règle de `naflow check` pour un hôte de `fetch`, celle de la politique.
#[test]
fn hote_de_fetch_couvert_par_la_declaration() {
    let declares = ["api.boulangerie.fr".to_string(), "*.cdn.boulangerie.fr".to_string()];
    assert!(fetch_host_declared("api.boulangerie.fr", &declares));
    assert!(fetch_host_declared("img.cdn.boulangerie.fr", &declares));
    assert!(fetch_host_declared("a.b.cdn.boulangerie.fr", &declares));
    assert!(!fetch_host_declared("cdn.boulangerie.fr", &declares), "le joker ne couvre que les sous-domaines");
    assert!(!fetch_host_declared("xcdn.boulangerie.fr", &declares));
    assert!(!fetch_host_declared("boulangerie.fr", &declares));
    assert!(!fetch_host_declared("api.boulangerie.fr.evil.fr", &declares));
    assert!(!fetch_host_declared("api.boulangerie.fr", &[]));
}
