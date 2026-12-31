//! Tests headless : du JavaScript écrit directement dans le protocole de `@naflow/ui`
//! (sans esbuild), rendu par le vrai noyau.

use naflow::headless::Headless;

fn ecran(bundle: &'static str) -> Headless {
    Headless::new(move || crate::app(bundle), 390, 844, 2.0).expect("écran simulé")
}

const COMPTEUR: &str = r#"
let n = 0;
const texte = __naflow.cell(JSON.stringify("Compteur : 0"));
const rappels = { 1: () => { n++; __naflow.set(texte, JSON.stringify("Compteur : " + n)); } };
globalThis.__naflow_dispatch = (id, arg) => rappels[id](arg);
globalThis.__naflow_main = () => JSON.stringify({ k: "col", p: { gap: 16, center: true, fill: true }, c: [
  { k: "text", p: { content: { $cell: texte }, size: 24, bold: true } },
  { k: "button", p: { content: "+1", onClick: { $cb: 1 } } },
] });
"#;

#[test]
fn compteur_en_javascript() {
    let mut h = ecran(COMPTEUR);
    assert!(h.has_text("Compteur : 0"));
    h.tap_text("+1");
    h.tap_text("+1");
    assert!(h.has_text("Compteur : 2"), "le texte suit la cellule écrite par le JavaScript");
}

const CONDITION: &str = r#"
let visible = false;
const zone = __naflow.slot("null");
globalThis.__naflow_dispatch = () => {
  visible = !visible;
  __naflow.fill(zone, JSON.stringify(visible ? { k: "text", p: { content: "Bonjour 👋" } } : null));
};
globalThis.__naflow_main = () => JSON.stringify({ k: "col", p: {}, c: [
  { k: "button", p: { content: "Afficher", onClick: { $cb: 1 } } },
  { $slot: zone },
] });
"#;

#[test]
fn contenu_conditionnel() {
    let mut h = ecran(CONDITION);
    assert!(!h.has_text("Bonjour 👋"));
    h.tap_text("Afficher");
    assert!(h.has_text("Bonjour 👋"));
    h.tap_text("Afficher");
    assert!(!h.has_text("Bonjour 👋"));
}

const SAISIE: &str = r#"
const echo = __naflow.cell(JSON.stringify(""));
const champ = __naflow.input("", 7);
globalThis.__naflow_dispatch = (id, texte) => {
  if (id === 7) __naflow.set(echo, JSON.stringify("Tu as écrit : " + texte));
};
globalThis.__naflow_main = () => JSON.stringify({ k: "col", p: { padding: 16 }, c: [
  { k: "input", p: { $input: champ, placeholder: "Ton prénom", label: "prenom" } },
  { k: "text", p: { content: { $cell: echo } } },
] });
"#;

#[test]
fn saisie_transmise_au_javascript() {
    let mut h = ecran(SAISIE);
    h.tap_label("prenom");
    h.type_text("Léa");
    assert!(h.has_text("Tu as écrit : Léa"), "chaque saisie arrive au JavaScript");
}

// Chaque app headless vit dans son propre thread : un test par cas.

#[test]
fn erreur_javascript_affichee_proprement() {
    let h = ecran("function a() { throw new TypeError('x est undefined'); } a();");
    assert!(h.has_text("Erreur JavaScript"));
    assert!(h.has_text("TypeError: x est undefined"));
}

#[test]
fn bundle_sans_mount() {
    let h = ecran("1 + 1;");
    assert!(h.has_text("Erreur JavaScript"));
}

#[test]
fn composant_inconnu_signale() {
    let h = ecran(r#"globalThis.__naflow_main = () => JSON.stringify({ k: "video", p: {} });"#);
    assert!(h.has_text("⚠ composant inconnu « video »"));
}

#[test]
fn couleurs() {
    use crate::color_from_str;
    assert!(color_from_str("#F5A524").is_some());
    assert!(color_from_str("#fff").is_some());
    assert!(color_from_str("#12121180").is_some());
    assert!(color_from_str("blanc").is_some());
    assert!(color_from_str("F5A524").is_none());
    assert!(color_from_str("#12345").is_none());
}

/// Modules natifs (B-100) : le protocole `__naflow.native`, avec le téléphone simulé.
const MODULES: &str = r#"
const appel = (nom, arg) => JSON.parse(__naflow.native(nom, JSON.stringify(arg ?? null)));
const d = appel("device.info").ok;
const a = appel("application.info").ok;
const camera = appel("permissions.status", "camera").ok;
const micro = appel("permissions.status", "microphone").ok;
const inconnue = appel("permissions.status", "telepathie").error;
const module = appel("lampe.allumer").error;
globalThis.__naflow_dispatch = () => {};
globalThis.__naflow_main = () => JSON.stringify({ k: "col", p: {}, c: [
  { k: "text", p: { content: `Appareil : ${d.displayName} (${d.platform} ${d.osVersion}, API ${d.androidApiLevel}, émulateur ${d.isEmulator})` } },
  { k: "text", p: { content: `App : ${a.id} ${a.version} ${a.commit}` } },
  { k: "text", p: { content: `Caméra : ${camera}, micro : ${micro}` } },
  { k: "text", p: { content: `Erreurs : ${inconnue} / ${module}` } },
] });
"#;

#[test]
fn modules_natifs_depuis_le_javascript() {
    use naflow::modules::{mock::MockBackend, AppInfo, DeviceInfo, Permission, PermissionStatus, Platform};
    let mut appareil = DeviceInfo::new(Platform::Android);
    appareil.manufacturer = Some("Google".into());
    appareil.model = Some("Pixel 8".into());
    appareil.os_version = Some("14".into());
    appareil.android_api_level = Some(34);
    appareil.is_emulator = Some(false);
    let telephone = MockBackend::new()
        .with_device(appareil)
        .with_app(AppInfo::new().with_id("fr.exemple.app").with_version("1.2.0").with_commit("3f2a9c1b7d04"));
    telephone.set_permission(Permission::Camera, PermissionStatus::Granted);
    let _garde = telephone.install();

    let h = ecran(MODULES);
    assert!(h.has_text("Appareil : Google Pixel 8 (android 14, API 34, émulateur false)"));
    assert!(h.has_text("App : fr.exemple.app 1.2.0 3f2a9c1b7d04"));
    assert!(h.has_text("Caméra : granted, micro : undetermined"));
    assert!(h.has_text("Erreurs : permission « telepathie » inconnue / module natif « lampe.allumer » inconnu"));
}

#[test]
fn reponses_du_pont_en_json() {
    // Sans téléphone simulé : le backend du bureau répond.
    let reponse: serde_json::Value = serde_json::from_str(&crate::modules::native("device.info", "null")).unwrap();
    assert!(reponse["ok"]["platform"].is_string() && reponse["ok"]["arch"].is_string());
    let reponse: serde_json::Value = serde_json::from_str(&crate::modules::native("permissions.status", "42")).unwrap();
    assert_eq!(reponse["error"], "permissions.status attend le nom d'une permission (« camera »…)");
}

/// Les suites de promesses (`.then`, `await`) s'exécutent : au démarrage et après un tap.
const PROMESSES: &str = r#"
const texte = __naflow.cell(JSON.stringify("départ"));
const ecrire = (t) => __naflow.set(texte, JSON.stringify(t));
async function charger() { await null; ecrire("chargé"); }
globalThis.__naflow_dispatch = async () => { await Promise.resolve(); ecrire("tapé puis attendu"); };
globalThis.__naflow_main = () => {
  charger();
  return JSON.stringify({ k: "col", p: {}, c: [
    { k: "text", p: { content: { $cell: texte } } },
    { k: "button", p: { content: "Taper", onClick: { $cb: 1 } } },
  ] });
};
"#;

#[test]
fn les_promesses_avancent() {
    let mut h = ecran(PROMESSES);
    assert!(h.has_text("chargé"), "la suite de l'await du démarrage a tourné");
    h.tap_text("Taper");
    assert!(h.has_text("tapé puis attendu"), "la suite de l'await d'un gestionnaire a tourné");
}

/// Demande de permission (B-100b) : réponse asynchrone par un rappel.
const DEMANDE: &str = r#"
const texte = __naflow.cell(JSON.stringify("pas encore demandé"));
globalThis.__naflow_dispatch = (id, json) => {
  if (id === 1) __naflow.nativeAsync("permissions.request", JSON.stringify("camera"), 7);
  if (id === 2) __naflow.nativeAsync("permissions.request", JSON.stringify("telepathie"), 8);
  if (id === 7 || id === 8) {
    const r = JSON.parse(json);
    __naflow.set(texte, JSON.stringify(r.error ?? `Caméra : ${r.ok}`));
  }
};
globalThis.__naflow_main = () => JSON.stringify({ k: "col", p: {}, c: [
  { k: "text", p: { content: { $cell: texte } } },
  { k: "button", p: { content: "Demander", onClick: { $cb: 1 } } },
  { k: "button", p: { content: "Mauvaise demande", onClick: { $cb: 2 } } },
] });
"#;

#[test]
fn demande_de_permission_depuis_le_javascript() {
    use naflow::modules::{mock::MockBackend, Permission, PermissionStatus};
    let telephone = MockBackend::new();
    telephone.answer_requests_with(Permission::Camera, PermissionStatus::Denied);
    let _garde = telephone.install();

    let mut h = ecran(DEMANDE);
    assert!(h.has_text("pas encore demandé"));
    h.tap_text("Demander");
    assert_eq!(telephone.requests(), vec![Permission::Camera], "la fenêtre du système s'affiche");
    assert!(h.has_text("Caméra : denied"), "la réponse de l'utilisateur arrive au JavaScript");
    h.tap_text("Mauvaise demande");
    assert!(h.has_text("permission « telepathie » inconnue"));
}

/// Presse-papiers (B-073) : lecture et écriture asynchrones, avec le téléphone simulé.
const PRESSE_PAPIERS: &str = r#"
const texte = __naflow.cell(JSON.stringify("rien"));
const montrer = (json) => {
  const r = JSON.parse(json);
  __naflow.set(texte, JSON.stringify(r.error ?? `Presse-papiers : ${r.ok}`));
};
globalThis.__naflow_dispatch = (id, json) => {
  if (id === 1) __naflow.nativeAsync("clipboard.getString", "null", 7);
  if (id === 2) __naflow.nativeAsync("clipboard.setString", JSON.stringify("copié par l'app"), 8);
  if (id === 3) __naflow.nativeAsync("clipboard.setString", "42", 7);
  if (id === 7) montrer(json);
  if (id === 8) __naflow.set(texte, JSON.stringify("copié"));
};
globalThis.__naflow_main = () => JSON.stringify({ k: "col", p: {}, c: [
  { k: "text", p: { content: { $cell: texte } } },
  { k: "button", p: { content: "Coller", onClick: { $cb: 1 } } },
  { k: "button", p: { content: "Copier", onClick: { $cb: 2 } } },
  { k: "button", p: { content: "Copier un nombre", onClick: { $cb: 3 } } },
] });
"#;

#[test]
fn presse_papiers_depuis_le_javascript() {
    use naflow::modules::mock::MockBackend;
    let telephone = MockBackend::new();
    telephone.set_clipboard(Some("venu d'ailleurs"));
    let _garde = telephone.install();

    let mut h = ecran(PRESSE_PAPIERS);
    h.tap_text("Coller");
    assert!(h.has_text("Presse-papiers : venu d'ailleurs"));
    h.tap_text("Copier");
    assert!(h.has_text("copié"));
    assert_eq!(telephone.clipboard().as_deref(), Some("copié par l'app"));
    h.tap_text("Coller");
    assert!(h.has_text("Presse-papiers : copié par l'app"));
    h.tap_text("Copier un nombre");
    assert!(h.has_text("clipboard.setString attend du texte"));

    telephone.set_clipboard(None);
    h.tap_text("Coller");
    assert!(h.has_text("Presse-papiers : null"), "un presse-papiers vide donne null");
}

/// Retour haptique (B-073) : appels synchrones, style par défaut, style inconnu.
const HAPTIQUE: &str = r#"
const appel = (nom, arg) => JSON.parse(__naflow.native(nom, JSON.stringify(arg ?? null)));
appel("haptics.impact", "heavy");
appel("haptics.impact");
appel("haptics.notification", "warning");
appel("haptics.selection");
const erreur = appel("haptics.impact", "enorme").error;
globalThis.__naflow_dispatch = () => {};
globalThis.__naflow_main = () => JSON.stringify({ k: "text", p: { content: `Erreur : ${erreur}` } });
"#;

#[test]
fn retour_haptique_depuis_le_javascript() {
    use naflow::modules::haptics::{Feedback, Impact, Notification};
    use naflow::modules::mock::MockBackend;
    let telephone = MockBackend::new();
    let _garde = telephone.install();

    let h = ecran(HAPTIQUE);
    assert_eq!(
        telephone.haptics(),
        vec![
            Feedback::Impact(Impact::Heavy),
            Feedback::Impact(Impact::Medium),
            Feedback::Notification(Notification::Warning),
            Feedback::Selection,
        ]
    );
    assert!(h.has_text("Erreur : choc « enorme » inconnu (light, medium, heavy)"));
}

/// Ouverture de liens (B-073) : promesse tenue, lien refusé, aucune app.
const LIENS: &str = r#"
const texte = __naflow.cell(JSON.stringify("rien"));
globalThis.__naflow_dispatch = (id, json) => {
  if (id === 1) __naflow.nativeAsync("linking.openURL", JSON.stringify("https://naflow.dev"), 7);
  if (id === 2) __naflow.nativeAsync("linking.openURL", JSON.stringify("javascript:alert(1)"), 7);
  if (id === 7) {
    const r = JSON.parse(json);
    __naflow.set(texte, JSON.stringify(r.error ?? "ouvert"));
  }
};
globalThis.__naflow_main = () => JSON.stringify({ k: "col", p: {}, c: [
  { k: "text", p: { content: { $cell: texte } } },
  { k: "button", p: { content: "Ouvrir", onClick: { $cb: 1 } } },
  { k: "button", p: { content: "Piège", onClick: { $cb: 2 } } },
] });
"#;

#[test]
fn liens_depuis_le_javascript() {
    use naflow::modules::mock::MockBackend;
    let telephone = MockBackend::new();
    let _garde = telephone.install();

    let mut h = ecran(LIENS);
    h.tap_text("Ouvrir");
    assert!(h.has_text("ouvert"));
    h.tap_text("Piège");
    assert!(h.has_text("lien « javascript:alert(1) » refusé : schéma interdit"));
    assert_eq!(telephone.opened_urls(), vec!["https://naflow.dev"]);
}

/// Écran allumé (B-073) : appels synchrones.
const ECRAN_ALLUME: &str = r#"
const appel = (nom) => JSON.parse(__naflow.native(nom, "null"));
appel("keepAwake.activate");
const actif = __naflow.cell(JSON.stringify("activé"));
globalThis.__naflow_dispatch = () => {
  appel("keepAwake.deactivate");
  __naflow.set(actif, JSON.stringify("désactivé"));
};
globalThis.__naflow_main = () => JSON.stringify({ k: "col", p: {}, c: [
  { k: "text", p: { content: { $cell: actif } } },
  { k: "button", p: { content: "Éteindre", onClick: { $cb: 1 } } },
] });
"#;

#[test]
fn ecran_allume_depuis_le_javascript() {
    use naflow::modules::mock::MockBackend;
    let telephone = MockBackend::new();
    let _garde = telephone.install();

    let mut h = ecran(ECRAN_ALLUME);
    assert!(h.has_text("activé") && telephone.keep_awake());
    h.tap_text("Éteindre");
    assert!(h.has_text("désactivé") && !telephone.keep_awake());
}

/// Lien de lancement (B-073) : réponse asynchrone, `null` sans lien.
const LIEN_DE_LANCEMENT: &str = r#"
const texte = __naflow.cell(JSON.stringify("?"));
globalThis.__naflow_dispatch = (id, json) => {
  if (id === 1) __naflow.nativeAsync("linking.getInitialURL", "null", 7);
  if (id === 7) __naflow.set(texte, JSON.stringify(`Lancée par : ${JSON.parse(json).ok}`));
};
globalThis.__naflow_main = () => JSON.stringify({ k: "col", p: {}, c: [
  { k: "text", p: { content: { $cell: texte } } },
  { k: "button", p: { content: "Lire", onClick: { $cb: 1 } } },
] });
"#;

#[test]
fn lien_de_lancement_depuis_le_javascript() {
    use naflow::modules::mock::MockBackend;
    let telephone = MockBackend::new();
    let _garde = telephone.install();

    let mut h = ecran(LIEN_DE_LANCEMENT);
    h.tap_text("Lire");
    assert!(h.has_text("Lancée par : null"));
    telephone.set_initial_url(Some("monapp://commande/42"));
    h.tap_text("Lire");
    assert!(h.has_text("Lancée par : monapp://commande/42"));
}

const ROUTEUR: &str = r#"
const lieu = __naflow.cell(JSON.stringify(""));
const ferme = __naflow.cell(JSON.stringify("ouvert"));
const rappels = {
  1: () => __naflow.navigate("push", "/b/7"),
  2: () => { __naflow.navigate("push", "/b/8"); __naflow.navigate("back", ""); },
  9: () => __naflow.set(ferme, JSON.stringify("écran B libéré")),
};
globalThis.__naflow_dispatch = (id, arg) => rappels[id] && rappels[id](arg);
globalThis.__naflow_location = (p) => __naflow.set(lieu, JSON.stringify("Lieu : " + p));
globalThis.__naflow_screen = (id, params) => {
  const p = JSON.parse(params);
  if (id === 1) return JSON.stringify({ dispose: null, node: { k: "col", p: {}, c: [
    { k: "button", p: { content: "Aller", onClick: { $cb: 1 } } },
    { k: "text", p: { content: { $cell: ferme } } },
  ] } });
  if (id === 2) return JSON.stringify({ dispose: 9, node: { k: "col", p: {}, c: [
    { k: "text", p: { content: "B " + p.id[0] } },
    { k: "button", p: { content: "Aller et revenir", onClick: { $cb: 2 } } },
  ] } });
  return JSON.stringify({ node: { k: "col", p: {}, c: [{ k: "text", p: { content: { $cell: lieu } } }, { $children: true }] } });
};
globalThis.__naflow_main = () => JSON.stringify({ k: "router", p: {
  pages: [{ path: "/", id: 1 }, { path: "/b/[id]", id: 2 }],
  layouts: [{ path: "/", id: 3 }],
} });
"#;

#[test]
fn routeur_construit_par_le_javascript() {
    let mut h = ecran(ROUTEUR);
    assert!(h.has_text("Aller") && h.has_text("Lieu : /"), "écran et layout construits par le JS");
    h.tap_text("Aller");
    h.frame();
    assert!(h.has_text("B 7") && h.has_text("Lieu : /b/7"), "navigation demandée par le JS, paramètre transmis");
    h.tap_text("Aller et revenir");
    h.frame();
    assert!(h.has_text("B 7"), "deux navigations dans un même geste, appliquées dans l'ordre");
    assert!(h.back());
    h.frame();
    assert!(h.has_text("Aller") && h.has_text("Lieu : /"), "le JS suit aussi le bouton retour");
    assert!(h.has_text("écran B libéré"), "la portée JS de l'écran fermé est libérée");
}

#[test]
fn routes_en_conflit_signalees() {
    let h = ecran(
        r#"globalThis.__naflow_main = () => JSON.stringify({ k: "router", p: {
            pages: [{ path: "/a/[x]", id: 1 }, { path: "/a/[y]", id: 2 }] } });"#,
    );
    assert!(h.has_text("⚠ routes « /a/[x] » et « /a/[y] » en conflit : mêmes adresses"));
}

/// B-107b : une app TypeScript est placée dans la zone sûre (encoche, barre d'état,
/// indicateur d'accueil), comme la démo Rust ; vu sur le simulateur iPhone, où le titre de
/// l'exemple passait sous l'horloge et la Dynamic Island.
#[test]
fn app_typescript_dans_la_zone_sure() {
    use naflow::core::safe_area::Insets;
    let haut = |h: &Headless, texte: &str| {
        h.app.with_tree(|t| {
            let id = t.find_text(texte).expect("texte affiché");
            t.nodes.get(id).expect("nœud").painted.y / t.scale
        })
    };
    let mut h = ecran(COMPTEUR);
    let avant = haut(&h, "Compteur : 0");
    // iPhone à Dynamic Island : 62 px en haut, 34 en bas (pixels logiques).
    h.set_safe_area(Insets { top: 62.0, bottom: 34.0, ..Default::default() });
    let apres = haut(&h, "Compteur : 0");
    assert!(apres > avant, "le contenu descend sous la barre d'état ({avant} → {apres})");
    // Contenu centré dans la hauteur restante : il descend de la moitié de (62 - 34).
    assert!((apres - avant - 14.0).abs() < 0.5, "{avant} → {apres}");
}
