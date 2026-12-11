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
