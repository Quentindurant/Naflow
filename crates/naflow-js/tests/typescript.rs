//! Bout en bout : l'exemple `examples/typescript` (TSX, structure imposée) est compilé par
//! esbuild (comme le fait `naflow`), puis exécuté par QuickJS et rendu par le vrai noyau.
//!
//! Nécessite Node (`npx`) : lancé en CI par `cargo test -p naflow-js --release --test typescript -- --ignored`.

use std::path::{Path, PathBuf};
use std::process::Command;

use naflow::headless::Headless;

/// Version d'esbuild utilisée par la CLI (`naflow`), épinglée.
const ESBUILD: &str = "esbuild@0.28.2";

fn path(p: PathBuf) -> String {
    p.to_string_lossy().replace('\\', "/")
}

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").canonicalize().unwrap()
}

/// Le bundle de examples/typescript, préparé par la CLI elle-même (`.naflow/`, routes lues
/// dans `app/`) et compilé avec sa commande esbuild, sur une copie de l'exemple.
fn bundle() -> &'static str {
    let _un_a_la_fois = NPX.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    fn copier(de: &Path, vers: &Path) {
        std::fs::create_dir_all(vers).unwrap();
        for e in std::fs::read_dir(de).unwrap() {
            let e = e.unwrap();
            let nom = e.file_name();
            if [".naflow", "target", "node_modules"].iter().any(|n| nom == *n) {
                continue;
            }
            if e.file_type().unwrap().is_dir() {
                copier(&e.path(), &vers.join(&nom));
            } else {
                std::fs::copy(e.path(), vers.join(&nom)).unwrap();
            }
        }
    }
    let projet = std::env::temp_dir().join(format!("naflow-js-exemple-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&projet);
    copier(&root().join("examples/typescript"), &projet);
    naflow_cli::typescript::prepare(&projet, "exemple", "Exemple").expect("préparation de .naflow/");
    let c = naflow_cli::typescript::bundle_command(&projet);
    let status = Command::new(&c.program)
        .args(&c.args)
        .current_dir(c.cwd.as_deref().unwrap())
        .status()
        .expect("npx introuvable : ce test a besoin de Node");
    assert!(status.success(), "esbuild a échoué");
    Box::leak(std::fs::read_to_string(projet.join(".naflow/bundle.js")).unwrap().into_boxed_str())
}

/// Une seule compilation à la fois : les tests tournent en parallèle, et plusieurs
/// `npx --yes esbuild` lancés ensemble sur un cache npx vide s'installent dans le même
/// dossier et se marchent dessus (`spawn sh ENOENT`, vu en CI le 2026-12-15).
static NPX: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// Compile un point d'entrée TSX avec esbuild (mêmes options que `naflow`).
fn compile(name: &str, source: &str) -> &'static str {
    let _un_a_la_fois = NPX.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let root = root();
    let out = std::env::temp_dir().join(format!("naflow-js-ts-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&out).unwrap();
    let entry = out.join("entry.tsx");
    std::fs::write(&entry, source).unwrap();
    let bundle = out.join("bundle.js");
    let status = Command::new("npx")
        .args(["--yes", ESBUILD])
        .arg(&entry)
        .args(["--bundle", "--format=iife", "--target=es2020", "--jsx=automatic", "--jsx-import-source=@naflow/ui"])
        .arg(format!("--alias:@naflow/ui={}", path(root.join("packages/naflow-ui"))))
        // Comme `naflow` (B-101c6) : le pont du site, servi par @naflow/ui.
        .arg(format!("--alias:@naflow/bridge={}", path(root.join("packages/naflow-ui/bridge.ts"))))
        .arg(format!("--outfile={}", path(bundle.clone())))
        .arg("--log-level=warning")
        .status()
        .expect("npx introuvable : ce test a besoin de Node");
    assert!(status.success(), "esbuild a échoué");
    Box::leak(std::fs::read_to_string(bundle).unwrap().into_boxed_str())
}

/// Modules natifs depuis TypeScript (B-100), avec le téléphone simulé.
const MODULES_TSX: &str = r#"
import { Col, Text, application, device, mount, permissions } from "@naflow/ui";
import type { Permission } from "@naflow/ui";

mount(() => {
  const appareil = device.info();
  let erreur = "";
  try {
    permissions.status("telepathie" as Permission);
  } catch (e) {
    erreur = (e as Error).message;
  }
  return (
    <Col>
      <Text>{`Sur ${appareil.displayName} (Android ${appareil.osVersion})`}</Text>
      <Text>{`Version ${application.info().version}`}</Text>
      <Text>{`Caméra : ${permissions.status("camera")}`}</Text>
      <Text>{`Erreur : ${erreur}`}</Text>
    </Col>
  );
});
"#;

/// Demande de permission depuis TypeScript (B-100b) : `await` dans un gestionnaire de tap.
const DEMANDE_TSX: &str = r#"
import { Button, Col, Text, mount, permissions, signal } from "@naflow/ui";
import type { Permission } from "@naflow/ui";

mount(() => {
  const etat = signal("pas encore demandé");
  const demander = async (p: Permission) => {
    try {
      etat.set(`Caméra : ${await permissions.request(p)}`);
    } catch (e) {
      etat.set(`Erreur : ${(e as Error).message}`);
    }
  };
  return (
    <Col>
      <Text>{() => etat.get()}</Text>
      <Button onClick={() => demander("camera")}>Demander</Button>
      <Button onClick={() => demander("telepathie" as Permission)}>Mauvaise demande</Button>
    </Col>
  );
});
"#;

#[test]
#[ignore = "nécessite Node (npx esbuild) ; lancé en CI avec --ignored"]
fn demande_de_permission_depuis_typescript() {
    use naflow::modules::{mock::MockBackend, Permission, PermissionStatus};
    let js = compile("demande", DEMANDE_TSX);
    let telephone = MockBackend::new();
    telephone.answer_requests_with(Permission::Camera, PermissionStatus::Granted);
    let _garde = telephone.install();

    let mut h = Headless::new(move || naflow_js::app(js), 390, 844, 2.0).expect("écran simulé");
    assert!(h.has_text("pas encore demandé"));
    h.tap_text("Demander");
    assert_eq!(telephone.requests(), vec![Permission::Camera]);
    assert!(h.has_text("Caméra : granted"), "la promesse est tenue avec la réponse");
    h.tap_text("Mauvaise demande");
    assert!(h.has_text("Erreur : permission « telepathie » inconnue"), "la promesse est rejetée");
}

/// Presse-papiers (B-073) en TypeScript : promesses de `clipboard`.
const PRESSE_PAPIERS_TSX: &str = r#"
import { Button, Col, Text, clipboard, mount, signal } from "@naflow/ui";

mount(() => {
  const etat = signal("rien");
  const coller = async () => etat.set(`Collé : ${(await clipboard.getString()) ?? "(vide)"}`);
  const copier = async () => {
    await clipboard.setString("Bonjour depuis TypeScript");
    etat.set("Copié");
  };
  return (
    <Col>
      <Text>{() => etat.get()}</Text>
      <Button onClick={coller}>Coller</Button>
      <Button onClick={copier}>Copier</Button>
    </Col>
  );
});
"#;

#[test]
#[ignore = "nécessite Node (npx esbuild) ; lancé en CI avec --ignored"]
fn presse_papiers_depuis_typescript() {
    use naflow::modules::mock::MockBackend;
    let js = compile("presse-papiers", PRESSE_PAPIERS_TSX);
    let telephone = MockBackend::new();
    let _garde = telephone.install();

    let mut h = Headless::new(move || naflow_js::app(js), 390, 844, 2.0).expect("écran simulé");
    h.tap_text("Coller");
    assert!(h.has_text("Collé : (vide)"));
    h.tap_text("Copier");
    assert!(h.has_text("Copié"));
    assert_eq!(telephone.clipboard().as_deref(), Some("Bonjour depuis TypeScript"));
    telephone.set_clipboard(Some("venu d'une autre app"));
    h.tap_text("Coller");
    assert!(h.has_text("Collé : venu d'une autre app"));
}

/// Retour haptique (B-073) en TypeScript.
const HAPTIQUE_TSX: &str = r#"
import { Button, Col, Text, haptics, mount } from "@naflow/ui";

mount(() => (
  <Col>
    <Text>Haptique</Text>
    <Button onClick={() => haptics.impact("light")}>Léger</Button>
    <Button onClick={() => haptics.impact()}>Moyen</Button>
    <Button onClick={() => haptics.notification("error")}>Erreur</Button>
    <Button onClick={() => haptics.selection()}>Cran</Button>
  </Col>
));
"#;

#[test]
#[ignore = "nécessite Node (npx esbuild) ; lancé en CI avec --ignored"]
fn retour_haptique_depuis_typescript() {
    use naflow::modules::haptics::{Feedback, Impact, Notification};
    use naflow::modules::mock::MockBackend;
    let js = compile("haptique", HAPTIQUE_TSX);
    let telephone = MockBackend::new();
    let _garde = telephone.install();

    let mut h = Headless::new(move || naflow_js::app(js), 390, 844, 2.0).expect("écran simulé");
    for bouton in ["Léger", "Moyen", "Erreur", "Cran"] {
        h.tap_text(bouton);
    }
    assert_eq!(
        telephone.haptics(),
        vec![
            Feedback::Impact(Impact::Light),
            Feedback::Impact(Impact::Medium),
            Feedback::Notification(Notification::Error),
            Feedback::Selection,
        ]
    );
}

/// `@naflow/bridge` dans l'app native (B-101c6) : le code du site, asynchrone, servi par
/// @naflow/ui.
const PONT_TSX: &str = r#"
import { Button, Col, Text, mount, signal } from "@naflow/ui";
import { call, device, haptics, isNaflow, ready, type NaflowError } from "@naflow/bridge";

mount(() => {
  const etat = signal("…");
  const appareil = signal("…");
  device.info().then((d) => appareil.set(`Plateforme : ${d.platform}`));
  return (
    <Col>
      <Text>{() => appareil.get()}</Text>
      <Text>{() => etat.get()}</Text>
      <Button
        onClick={async () => {
          await haptics.impact("light");
          await haptics.notification("error");
          await call("haptics.selection");
          const branche = await ready();
          try {
            await call("teleportation.demarrer", {});
          } catch (e) {
            etat.set(`dans l'app : ${isNaflow()}, pont : ${branche}, erreur : ${(e as NaflowError).code}`);
          }
        }}
      >
        Vibrer
      </Button>
    </Col>
  );
});
"#;

#[test]
#[ignore = "nécessite Node (npx esbuild) ; lancé en CI avec --ignored"]
fn pont_du_site_dans_l_app_native() {
    use naflow::modules::haptics::{Feedback, Impact, Notification};
    use naflow::modules::mock::MockBackend;
    let js = compile("pont", PONT_TSX);
    let telephone = MockBackend::new();
    let _garde = telephone.install();

    let mut h = Headless::new(move || naflow_js::app(js), 390, 844, 2.0).expect("écran simulé");
    h.frame();
    assert!(h.has_text("Plateforme : android"), "device.info() rend une promesse, comme sur le site");
    h.tap_text("Vibrer");
    for _ in 0..5 {
        h.frame();
    }
    assert!(h.has_text("dans l'app : true, pont : true, erreur : unknown_method"), "isNaflow, ready, call inconnu");
    assert_eq!(
        telephone.haptics(),
        vec![Feedback::Impact(Impact::Light), Feedback::Notification(Notification::Error), Feedback::Selection]
    );
}

/// Ouverture de liens (B-073) en TypeScript.
const LIENS_TSX: &str = r#"
import { Button, Col, Text, linking, mount, signal } from "@naflow/ui";

mount(() => {
  const etat = signal("rien");
  const ouvrir = async (url: string) => {
    try {
      await linking.openURL(url);
      etat.set(`Ouvert : ${url}`);
    } catch (e) {
      etat.set(`Erreur : ${(e as Error).message}`);
    }
  };
  return (
    <Col>
      <Text>{() => etat.get()}</Text>
      <Button onClick={() => ouvrir("https://naflow.dev")}>Site</Button>
      <Button onClick={() => ouvrir("file:///secret")}>Fichier</Button>
    </Col>
  );
});
"#;

#[test]
#[ignore = "nécessite Node (npx esbuild) ; lancé en CI avec --ignored"]
fn liens_depuis_typescript() {
    use naflow::modules::mock::MockBackend;
    let js = compile("liens", LIENS_TSX);
    let telephone = MockBackend::new();
    let _garde = telephone.install();

    let mut h = Headless::new(move || naflow_js::app(js), 390, 844, 2.0).expect("écran simulé");
    h.tap_text("Site");
    assert!(h.has_text("Ouvert : https://naflow.dev"));
    h.tap_text("Fichier");
    assert!(h.has_text("Erreur : lien « file:///secret » refusé : schéma interdit"));
    assert_eq!(telephone.opened_urls(), vec!["https://naflow.dev"]);
}

/// Lien de lancement (B-073) en TypeScript.
const LIEN_DE_LANCEMENT_TSX: &str = r#"
import { Col, Text, linking, mount, signal } from "@naflow/ui";

mount(() => {
  const ecran = signal("accueil");
  linking.getInitialURL().then((url) => {
    if (url?.startsWith("monapp://commande/")) ecran.set(`commande ${url.split("/").pop()}`);
  });
  return (
    <Col>
      <Text>{() => `Écran : ${ecran.get()}`}</Text>
    </Col>
  );
});
"#;

#[test]
#[ignore = "nécessite Node (npx esbuild) ; lancé en CI avec --ignored"]
fn lien_de_lancement_depuis_typescript() {
    use naflow::modules::mock::MockBackend;
    let js = compile("lien-de-lancement", LIEN_DE_LANCEMENT_TSX);
    let telephone = MockBackend::new();
    telephone.set_initial_url(Some("monapp://commande/42"));
    let _garde = telephone.install();

    let h = Headless::new(move || naflow_js::app(js), 390, 844, 2.0).expect("écran simulé");
    assert!(h.has_text("Écran : commande 42"), "l'app ouvre l'écran du lien au démarrage");
}

/// Écran allumé (B-073) en TypeScript.
const ECRAN_ALLUME_TSX: &str = r#"
import { Button, Col, Text, keepAwake, mount } from "@naflow/ui";

mount(() => {
  keepAwake.activate();
  return (
    <Col>
      <Text>Lecture</Text>
      <Button onClick={() => keepAwake.deactivate()}>Pause</Button>
    </Col>
  );
});
"#;

#[test]
#[ignore = "nécessite Node (npx esbuild) ; lancé en CI avec --ignored"]
fn ecran_allume_depuis_typescript() {
    use naflow::modules::mock::MockBackend;
    let js = compile("ecran-allume", ECRAN_ALLUME_TSX);
    let telephone = MockBackend::new();
    let _garde = telephone.install();

    let mut h = Headless::new(move || naflow_js::app(js), 390, 844, 2.0).expect("écran simulé");
    assert!(telephone.keep_awake(), "activé au montage");
    h.tap_text("Pause");
    assert!(!telephone.keep_awake());
}

#[test]
#[ignore = "nécessite Node (npx esbuild) ; lancé en CI avec --ignored"]
fn modules_natifs_depuis_typescript() {
    use naflow::modules::{mock::MockBackend, AppInfo, DeviceInfo, Permission, PermissionStatus, Platform};
    let js = compile("modules", MODULES_TSX);
    let mut appareil = DeviceInfo::new(Platform::Android);
    appareil.manufacturer = Some("Google".into());
    appareil.model = Some("Pixel 8".into());
    appareil.os_version = Some("14".into());
    let telephone = MockBackend::new().with_device(appareil).with_app(AppInfo::new().with_version("2.1.0"));
    telephone.set_permission(Permission::Camera, PermissionStatus::Denied);
    let _garde = telephone.install();

    let h = Headless::new(move || naflow_js::app(js), 390, 844, 2.0).expect("écran simulé");
    assert!(h.has_text("Sur Google Pixel 8 (Android 14)"));
    assert!(h.has_text("Version 2.1.0"));
    assert!(h.has_text("Caméra : denied"));
    assert!(h.has_text("Erreur : permission « telepathie » inconnue"), "une erreur du pont devient une exception");
}

#[test]
#[ignore = "nécessite Node (npx esbuild) ; lancé en CI avec --ignored"]
fn exemple_typescript_de_bout_en_bout() {
    let js = bundle();
    let mut h = Headless::new(move || naflow_js::app(js), 390, 844, 2.0).expect("écran simulé");

    // app/layout.tsx + app/page.tsx + components/
    assert!(h.has_text("Naflow en TypeScript"), "le layout est rendu");
    assert!(h.has_text("Compteur : 0"));
    assert!(h.has_text("Rien à faire 🎉"));

    // Compteur : signaux, texte réactif, variante de bouton.
    h.tap_text("+1");
    h.tap_text("+1");
    h.tap_text("+1");
    assert!(h.has_text("Compteur : 3"));
    h.tap_text("Remettre à zéro");
    assert!(h.has_text("Compteur : 0"));

    // Tâches : saisie, Show, For.
    h.tap_label("nouvelle-tache");
    h.type_text("Acheter du pain");
    h.tap_text("Ajouter");
    assert!(h.has_text("1. Acheter du pain"), "For affiche la tâche");
    assert!(h.has_text("1 à faire"), "Show bascule sur le fallback");
    assert!(!h.has_text("Rien à faire 🎉"));

    h.tap_label("nouvelle-tache");
    h.type_text("Appeler Léa");
    h.tap_text("Ajouter");
    assert!(h.has_text("2. Appeler Léa"));
    assert!(h.has_text("2 à faire"));

    // app/a-propos/page.tsx : un deuxième écran, `next/link` et `next/navigation` (B-076b2).
    h.tap_text("À propos de cette app");
    h.frame();
    assert!(h.has_text("Écran /a-propos, rendu en natif par le noyau Rust."), "route lue dans app/");
    assert!(h.has_text("Naflow en TypeScript"), "le layout reste affiché");
    h.tap_text("Fermer");
    h.frame();
    assert!(h.has_text("2. Appeler Léa"), "router.back() : l'accueil est retrouvé avec son état");
    h.tap_text("À propos de cette app");
    h.frame();
    h.tap_text("Revenir à l'accueil");
    h.frame();
    assert!(h.has_text("Rien à faire 🎉"), "Link replace : « À propos » remplacé par un nouvel accueil");
    assert!(h.back(), "dessous, l'accueil d'origine");
    h.frame();
    assert!(h.has_text("2. Appeler Léa"), "retrouvé avec ses tâches");
    assert!(!h.back(), "premier écran : le retour ferme l'app");

    // Capture du rendu GPU réel (même pipeline que sur téléphone), si demandée.
    if let Some(dir) = std::env::var_os("NAFLOW_CAPTURES") {
        std::fs::create_dir_all(&dir).unwrap();
        h.settle(1.0);
        h.screenshot(Path::new(&dir).join("typescript.png")).expect("capture");
    }
}

/// Routeur en TypeScript (B-076b1, RFC 0006) : écrans, layout, `Link`, `useRouter`,
/// `useParams`, `pathname`, paramètres listes, écran introuvable.
const ROUTEUR_TSX: &str = r#"
import { Button, Col, Link, Router, Show, Text, mount, pathname, signal, useParams, useRouter } from "@naflow/ui";
import type { LayoutProps, PageProps } from "@naflow/ui";

function Cadre({ children }: LayoutProps) {
  return (
    <Col>
      <Text>{() => `Adresse : ${pathname()}`}</Text>
      {children}
    </Col>
  );
}

function Accueil() {
  const vues = signal(0);
  return (
    <Col>
      <Text>{() => `Accueil, vues : ${vues.get()}`}</Text>
      <Link href="/produits/42" onClick={() => vues.update((v) => v + 1)}>Voir le 42</Link>
      <Link href="/docs/guide/routeur">Documentation</Link>
      <Link href="/nulle/part">Perdu</Link>
    </Col>
  );
}

function Produit({ params }: PageProps<{ id: string }>) {
  const routeur = useRouter();
  const details = signal(false);
  return (
    <Col>
      <Text>{`Produit ${params.id}`}</Text>
      <Button onClick={() => details.set(true)}>Détails</Button>
      <Show when={() => details.get()}>
        <Text>{`Détails de ${useParams<{ id: string }>().id}`}</Text>
      </Show>
      <Button onClick={() => routeur.replace("/produits/7")}>Remplacer</Button>
      <Button onClick={() => routeur.back()}>Fermer</Button>
    </Col>
  );
}

function Docs({ params }: PageProps<{ slug: string[] }>) {
  return <Text>{`Docs : ${params.slug.join(" › ")}`}</Text>;
}

mount(() => (
  <Router
    layouts={[{ path: "/", layout: Cadre }]}
    pages={[
      { path: "/", page: Accueil },
      { path: "/produits/[id]", page: Produit },
      { path: "/docs/[...slug]", page: Docs },
    ]}
    notFound={({ pathname }) => <Text>{`Introuvable : ${pathname}`}</Text>}
  />
));
"#;

#[test]
#[ignore = "nécessite Node (npx esbuild) ; lancé en CI avec --ignored"]
fn routeur_depuis_typescript() {
    let js = compile("routeur", ROUTEUR_TSX);
    let mut h = Headless::new(move || naflow_js::app(js), 390, 844, 2.0).expect("écran simulé");
    assert!(h.has_text("Accueil, vues : 0") && h.has_text("Adresse : /"));

    h.tap_text("Voir le 42");
    h.frame();
    assert!(h.has_text("Produit 42") && h.has_text("Adresse : /produits/42"), "Link et layout");
    h.tap_text("Détails");
    h.frame();
    assert!(h.has_text("Détails de 42"), "useParams dans un contenu construit plus tard");

    h.tap_text("Remplacer");
    h.frame();
    assert!(h.has_text("Produit 7") && h.has_text("Adresse : /produits/7"));
    assert!(h.back(), "bouton retour : ferme le produit");
    h.frame();
    assert!(h.has_text("Accueil, vues : 1"), "l'accueil est retrouvé avec son état");
    assert!(h.has_text("Adresse : /"), "pathname suit aussi le bouton retour");

    h.tap_text("Documentation");
    h.frame();
    assert!(h.has_text("Docs : guide › routeur"), "[...slug] donne un tableau");
    assert!(h.back());
    h.frame();
    h.tap_text("Voir le 42");
    h.frame();
    h.tap_text("Fermer");
    h.frame();
    assert!(h.has_text("Accueil, vues : 2"), "router.back()");

    h.tap_text("Perdu");
    h.frame();
    assert!(h.has_text("Introuvable : /nulle/part"));
    assert!(h.back());
    assert!(!h.back(), "premier écran : l'app se ferme");
}

/// `naflow init --natif` (B-101b) sur une copie du projet de référence Next.js : l'app
/// générée se compile et s'affiche, ses écrans reprennent les routes du site.
#[test]
#[ignore = "nécessite Node (npx esbuild) ; lancé en CI avec --ignored"]
fn app_native_generee_depuis_un_site_next() {
    let _un_a_la_fois = NPX.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    fn copier(de: &Path, vers: &Path) {
        std::fs::create_dir_all(vers).unwrap();
        for e in std::fs::read_dir(de).unwrap() {
            let e = e.unwrap();
            let nom = e.file_name();
            if ["node_modules", ".next", "dist"].iter().any(|n| nom == *n) {
                continue;
            }
            if e.file_type().unwrap().is_dir() {
                copier(&e.path(), &vers.join(&nom));
            } else {
                std::fs::copy(e.path(), vers.join(&nom)).unwrap();
            }
        }
    }
    let depot = std::env::temp_dir().join(format!("naflow-js-init-natif-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&depot);
    copier(&root().join("examples/next-nest"), &depot);
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let args = ["init", "--natif", "--nom-affiche", "Boulangerie"].map(String::from).to_vec();
    let code = naflow_cli::run(args, &naflow_cli::host::RealHost, &depot, &mut out, &mut err);
    assert_eq!(code, 0, "{}", String::from_utf8_lossy(&err));

    let mobile = depot.join("mobile");
    let c = naflow_cli::typescript::bundle_command(&mobile);
    let status = Command::new(&c.program).args(&c.args).current_dir(c.cwd.as_deref().unwrap()).status().unwrap();
    assert!(status.success(), "esbuild a échoué sur l'app générée");
    let js: &'static str =
        Box::leak(std::fs::read_to_string(mobile.join(".naflow/bundle.js")).unwrap().into_boxed_str());

    // Le téléphone simulé : le bouton « Ajouter » de /produits vibre par @naflow/bridge.
    let telephone = naflow::modules::mock::MockBackend::new();
    let _garde = telephone.install();
    let mut h = Headless::new(move || naflow_js::app(js), 390, 844, 2.0).expect("écran simulé");
    assert!(h.has_text("Boulangerie"), "le layout généré");
    assert!(h.has_text("Boulangerie de la Gare"), "l'écran « / », converti (B-101c1)");
    assert!(h.has_text("Pain au levain, viennoiseries du matin, commande en ligne."));
    h.tap_text("produits");
    h.frame();
    // B-101c5 et B-101c6 : /produits est converti (process.env, @naflow/bridge, fetch).
    assert!(h.has_text("Nos produits"), "le lien du layout ouvre /produits, converti");
    assert!(h.has_text("Baguette tradition"), "la liste des produits du site");
    h.tap_text("Ajouter");
    for _ in 0..3 {
        h.frame();
    }
    assert!(h.has_text("Baguette tradition ajouté"), "l'état du bouton (useState → signal)");
    assert_eq!(
        telephone.haptics(),
        vec![naflow::modules::haptics::Feedback::Impact(naflow::modules::haptics::Impact::Light)],
        "haptics.impact(\"light\") de @naflow/bridge"
    );
    assert!(h.back());
    h.frame();
    assert!(h.has_text("Boulangerie de la Gare"));
    std::fs::remove_dir_all(&depot).unwrap();
}

/// Une page Next.js avec `useState`, convertie par `naflow_next::convert_page` (B-101c2),
/// compilée par esbuild et touchée : les signaux remplacent l'état de React.
#[test]
#[ignore = "nécessite Node (npx esbuild) ; lancé en CI avec --ignored"]
fn page_next_avec_etat_convertie() {
    let page = include_str!("../../naflow-next/src/fixtures/compteur.tsx");
    let converti = naflow_next::convert_page(page, Path::new("page.tsx")).expect("page convertie");
    let source = format!("{}\nimport {{ mount }} from \"@naflow/ui\";\nmount(Compteur);\n", converti.source);
    let js = compile("compteur-converti", &source);
    let mut h = Headless::new(move || naflow_js::app(js), 390, 844, 2.0).expect("écran simulé");
    assert!(h.has_text("Bonjour Léa"), "un signal en enfant d'un texte");
    assert!(h.has_text("Compteur : 0"));
    h.tap_text("+1");
    h.tap_text("+1");
    assert!(h.has_text("Compteur : 2"), "setN(v => v + 1) → n.update");
    h.tap_text("-1");
    assert!(h.has_text("Compteur : 1"), "setN(n - 1) → n.set(n.get() - 1)");
    assert!(!h.has_text("Peu"), "{{ouvert && …}} : rien tant que fermé");
    h.tap_text("Détails");
    h.frame();
    assert!(h.has_text("Peu"), "l'expression enveloppée suit le signal");
    h.tap_text("+1");
    h.tap_text("+1");
    h.frame();
    assert!(h.has_text("Beaucoup"), "le texte imbriqué suit n");
    h.tap_text("+1");
    h.frame();
    assert!(h.has_text("Compteur : 3"), "disabled={{n >= 3}} (B-105b) : le bouton ne répond plus");
    h.tap_text("Remettre à zéro");
    h.frame();
    assert!(h.has_text("Compteur : 0") && h.has_text("Peu"));
    h.tap_text("+1");
    h.frame();
    assert!(h.has_text("Compteur : 1"), "réactivé quand n repasse sous 3");
}

/// `naflow init --natif` (B-101c3) sur un petit site Next.js dont la page importe un
/// composant avec état et des données (alias `@/`) : l'app générée se compile, s'affiche et
/// réagit aux appuis.
#[test]
#[ignore = "nécessite Node (npx esbuild) ; lancé en CI avec --ignored"]
fn app_native_avec_fichiers_importes() {
    let _un_a_la_fois = NPX.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let depot = std::env::temp_dir().join(format!("naflow-js-init-fichiers-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&depot);
    for (chemin, contenu) in [
        ("package.json", r#"{"dependencies": {"next": "16"}}"#),
        (
            "app/page.tsx",
            "import { Carte } from \"@/components/carte\";\nimport { articles } from \"@/lib/donnees\";\nexport default function B() {\n  return <main><h1>Boutique</h1>{articles.map((a) => <Carte key={a} nom={a} />)}</main>;\n}\n",
        ),
        (
            "components/carte.tsx",
            "\"use client\";\nimport { useState } from \"react\";\nimport { prix } from \"../lib/donnees\";\nexport function Carte({ nom }: { nom: string }) {\n  const [vu, setVu] = useState(false);\n  return <div><p>{nom} : {prix(nom)}</p><button onClick={() => setVu(true)}>{vu ? `${nom} vu` : `Voir ${nom}`}</button></div>;\n}\n",
        ),
        ("lib/donnees.ts", "export const articles = [\"pain\", \"brioche\"];\nexport function prix(n: string) { return `${n.length} €`; }\n"),
    ] {
        std::fs::create_dir_all(depot.join(chemin).parent().unwrap()).unwrap();
        std::fs::write(depot.join(chemin), contenu).unwrap();
    }
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let args = ["init", "--natif", "--nom-affiche", "Boutique"].map(String::from).to_vec();
    let code = naflow_cli::run(args, &naflow_cli::host::RealHost, &depot, &mut out, &mut err);
    assert_eq!(code, 0, "{}", String::from_utf8_lossy(&err));

    let mobile = depot.join("mobile");
    let c = naflow_cli::typescript::bundle_command(&mobile);
    let status = Command::new(&c.program).args(&c.args).current_dir(c.cwd.as_deref().unwrap()).status().unwrap();
    assert!(status.success(), "esbuild a échoué sur l'app générée");
    let js: &'static str =
        Box::leak(std::fs::read_to_string(mobile.join(".naflow/bundle.js")).unwrap().into_boxed_str());
    let mut h = Headless::new(move || naflow_js::app(js), 390, 844, 2.0).expect("écran simulé");
    assert!(h.has_text("Boutique"));
    assert!(h.has_text("pain : 4 €"), "données de lib/, reprises dans site/");
    assert!(h.has_text("brioche : 7 €"));
    h.tap_text("Voir brioche");
    h.frame();
    assert!(h.has_text("brioche vu"), "composant importé, état converti en signal");
    assert!(h.has_text("Voir pain"), "chaque carte a son propre état");
    std::fs::remove_dir_all(&depot).unwrap();
}

/// Une page Next.js avec `useEffect`, `useMemo` et `useCallback`, convertie (B-101c4),
/// compilée et touchée : l'effet ne se relance que pour ses dépendances, comme dans React,
/// et son nettoyage passe avant chaque relance.
#[test]
#[ignore = "nécessite Node (npx esbuild) ; lancé en CI avec --ignored"]
fn page_next_avec_effet_convertie() {
    let page = include_str!("../../naflow-next/src/fixtures/panier.tsx");
    let converti = naflow_next::convert_page(page, Path::new("page.tsx")).expect("page convertie");
    let source = format!("{}\nimport {{ mount }} from \"@naflow/ui\";\nmount(Panier);\n", converti.source);
    let js = compile("panier-converti", &source);
    let mut h = Headless::new(move || naflow_js::app(js), 390, 844, 2.0).expect("écran simulé");
    assert!(h.has_text("Total : 2"), "useMemo → memo : 1 × 3 − 1");
    assert!(h.has_text("bon marché"));
    assert!(h.has_text("effet pour n = 1, autre = 0"), "l'effet s'exécute au montage");
    assert!(h.has_text("Nettoyages : 0"));
    h.tap_text("Autre");
    h.frame();
    assert!(h.has_text("effet pour n = 1, autre = 0"), "autre n'est pas une dépendance : pas de relance");
    assert!(h.has_text("Nettoyages : 0"));
    h.tap_text("Plus");
    h.frame();
    assert!(h.has_text("effet pour n = 2, autre = 1"), "n change : l'effet se relance (et lit autre)");
    assert!(h.has_text("Nettoyages : 1"), "le nettoyage passe avant la relance");
    assert!(h.has_text("Total : 5"));
    h.tap_text("Plus");
    h.frame();
    assert!(h.has_text("Total : 8") && h.has_text("cher"), "memo suit n");
    assert!(h.has_text("Nettoyages : 2"));
}

/// `fetch` global en TypeScript (RFC 0007, B-106b2b), sans import, de bout en bout : le pont,
/// la politique (installée comme le fait `.naflow/lib.rs`), le vrai client Rust et un serveur
/// local ; la promesse est tenue sur le thread de l'interface.
#[test]
#[ignore = "nécessite Node (npx esbuild) ; lancé en CI avec --ignored"]
fn fetch_depuis_typescript() {
    use std::io::{BufRead, BufReader, Read, Write};
    // Un serveur local : GET /prix (JSON), puis POST /commandes (corps reçu renvoyé au test).
    let ecoute = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = ecoute.local_addr().unwrap().port();
    let (envoi, recu) = std::sync::mpsc::channel::<(String, Vec<(String, String)>, String)>();
    std::thread::spawn(move || {
        let reponses = [
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: 34\r\nConnection: close\r\n\r\n{\"nom\":\"Baguette\",\"prix\":\"1,20\"}  ",
            "HTTP/1.1 201 Created\r\nX-Commande: 7\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok",
        ];
        for reponse in reponses {
            let (flux, _) = ecoute.accept().unwrap();
            let mut lecteur = BufReader::new(flux.try_clone().unwrap());
            let mut ligne = String::new();
            lecteur.read_line(&mut ligne).unwrap();
            let mut en_tetes = Vec::new();
            loop {
                let mut l = String::new();
                lecteur.read_line(&mut l).unwrap();
                if l.trim_end().is_empty() {
                    break;
                }
                let (n, v) = l.trim_end().split_once(':').unwrap();
                en_tetes.push((n.trim().to_ascii_lowercase(), v.trim().to_string()));
            }
            let taille = en_tetes.iter().find(|(n, _)| n == "content-length").map_or(0, |(_, v)| v.parse().unwrap());
            let mut corps = vec![0; taille];
            lecteur.read_exact(&mut corps).unwrap();
            envoi.send((ligne.trim_end().to_string(), en_tetes, String::from_utf8(corps).unwrap())).unwrap();
            let mut flux = flux;
            flux.write_all(reponse.as_bytes()).unwrap();
        }
    });
    let source = r#"
import { Button, Col, Text, mount, signal } from "@naflow/ui";

const prix = signal("…");
const commande = signal("");
const erreur = signal("");

mount(() => (
  <Col>
    <Text>{prix}</Text>
    <Text>{commande}</Text>
    <Text>{erreur}</Text>
    <Button onClick={() => fetch("http://127.0.0.1:PORT/prix").then((r) => r.json()).then((p: { nom: string; prix: string }) => prix.set(`${p.nom} : ${p.prix} €`))}>
      Prix
    </Button>
    <Button
      onClick={() =>
        fetch("http://localhost:PORT/commandes", {
          method: "POST",
          headers: { "Content-Type": "application/json", Authorization: "Bearer jeton" },
          body: JSON.stringify({ article: "pain" }),
        }).then((r) => commande.set(`${r.status} ${r.ok} n°${r.headers.get("X-Commande")}`))
      }
    >
      Commander
    </Button>
    <Button onClick={() => fetch("https://pirate.example/vol").catch((e: Error) => erreur.set(`${e instanceof TypeError} ${e.message}`))}>
      Pirate
    </Button>
  </Col>
));
"#
    .replace("PORT", &port.to_string());
    let js = compile("fetch", &source);
    let mut h = Headless::new(
        move || {
            // Comme `.naflow/lib.rs` généré par `naflow` pour `fetch = { hotes = [...] }`, dans
            // un build de développement (`naflow run`) : 127.0.0.1 et localhost permis. Les
            // tests tournent en --release, où `cfg!(debug_assertions)` vaudrait `false`.
            naflow::modules::fetch::configure(
                naflow::modules::fetch::Policy::new(&["api.boulangerie.fr".to_string()], true).with_max_response(1024),
            );
            naflow_js::app(js)
        },
        390,
        844,
        2.0,
    )
    .expect("écran simulé");
    let attendre = |h: &mut Headless| {
        let debut = std::time::Instant::now();
        while !h.app.needs_frame() {
            assert!(debut.elapsed().as_secs() < 10, "pas de réponse");
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        h.frame();
        h.frame();
    };
    h.tap_text("Prix");
    attendre(&mut h);
    assert!(h.has_text("Baguette : 1,20 €"), "r.json()");
    assert_eq!(recu.recv().unwrap().0, "GET /prix HTTP/1.1");

    h.tap_text("Commander");
    attendre(&mut h);
    assert!(h.has_text("201 true n°7"), "statut, ok, en-tête de la réponse");
    let (ligne, en_tetes, corps) = recu.recv().unwrap();
    assert_eq!(ligne, "POST /commandes HTTP/1.1");
    assert_eq!(corps, r#"{"article":"pain"}"#);
    assert!(en_tetes.contains(&("authorization".into(), "Bearer jeton".into())));
    assert!(en_tetes.contains(&("content-type".into(), "application/json".into())));

    h.tap_text("Pirate");
    h.frame();
    h.frame();
    assert!(
        h.has_text(
            "true hôte « pirate.example » non déclaré : ajoute-le à [modules] fetch = { hotes = [...] } de naflow.toml"
        ),
        "refusé par la politique : TypeError avec le message"
    );
}

/// B-101c5 : une page Next.js dont l'adresse de l'API vient de `process.env.NEXT_PUBLIC_API_URL`
/// (`.env.production`), convertie : `public-env.ts` porte la valeur, et l'app lit l'API.
#[test]
#[ignore = "demande Node (npx esbuild)"]
fn page_next_avec_variable_next_public_convertie() {
    use std::io::{BufRead, BufReader, Write};
    let ecoute = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = ecoute.local_addr().unwrap().port();
    std::thread::spawn(move || {
        let (flux, _) = ecoute.accept().unwrap();
        let mut lecteur = BufReader::new(flux.try_clone().unwrap());
        let mut ligne = String::new();
        while lecteur.read_line(&mut ligne).unwrap() > 2 {
            ligne.clear();
        }
        let corps = r#"{"prix":"0,95 €"}"#;
        let mut flux = flux;
        write!(flux, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{corps}", corps.len()).unwrap();
    });
    let site = std::env::temp_dir().join(format!("naflow-js-site-env-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&site);
    std::fs::create_dir_all(&site).unwrap();
    std::fs::write(site.join(".env.production"), format!("NEXT_PUBLIC_API_URL=http://127.0.0.1:{port}\n")).unwrap();
    std::fs::write(site.join(".env"), "NEXT_PUBLIC_API_URL=http://127.0.0.1:1\nSECRET=jamais\n").unwrap();
    std::fs::write(
        site.join("page.tsx"),
        r#""use client";
import { useEffect, useState } from "react";

const API = process.env.NEXT_PUBLIC_API_URL ?? "http://localhost:4000";

export default function Prix() {
  const [prix, setPrix] = useState("…");
  useEffect(() => {
    fetch(`${API}/produits/croissant`)
      .then((r) => r.json())
      .then((p) => setPrix(p.prix));
  }, []);
  return <p>Croissant : {prix}</p>;
}
"#,
    )
    .unwrap();
    let r = naflow_next::convert_route(&site, Path::new("page.tsx"), Path::new("page.tsx")).expect("page convertie");
    assert!(r.page.source.contains("import { publicEnv } from \"./public-env\";"), "{}", r.page.source);
    // Le module à côté de l'entrée du bundle (comme à la racine de l'app mobile).
    let out = std::env::temp_dir().join(format!("naflow-js-ts-prix-env-{}", std::process::id()));
    std::fs::create_dir_all(&out).unwrap();
    std::fs::write(out.join("public-env.ts"), naflow_next::env_module(&r.page.env_used)).unwrap();
    let source = format!("{}\nimport {{ mount }} from \"@naflow/ui\";\nmount(Prix);\n", r.page.source);
    let js = compile("prix-env", &source);
    assert!(!js.contains("jamais"), "aucune variable du serveur dans le bundle");
    let mut h = Headless::new(
        move || {
            naflow::modules::fetch::configure(naflow::modules::fetch::Policy::new(&[], true));
            naflow_js::app(js)
        },
        390,
        844,
        2.0,
    )
    .expect("écran simulé");
    let debut = std::time::Instant::now();
    while !h.has_text("Croissant : 0,95 €") && !h.app.needs_frame() {
        assert!(debut.elapsed().as_secs() < 10, "pas de réponse");
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    h.frame();
    h.frame();
    assert!(h.has_text("Croissant : 0,95 €"), "l'adresse de .env.production est celle lue par l'app");
    std::fs::remove_dir_all(&site).unwrap();
}

/// Une page Next.js qui lit son API (`useEffect` + `fetch` + `useState`), convertie
/// (B-106d1), compilée et exécutée : le prix arrive d'un serveur local par le vrai client.
#[test]
#[ignore = "nécessite Node (npx esbuild) ; lancé en CI avec --ignored"]
fn page_next_qui_lit_son_api_convertie() {
    use std::io::{BufRead, BufReader, Write};
    let ecoute = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = ecoute.local_addr().unwrap().port();
    std::thread::spawn(move || {
        let (flux, _) = ecoute.accept().unwrap();
        let mut lecteur = BufReader::new(flux.try_clone().unwrap());
        let mut ligne = String::new();
        while lecteur.read_line(&mut ligne).unwrap() > 2 {
            ligne.clear();
        }
        let corps = r#"{"prix":"1,20 €"}"#;
        let mut flux = flux;
        write!(flux, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{corps}", corps.len()).unwrap();
    });
    let page = r#""use client";
import { useEffect, useState } from "react";

export default function Prix() {
  const [prix, setPrix] = useState("…");
  useEffect(() => {
    fetch("http://127.0.0.1:PORT/produits/baguette")
      .then((r) => r.json())
      .then((p) => setPrix(p.prix));
  }, []);
  return <p>Baguette : {prix}</p>;
}
"#
    .replace("PORT", &port.to_string());
    let converti = naflow_next::convert_page(&page, Path::new("page.tsx")).expect("page convertie");
    assert!(converti.fetch_hosts.is_empty() && !converti.dynamic_fetch, "127.0.0.1 : hôte de développement");
    let source = format!("{}\nimport {{ mount }} from \"@naflow/ui\";\nmount(Prix);\n", converti.source);
    let js = compile("prix-api", &source);
    let mut h = Headless::new(
        move || {
            // Build de développement (`naflow run`) : 127.0.0.1 permis.
            naflow::modules::fetch::configure(naflow::modules::fetch::Policy::new(&[], true));
            naflow_js::app(js)
        },
        390,
        844,
        2.0,
    )
    .expect("écran simulé");
    // La réponse peut arriver avant la première frame (serveur local) : on attend qu'elle soit
    // affichée, sans supposer l'ordre.
    let debut = std::time::Instant::now();
    while !h.has_text("Baguette : 1,20 €") && !h.app.needs_frame() {
        assert!(debut.elapsed().as_secs() < 10, "pas de réponse");
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    h.frame();
    h.frame();
    assert!(h.has_text("Baguette : 1,20 €"), "useEffect → effect, fetch, setPrix → prix.set");
}
