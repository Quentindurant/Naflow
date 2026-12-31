use super::*;

/// Un projet Next.js de test : `(chemin, contenu)`.
fn projet(nom: &str, fichiers: &[(&str, &str)]) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("naflow-next-{nom}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    for (chemin, contenu) in fichiers {
        let chemin = dir.join(chemin);
        std::fs::create_dir_all(chemin.parent().unwrap()).unwrap();
        std::fs::write(chemin, contenu).unwrap();
    }
    dir
}

fn verdicts(report: &Report) -> Vec<(&str, Verdict)> {
    report.routes.iter().map(|r| (r.path.as_str(), r.verdict)).collect()
}

fn causes(report: &Report, path: &str) -> Vec<Cause> {
    report.route(path).unwrap().reasons.iter().map(|r| r.cause.clone()).collect()
}

const PAGE: &str = "export default function Page() { return <p>ok</p>; }\n";

#[test]
fn projet_de_reference_next_nest() {
    // Le verdict attendu pour chaque route est écrit dans examples/next-nest/README.md.
    let web = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/next-nest/apps/web");
    let report = analyze(&web).unwrap();
    assert_eq!(report.app_dir, Some(PathBuf::from("app")));
    assert_eq!(report.pages_dir, None);
    assert_eq!(
        verdicts(&report),
        [
            ("/", Verdict::Embarquee),
            ("/api/sante", Verdict::Serveur),
            ("/commandes/[id]", Verdict::Connectee),
            ("/compte", Verdict::Connectee),
            ("/contact", Verdict::Connectee),
            ("/produits", Verdict::Embarquee),
            ("/produits/[id]", Verdict::Embarquee),
        ]
    );
    let compte = &report.route("/compte").unwrap().reasons;
    assert_eq!(compte.len(), 1);
    assert_eq!(compte[0].cause, Cause::RequestApi("cookies"));
    assert_eq!((compte[0].file.as_path(), compte[0].line), (Path::new("app/compte/page.tsx"), 5));
    assert_eq!(causes(&report, "/commandes/[id]"), [Cause::DynamicSegment("[id]".into())]);
    let contact = &report.route("/contact").unwrap().reasons;
    assert_eq!(contact[0].cause, Cause::ServerAction);
    assert_eq!(
        (contact[0].file.as_path(), contact[0].line),
        (Path::new("app/contact/page.tsx"), 1),
        "ligne de l'import"
    );
    let texte = report.to_string();
    assert!(texte.contains("↳ `cookies()` dépend de la requête — app/compte/page.tsx:5"), "{texte}");
    assert!(texte.ends_with("3 embarquée(s), 3 connectée(s), 1 route(s) API sur le serveur"), "{texte}");
    // Le client `prix.tsx` appelle l'API NestJS par fetch : la page reste embarquée.
}

#[test]
fn appels_dans_les_commentaires_et_chaines_ignores() {
    let dir = projet(
        "commentaires",
        &[(
            "app/page.tsx",
            "// cookies() n'est pas appelé ici\nconst texte = \"headers()\";\nexport default function P() { return <p>{texte}</p>; }\n",
        )],
    );
    assert_eq!(verdicts(&analyze(&dir).unwrap()), [("/", Verdict::Embarquee)]);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn alias_composants_et_layouts_suivis() {
    let dir = projet(
        "imports",
        &[
            // `headers` renommé, appelé dans un composant importé par l'alias `@/`.
            ("src/app/layout.tsx", "export default function L({ children }) { return children; }\n"),
            ("src/app/page.tsx", "import { Entete } from \"@/components/entete\";\nexport default function P() { return <Entete />; }\n"),
            ("src/components/entete.tsx", "import { headers as h } from \"next/headers\";\nexport async function Entete() {\n  const ua = (await h()).get(\"user-agent\");\n  return <p>{ua}</p>;\n}\n"),
            // Un layout qui lit un cookie rend connectées toutes ses pages.
            ("src/app/(compte)/layout.tsx", "import { cookies } from 'next/headers';\nexport default async function L({ children }) { await cookies(); return children; }\n"),
            ("src/app/(compte)/profil/page.tsx", PAGE),
            // Un composant client qui appellerait `cookies` (impossible) ne compte pas.
            ("src/app/aide/page.tsx", "import { Bouton } from './bouton';\nexport default function P() { return <Bouton />; }\n"),
            ("src/app/aide/bouton.tsx", "\"use client\";\nimport { cookies } from 'next/headers';\nexport function Bouton() { return <button onClick={() => cookies()}>x</button>; }\n"),
        ],
    );
    let report = analyze(&dir).unwrap();
    assert_eq!(report.app_dir, Some(PathBuf::from("src/app")));
    assert_eq!(
        verdicts(&report),
        [("/", Verdict::Connectee), ("/aide", Verdict::Embarquee), ("/profil", Verdict::Connectee)],
        "le groupe (compte) n'apparaît pas dans l'adresse"
    );
    let accueil = &report.route("/").unwrap().reasons;
    assert_eq!(accueil[0].cause, Cause::RequestApi("headers"));
    assert_eq!((accueil[0].file.as_path(), accueil[0].line), (Path::new("src/components/entete.tsx"), 3));
    let profil = &report.route("/profil").unwrap().reasons;
    assert_eq!(profil[0].file, PathBuf::from("src/app/(compte)/layout.tsx"));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn configuration_du_segment() {
    let dir = projet(
        "config",
        &[
            ("app/direct/page.tsx", &format!("export const dynamic = 'force-dynamic';\n{PAGE}")),
            ("app/isr/page.tsx", &format!("export const revalidate = 60;\n{PAGE}")),
            ("app/jamais/page.tsx", &format!("export const revalidate = false;\n{PAGE}")),
            // `force-static` : cookies() et searchParams rendent des valeurs vides au build.
            (
                "app/statique/page.tsx",
                "import { cookies } from 'next/headers';\nexport const dynamic = 'force-static';\nexport default async function P({ searchParams }) { await cookies(); return null; }\n",
            ),
            ("app/recherche/page.tsx", "export default async function P({ searchParams }) { return <p>{(await searchParams).q}</p>; }\n"),
            ("app/props/page.tsx", "export default async function P(props) { const q = (await props.searchParams).q; return q; }\n"),
        ],
    );
    let report = analyze(&dir).unwrap();
    assert_eq!(causes(&report, "/direct"), [Cause::ForceDynamic]);
    assert_eq!(causes(&report, "/isr"), [Cause::Revalidate("60".into())]);
    assert_eq!(report.route("/jamais").unwrap().verdict, Verdict::Embarquee);
    assert_eq!(report.route("/statique").unwrap().verdict, Verdict::Embarquee);
    assert_eq!(causes(&report, "/recherche"), [Cause::SearchParams]);
    assert_eq!(causes(&report, "/props"), [Cause::SearchParams]);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn segments_dynamiques_et_generate_static_params() {
    let dir = projet(
        "segments",
        &[
            // Paramètres fournis par le layout du segment.
            ("app/blog/[slug]/layout.tsx", "export async function generateStaticParams() { return [{ slug: 'a' }]; }\nexport default function L({ children }) { return children; }\n"),
            ("app/blog/[slug]/page.tsx", PAGE),
            // Fourre-tout sans paramètres ; fonction fléchée exportée.
            ("app/docs/[...chemin]/page.tsx", PAGE),
            ("app/tags/[tag]/page.tsx", &format!("export const generateStaticParams = () => [{{ tag: 'pain' }}];\n{PAGE}")),
            // Deux segments, un seul couvert par la page… qui couvre les deux.
            ("app/[pays]/[ville]/page.tsx", &format!("export function generateStaticParams() {{ return []; }}\n{PAGE}")),
            // Dossiers privés et emplacements parallèles : pas des adresses.
            ("app/_outils/page.tsx", PAGE),
            ("app/@modal/page.tsx", PAGE),
        ],
    );
    let report = analyze(&dir).unwrap();
    assert_eq!(
        verdicts(&report),
        [
            ("/[pays]/[ville]", Verdict::Embarquee),
            ("/blog/[slug]", Verdict::Embarquee),
            ("/docs/[...chemin]", Verdict::Connectee),
            ("/tags/[tag]", Verdict::Embarquee),
        ]
    );
    assert_eq!(causes(&report, "/docs/[...chemin]"), [Cause::DynamicSegment("[...chemin]".into())]);
    assert!(report.notes.iter().any(|n| n.contains("@modal") && n.contains("parallèle")), "{:?}", report.notes);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn actions_serveur_routes_api_et_remarques() {
    let dir = projet(
        "actions",
        &[
            // Action déclarée dans la page.
            (
                "app/note/page.tsx",
                "export default function P() {\n  async function noter(f: FormData) {\n    'use server';\n    console.log(f);\n  }\n  return <form action={noter} />;\n}\n",
            ),
            // Action importée par un composant client.
            ("app/vote/page.tsx", "import { Vote } from './vote';\nexport default function P() { return <Vote />; }\n"),
            ("app/vote/vote.tsx", "'use client';\nimport { voter } from '../../lib/actions';\nexport function Vote() { return <button onClick={() => voter()}>+1</button>; }\n"),
            ("lib/actions.ts", "'use server';\nexport async function voter() {}\n"),
            ("app/api/[id]/route.ts", "export function GET() { return Response.json({}); }\n"),
            ("middleware.ts", "export function middleware() {}\n"),
            ("pages/ancien.tsx", PAGE),
        ],
    );
    let report = analyze(&dir).unwrap();
    assert_eq!(
        verdicts(&report),
        [
            ("/ancien", Verdict::Embarquee),
            ("/api/[id]", Verdict::Serveur),
            ("/note", Verdict::Connectee),
            ("/vote", Verdict::Connectee)
        ],
        "app/ et pages/ ensemble"
    );
    let note = &report.route("/note").unwrap().reasons;
    assert_eq!((note[0].cause.clone(), note[0].line), (Cause::ServerAction, 2));
    let vote = &report.route("/vote").unwrap().reasons;
    assert_eq!((vote[0].file.as_path(), vote[0].line), (Path::new("app/vote/vote.tsx"), 2));
    assert!(report.notes.iter().any(|n| n.starts_with("middleware.ts")), "{:?}", report.notes);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn fichier_illisible_et_projet_sans_app() {
    let dir = projet("illisible", &[("app/page.tsx", "export default function ( {\n")]);
    let report = analyze(&dir).unwrap();
    assert!(matches!(causes(&report, "/")[0], Cause::Unreadable(_)), "connectée par prudence");
    std::fs::remove_dir_all(&dir).unwrap();

    let vide = projet("vide", &[("README.md", "")]);
    let e = analyze(&vide).unwrap_err().to_string();
    assert!(e.contains("pas de dossier app/ ni pages/"), "{e}");
    std::fs::remove_dir_all(&vide).unwrap();
}

#[test]
fn pages_router() {
    let dir = projet(
        "pages",
        &[
            ("src/pages/index.tsx", PAGE),
            // Fichiers spéciaux : pas des routes.
            ("src/pages/_app.tsx", "export default function App({ Component, pageProps }) { return <Component {...pageProps} />; }\n"),
            ("src/pages/_document.tsx", PAGE),
            ("src/pages/404.tsx", PAGE),
            // getStaticProps sans revalidate : généré au build.
            ("src/pages/a-propos.tsx", &format!("export async function getStaticProps() {{ return {{ props: {{}} }}; }}\n{PAGE}")),
            // Régénération (ISR).
            (
                "src/pages/blog/index.tsx",
                &format!("export const getStaticProps = async () => ({{\n  props: {{}},\n  revalidate: 60,\n}});\n{PAGE}"),
            ),
            // Segment dynamique avec getStaticPaths ; sans données (optimisation statique
            // automatique : générée au build, comme le montre `next build`).
            (
                "src/pages/blog/[slug].tsx",
                &format!("export async function getStaticPaths() {{ return {{ paths: [], fallback: false }}; }}\nexport async function getStaticProps() {{ return {{ props: {{}}, revalidate: false }}; }}\n{PAGE}"),
            ),
            ("src/pages/commandes/[id].tsx", PAGE),
            // Rendu à chaque requête, y compris réexporté.
            ("src/pages/compte.tsx", &format!("{PAGE}export async function getServerSideProps() {{ return {{ props: {{}} }}; }}\n")),
            ("src/pages/panier.tsx", &format!("{PAGE}export {{ getServerSideProps }} from '../lib/session';\n")),
            ("src/pages/ancien.tsx", "function P() { return null; }\nP.getInitialProps = async () => ({});\nexport default P;\n"),
            ("src/pages/api/sante.ts", "export default function handler(req, res) { res.json({}); }\n"),
            ("src/pages/api/v1/[...route].ts", "export default function handler(req, res) { res.end(); }\n"),
        ],
    );
    let report = analyze(&dir).unwrap();
    assert_eq!((report.app_dir.clone(), report.pages_dir.clone()), (None, Some(PathBuf::from("src/pages"))));
    assert_eq!(
        verdicts(&report),
        [
            ("/", Verdict::Embarquee),
            ("/404", Verdict::Embarquee),
            ("/a-propos", Verdict::Embarquee),
            ("/ancien", Verdict::Connectee),
            ("/api/sante", Verdict::Serveur),
            ("/api/v1/[...route]", Verdict::Serveur),
            ("/blog", Verdict::Connectee),
            ("/blog/[slug]", Verdict::Embarquee),
            ("/commandes/[id]", Verdict::Embarquee),
            ("/compte", Verdict::Connectee),
            ("/panier", Verdict::Connectee),
        ]
    );
    let blog = &report.route("/blog").unwrap().reasons;
    assert_eq!((blog[0].cause.clone(), blog[0].line), (Cause::Revalidate("60".into()), 3));
    let compte = &report.route("/compte").unwrap().reasons;
    assert_eq!((compte[0].cause.clone(), compte[0].line), (Cause::GetServerSideProps, 2));
    assert_eq!(causes(&report, "/panier"), [Cause::GetServerSideProps]);
    let ancien = &report.route("/ancien").unwrap().reasons;
    assert_eq!((ancien[0].cause.clone(), ancien[0].line), (Cause::GetInitialProps, 2));
    let texte = report.to_string();
    assert!(texte.contains("`getServerSideProps` : rendue à chaque requête — src/pages/compte.tsx:2"), "{texte}");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn get_initial_props_dans_app_rend_tout_connecte() {
    let dir = projet(
        "pages-app",
        &[
            (
                "pages/_app.tsx",
                "import App from 'next/app';\nexport default class MonApp extends App {\n  static async getInitialProps(ctx) { return App.getInitialProps(ctx); }\n}\n",
            ),
            ("pages/index.tsx", PAGE),
            ("pages/api/x.ts", "export default function h(req, res) {}\n"),
        ],
    );
    let report = analyze(&dir).unwrap();
    assert_eq!(verdicts(&report), [("/", Verdict::Connectee), ("/api/x", Verdict::Serveur)]);
    let accueil = &report.route("/").unwrap().reasons;
    assert_eq!(
        (accueil[0].cause.clone(), accueil[0].file.as_path(), accueil[0].line),
        (Cause::GetInitialProps, Path::new("pages/_app.tsx"), 3)
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn alias_de_tsconfig_avec_commentaires_et_extends() {
    let dir = projet(
        "tsconfig",
        &[
            // Configuration de base, étendue par le projet ; commentaires et virgules finales.
            (
                "tsconfig.base.json",
                "{\n  // alias du projet\n  \"compilerOptions\": {\n    \"baseUrl\": \"./src\", /* racine des alias */\n    \"paths\": {\n      \"~/*\": [\"./*\"],\n      \"#session\": [\"./lib/session.ts\"],\n    },\n  },\n}\n",
            ),
            ("tsconfig.json", "{ \"extends\": \"./tsconfig.base\", \"include\": [\"src\"] }\n"),
            ("src/app/page.tsx", "import { Entete } from \"~/components/entete\";\nexport default function P() { return <Entete />; }\n"),
            ("src/components/entete.tsx", "import { lire } from \"#session\";\nexport function Entete() { return <p>{lire()}</p>; }\n"),
            ("src/lib/session.ts", "import { cookies } from 'next/headers';\nexport async function lire() {\n  return (await cookies()).get('s');\n}\n"),
            // `@/` n'est pas déclaré ici : il n'est pas suivi (pas de devinette).
            ("src/app/autre/page.tsx", "import { lire } from \"@/lib/session\";\nexport default function P() { return null; }\n"),
        ],
    );
    let report = analyze(&dir).unwrap();
    let accueil = &report.route("/").unwrap().reasons;
    assert_eq!(accueil.len(), 1, "{accueil:?}");
    assert_eq!(accueil[0].cause, Cause::RequestApi("cookies"));
    assert_eq!((accueil[0].file.as_path(), accueil[0].line), (Path::new("src/lib/session.ts"), 3));
    assert_eq!(report.route("/autre").unwrap().verdict, Verdict::Embarquee);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn paquets_du_monorepo_suivis() {
    let racine = projet(
        "monorepo",
        &[
            ("package.json", r#"{"private": true, "workspaces": ["apps/*", "packages/*"]}"#),
            ("packages/ui/package.json", r#"{"name": "@acme/ui", "exports": {".": {"import": "./dist/index.js", "source": "./src/index.ts"}}}"#),
            ("packages/ui/src/index.ts", "export { Profil } from './profil';\nexport { Bouton } from './bouton';\n"),
            ("packages/ui/src/profil.tsx", "import { headers } from 'next/headers';\nexport async function Profil() {\n  await headers();\n  return null;\n}\n"),
            ("packages/ui/src/bouton.tsx", "export function Bouton() { return <button />; }\n"),
            ("packages/outils/package.json", r#"{"name": "@acme/outils", "main": "index.js"}"#),
            ("packages/outils/actions.ts", "'use server';\nexport async function enregistrer() {}\n"),
            ("apps/web/package.json", r#"{"name": "web", "dependencies": {"next": "16"}}"#),
            ("apps/web/app/page.tsx", "import { Profil } from \"@acme/ui\";\nexport default function P() { return <Profil />; }\n"),
            ("apps/web/app/note/page.tsx", "import { enregistrer } from \"@acme/outils/actions\";\nexport default function P() { return <form action={enregistrer} />; }\n"),
            ("apps/web/app/aide/page.tsx", "import { Bouton } from \"@acme/ui/src/bouton\";\nimport React from 'react';\nexport default function P() { return <Bouton />; }\n"),
        ],
    );
    let report = analyze(&racine.join("apps/web")).unwrap();
    assert_eq!(
        verdicts(&report),
        [("/", Verdict::Connectee), ("/aide", Verdict::Embarquee), ("/note", Verdict::Connectee)]
    );
    let accueil = &report.route("/").unwrap().reasons;
    // Fichier hors du projet : chemin relatif au projet, avec `..`.
    assert_eq!((accueil[0].file.as_path(), accueil[0].line), (Path::new("../../packages/ui/src/profil.tsx"), 3));
    assert_eq!(causes(&report, "/note"), [Cause::ServerAction]);
    std::fs::remove_dir_all(&racine).unwrap();
}

#[test]
fn jsonc_lu_comme_typescript() {
    let texte = "{\n  // commentaire \"avec guillemets\"\n  \"a\": \"http://x/*pas un commentaire*/\", /* bloc */\n  \"b\": [1, 2,],\n}";
    let json: serde_json::Value = serde_json::from_str(&resolve::strip_jsonc(texte)).unwrap();
    assert_eq!(json["a"], "http://x/*pas un commentaire*/");
    assert_eq!(json["b"], serde_json::json!([1, 2]));
}

/// Un dépôt non fiable dans `<temp>/<nom>/depot` (avec `.git`), et à côté, hors du dépôt,
/// un dossier `dehors` : rien de `dehors` ne doit être lu.
#[cfg(unix)]
fn depot_et_dehors(nom: &str, fichiers: &[(&str, &str)]) -> (PathBuf, PathBuf) {
    let base =
        projet(nom, &[("dehors/secret.ts", "import { cookies } from 'next/headers';\nexport const s = cookies();\n")]);
    let depot = base.join("depot");
    std::fs::create_dir_all(depot.join(".git")).unwrap();
    for (chemin, contenu) in fichiers {
        let chemin = depot.join(chemin);
        std::fs::create_dir_all(chemin.parent().unwrap()).unwrap();
        std::fs::write(chemin, contenu).unwrap();
    }
    (base, depot)
}

#[test]
#[cfg(unix)]
fn depot_non_fiable_rien_n_est_lu_hors_de_la_racine() {
    let (base, depot) = depot_et_dehors(
        "hors-racine",
        &[
            // Alias de tsconfig vers l'extérieur du dépôt.
            ("tsconfig.json", r#"{"compilerOptions": {"paths": {"@x/*": ["../dehors/*"], "@/*": ["./*"]}}}"#),
            ("app/alias/page.tsx", "import { s } from '@x/secret';\nexport default function P() { return null; }\n"),
            // Import relatif qui remonte au-dessus du dépôt.
            (
                "app/relatif/page.tsx",
                "import { s } from '../../../dehors/secret';\nexport default function P() { return null; }\n",
            ),
            // Lien symbolique (créé plus bas) vers l'extérieur, importé normalement.
            ("app/lien/page.tsx", "import { s } from '@/lib/lien';\nexport default function P() { return null; }\n"),
            ("app/sain/page.tsx", PAGE),
        ],
    );
    std::fs::create_dir_all(depot.join("lib")).unwrap();
    std::os::unix::fs::symlink(base.join("dehors/secret.ts"), depot.join("lib/lien.ts")).unwrap();
    // Dossier de routes en lien vers l'extérieur : ni parcouru, ni lu.
    std::fs::create_dir_all(base.join("dehors/routes")).unwrap();
    std::fs::write(base.join("dehors/routes/page.tsx"), PAGE).unwrap();
    std::os::unix::fs::symlink(base.join("dehors/routes"), depot.join("app/piege")).unwrap();

    let report = analyze(&depot).unwrap();
    assert_eq!(
        verdicts(&report),
        [
            ("/alias", Verdict::Connectee),
            ("/lien", Verdict::Connectee),
            ("/relatif", Verdict::Connectee),
            ("/sain", Verdict::Embarquee),
        ],
        "/piege absent"
    );
    for (route, import) in [("/alias", "@x/secret"), ("/relatif", "../../../dehors/secret"), ("/lien", "@/lib/lien")] {
        // Classée connectée par prudence, sans avoir lu le fichier (pas de `cookies()` trouvé).
        assert_eq!(causes(&report, route), [Cause::OutsideProject(import.into())], "{route}");
    }
    assert!(
        report.notes.iter().any(|n| n.contains("app/piege") && n.contains("lien symbolique")),
        "{:?}",
        report.notes
    );
    std::fs::remove_dir_all(&base).unwrap();
}

#[test]
#[cfg(unix)]
fn configuration_hors_du_depot_ignoree() {
    let (base, depot) = depot_et_dehors(
        "config-hors",
        &[
            // `extends` vers l'extérieur : ignoré, la convention `@/` s'applique.
            ("apps/web/tsconfig.json", r#"{"extends": "../../../dehors/base.json"}"#),
            ("apps/web/app/page.tsx", "import { Pied } from '@/composants/pied';\nimport { s } from '@acme/secret';\nexport default function P() { return <Pied />; }\n"),
            ("apps/web/composants/pied.tsx", "export function Pied() { return null; }\n"),
        ],
    );
    std::fs::write(base.join("dehors/base.json"), r#"{"compilerOptions": {"paths": {"@/*": ["../dehors/*"]}}}"#)
        .unwrap();
    // Un monorepo AU-DESSUS du dépôt git : jamais pris comme racine.
    std::fs::write(base.join("package.json"), r#"{"workspaces": ["dehors"]}"#).unwrap();
    std::fs::write(base.join("dehors/package.json"), r#"{"name": "@acme/secret", "main": "secret.ts"}"#).unwrap();

    let report = analyze(&depot.join("apps/web")).unwrap();
    assert_eq!(verdicts(&report), [("/", Verdict::Embarquee)], "{:?}", report.route("/"));
    std::fs::remove_dir_all(&base).unwrap();
}

#[test]
fn fichiers_trop_gros_non_lus() {
    let gros = format!("export const x = \"{}\";\n", "a".repeat(2 * 1024 * 1024 + 1));
    let tsconfig = format!(
        "{{\"compilerOptions\": {{\"paths\": {{\"~/*\": [\"./*\"]}}}}, \"x\": \"{}\"}}",
        "a".repeat(300 * 1024)
    );
    let dir = projet(
        "trop-gros",
        &[
            ("app/page.tsx", "import { x } from './gros';\nexport default function P() { return null; }\n"),
            ("app/gros.ts", &gros),
            // tsconfig.json de plus de 256 Kio : ignoré (convention `@/`).
            ("tsconfig.json", &tsconfig),
            ("app/alias/page.tsx", "import { y } from '~/lib/y';\nexport default function P() { return null; }\n"),
            ("lib/y.ts", "import { cookies } from 'next/headers';\nexport const y = cookies();\n"),
        ],
    );
    let report = analyze(&dir).unwrap();
    assert_eq!(causes(&report, "/"), [Cause::Unreadable("plus de 2 Mio".into())]);
    assert_eq!(report.route("/alias").unwrap().verdict, Verdict::Embarquee, "alias de ~ non lu");
    std::fs::remove_dir_all(&dir).unwrap();
}

const LAYOUT: &str = "export default function L({ children }) { return <html><body>{children}</body></html>; }\n";

/// Les cas vérifiés avec `next build` 16.5 : le HTML généré contient `/_next/image?url=…`
/// (statique, chaîne, `getImageProps`), ou l'adresse du fichier (`unoptimized`, SVG).
fn pages_avec_images(config: Option<&str>) -> Report {
    let mut fichiers = vec![
        ("app/layout.js", LAYOUT),
        ("app/page.js", PAGE),
        ("app/statique/page.js", "import Image from \"next/image\";\nimport p from \"./p.png\";\nexport default function P() { return <Image src={p} alt=\"a\" />; }\n"),
        ("app/chaine/page.js", "import Photo from \"next/image\";\nexport default function P() {\n  return <Photo src=\"/p.png\" width={10} height={10} alt=\"a\" />;\n}\n"),
        ("app/svg/page.js", "import Image from \"next/image\";\nexport default function P() { return <Image src=\"/logo.SVG?v=2\" width={10} height={10} alt=\"a\" />; }\n"),
        ("app/brute/page.js", "import Image from \"next/image\";\nexport default function P() { return <><Image unoptimized src=\"/a.png\" alt=\"\" /><Image unoptimized={true} src=\"/b.png\" alt=\"\" /></>; }\n"),
        ("app/props/page.js", "import { getImageProps } from \"next/image\";\nexport default function P() {\n  const { props } = getImageProps({ src: \"/p.png\", width: 10, height: 10, alt: \"a\" });\n  return <img {...props} />;\n}\n"),
        ("app/client/page.js", "import Galerie from \"./galerie\";\nexport default function P() { return <Galerie />; }\n"),
        ("app/client/galerie.js", "\"use client\";\nimport { default as Img } from \"next/legacy/image\";\nexport default function G() { return <Img src=\"/p.png\" width={10} height={10} />; }\n"),
        ("app/autre/page.js", "import Image from \"./image\";\nexport default function P() { return <Image src=\"/p.png\" />; }\n"),
        ("app/autre/image.js", "export default function Image(props) { return <img {...props} />; }\n"),
    ];
    if let Some(config) = config {
        fichiers.push(("next.config.mjs", config));
    }
    let nom = format!("images-{}", config.map_or(0, |c| c.len()));
    analyze(&projet(&nom, &fichiers)).unwrap()
}

#[test]
fn images_de_next_image_passent_par_le_serveur() {
    let report = pages_avec_images(None);
    let connectees: Vec<&str> =
        report.routes.iter().filter(|r| r.verdict == Verdict::Connectee).map(|r| r.path.as_str()).collect();
    assert_eq!(connectees, ["/chaine", "/client", "/props", "/statique"], "{report}");
    let chaine = &report.route("/chaine").unwrap().reasons;
    assert_eq!(
        (&chaine[0].cause, chaine[0].file.as_path(), chaine[0].line),
        (&Cause::ImageOptimizer, Path::new("app/chaine/page.js"), 3)
    );
    let client = &report.route("/client").unwrap().reasons;
    assert_eq!(client[0].file, Path::new("app/client/galerie.js"), "composant client suivi");
    assert_eq!(causes(&report, "/props"), [Cause::ImageOptimizer]);
    assert!(report.to_string().contains("`images: { unoptimized: true }` dans `next.config`"), "{report}");
}

#[test]
fn next_config_sans_optimiseur() {
    for config in [
        "export default { output: \"export\", images: { unoptimized: true } };\n",
        "const nextConfig = { images: { loader: \"custom\", loaderFile: \"./loader.js\" } };\nexport default nextConfig;\n",
        "module.exports = withPlugin({ \"images\": { loader: \"cloudinary\", path: \"https://res.cloudinary.com/x/\" } });\n",
    ] {
        let report = pages_avec_images(Some(config));
        assert_eq!(report.count(Verdict::Connectee), 0, "{config}\n{report}");
    }
    for config in [
        "export default { output: \"export\" };\n",
        "export default { images: { unoptimized: false, loader: \"default\" } };\n",
        "export default { images: { remotePatterns: [] } };\n",
    ] {
        let report = pages_avec_images(Some(config));
        assert_eq!(report.count(Verdict::Connectee), 4, "{config}\n{report}");
    }
}

#[test]
fn images_du_pages_router_et_de_app() {
    let dir = projet(
        "images-pages",
        &[
            ("pages/index.tsx", "import Image from \"next/image\";\nexport default function P() { return <Image src=\"/p.png\" width={1} height={1} alt=\"\" />; }\n"),
            ("pages/texte.tsx", PAGE),
            ("pages/_app.tsx", "import Logo from \"../composants/logo\";\nexport default function App({ Component, pageProps }) { return <><Logo /><Component {...pageProps} /></>; }\n"),
            ("composants/logo.tsx", "import Image from \"next/image\";\nexport default function Logo() { return <Image src=\"/logo.svg\" width={1} height={1} alt=\"\" />; }\n"),
        ],
    );
    let report = analyze(&dir).unwrap();
    assert_eq!(verdicts(&report), [("/", Verdict::Connectee), ("/texte", Verdict::Embarquee)], "{report}");
    // Une image (non SVG) dans `_app` vaut pour toutes les pages.
    std::fs::write(
        dir.join("composants/logo.tsx"),
        "import Image from \"next/image\";\nexport default function Logo() { return <Image src=\"/logo.png\" width={1} height={1} alt=\"\" />; }\n",
    )
    .unwrap();
    let report = analyze(&dir).unwrap();
    assert_eq!(report.count(Verdict::Connectee), 2, "{report}");
    assert_eq!(report.route("/texte").unwrap().reasons[0].file, Path::new("composants/logo.tsx"));
}

#[test]
fn rapport_json_stable() {
    let dir = projet(
        "json",
        &[
            ("src/app/page.tsx", PAGE),
            (
                "src/app/blog/[slug]/page.tsx",
                "export const revalidate = 60;\nexport default function P() { return <p />; }\n",
            ),
            ("src/app/api/ping/route.ts", "export function GET() { return Response.json({}); }\n"),
            ("src/middleware.ts", "export function middleware() {}\n"),
        ],
    );
    let json = analyze(&dir).unwrap().to_json();
    assert_eq!(json["version"], JSON_VERSION);
    assert_eq!(json["appDir"], "src/app", "chemins avec des / sur tous les systèmes");
    assert_eq!(json["pagesDir"], serde_json::Value::Null);
    let routes = json["routes"].as_array().unwrap();
    assert_eq!(routes.len(), 3);
    assert_eq!(routes[0]["path"], "/");
    assert_eq!(routes[0]["verdict"], "embarquee");
    assert_eq!(routes[0]["reasons"], serde_json::json!([]));
    assert_eq!(routes[1]["path"], "/api/ping");
    assert_eq!(routes[1]["verdict"], "serveur");
    assert_eq!(routes[1]["reasons"][0]["code"], "api_route");
    assert_eq!(routes[1]["reasons"][0]["detail"], serde_json::Value::Null);
    let blog: Vec<(&str, &str)> = routes[2]["reasons"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| (r["code"].as_str().unwrap(), r["detail"].as_str().unwrap()))
        .collect();
    assert_eq!(blog, [("revalidate", "60"), ("dynamic_segment", "[slug]")], "triées par fichier et ligne");
    assert_eq!(routes[2]["file"], "src/app/blog/[slug]/page.tsx");
    assert!(json["notes"][0].as_str().unwrap().starts_with("src/middleware.ts"), "{json}");
    assert_eq!(json["summary"], serde_json::json!({"embarquee": 1, "connectee": 1, "serveur": 1}));
}

#[test]
fn chaque_cause_a_un_code_distinct() {
    let causes = [
        Cause::RequestApi("cookies"),
        Cause::SearchParams,
        Cause::ServerAction,
        Cause::ForceDynamic,
        Cause::Revalidate("1".into()),
        Cause::DynamicSegment("[id]".into()),
        Cause::ApiRoute,
        Cause::GetServerSideProps,
        Cause::GetInitialProps,
        Cause::Unreadable("e".into()),
        Cause::OutsideProject("x".into()),
        Cause::ImageOptimizer,
    ];
    let codes: HashSet<&str> = causes.iter().map(Cause::code).collect();
    assert_eq!(codes.len(), causes.len());
    // Le guide documente chaque code.
    let guide = include_str!("../../../docs/guide/next.md");
    for code in codes {
        assert!(guide.contains(&format!("`{code}`")), "code « {code} » absent de docs/guide/next.md");
    }
}

#[test]
fn rapport_markdown_pour_le_resume_d_un_job() {
    let dir = projet(
        "markdown",
        &[
            ("app/page.tsx", PAGE),
            (
                "app/a|b/page.tsx",
                "export const dynamic = \"force-dynamic\";\nexport default function P() { return <p />; }\n",
            ),
            ("app/api/ping/route.ts", "export function GET() {}\n"),
            ("middleware.ts", "export function middleware() {}\n"),
        ],
    );
    let md = analyze(&dir).unwrap().to_markdown();
    let lignes: Vec<&str> = md.lines().collect();
    assert_eq!(
        lignes,
        [
            "### 🔎 Next.js : 1 embarquée(s), 1 connectée(s), 1 route(s) API",
            "",
            "| Route | Verdict | Raisons |",
            "|---|---|---|",
            "| `/` | ✅ embarquée |  |",
            "| `/api/ping` | 🔌 serveur |  |",
            "| `/a\\|b` | 🌐 connectée | `dynamic = \"force-dynamic\"` (`app/a\\|b/page.tsx:1`) |",
            "",
            "- ℹ️ middleware.ts : s'exécute sur le serveur avant chaque requête ; il ne s'applique pas aux pages embarquées",
        ],
        "{md}"
    );
}

#[test]
fn routes_attendues_embarquees() {
    let dir = projet(
        "attendues",
        &[
            ("app/page.tsx", PAGE),
            (
                "app/compte/page.tsx",
                "import { cookies } from 'next/headers';\nexport default async function P() { await cookies(); return <p />; }\n",
            ),
            ("app/api/ping/route.ts", "export function GET() { return Response.json({}); }\n"),
        ],
    );
    let report = analyze(&dir).unwrap();
    let attendues = |routes: &[&str]| report.not_embedded(&routes.iter().map(|r| r.to_string()).collect::<Vec<_>>());
    assert!(attendues(&[]).is_empty());
    assert!(attendues(&["/"]).is_empty());
    assert_eq!(
        attendues(&["/", "/compte", "/api/ping", "/absente"]),
        [
            "/compte : connectée (`cookies()` dépend de la requête — app/compte/page.tsx:2)",
            "/api/ping : route API, sur le serveur",
            "/absente : route introuvable",
        ]
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn portage_natif_fichier_par_fichier() {
    let dir = projet(
        "natif",
        &[
            (
                "app/layout.tsx",
                "import type { ReactNode } from 'react';\nimport type { Metadata } from 'next';\nimport './globals.css';\nexport default function L({ children }: { children: ReactNode }) {\n  return <html><body>{children}</body></html>;\n}\n",
            ),
            (
                "app/page.tsx",
                "import Link from 'next/link';\nimport { useRouter, redirect } from 'next/navigation';\nimport Image from 'next/image';\nimport Head from 'next/head';\nimport { Carte } from './carte';\nimport { envoyer } from './actions';\nexport default async function P() {\n  return <div><Carte /><Link href='/a'>a</Link><div /><p>x</p></div>;\n}\n",
            ),
            (
                "app/carte.tsx",
                "'use client';\nimport { useState, useEffect, type FC } from 'react';\nexport function Carte() {\n  const [n] = useState(0);\n  useEffect(() => {}, []);\n  return <span>{n}</span>;\n}\n",
            ),
            ("app/actions.ts", "'use server';\nimport { cookies } from 'next/headers';\nexport async function envoyer() {}\n"),
        ],
    );
    let report = analyze(&dir).unwrap();
    let route = report.route("/").unwrap();
    let vu: Vec<(String, String, u32, u32)> =
        route.native.iter().map(|r| (r.file.display().to_string(), r.rewrite.to_string(), r.line, r.count)).collect();
    let attendu: Vec<(String, String, u32, u32)> = [
        ("app/carte.tsx", "`useState` de React", 2, 1),
        ("app/carte.tsx", "`useEffect` de React", 2, 1),
        ("app/carte.tsx", "balise HTML `<span>`", 6, 1),
        ("app/layout.tsx", "feuille de style `./globals.css`", 3, 1),
        ("app/layout.tsx", "balise HTML `<html>`", 5, 1),
        ("app/layout.tsx", "balise HTML `<body>`", 5, 1),
        ("app/page.tsx", "`redirect` de `next/navigation`", 2, 1),
        ("app/page.tsx", "module `next/image`", 3, 1),
        ("app/page.tsx", "module `next/head`", 4, 1),
        ("app/page.tsx", "composant `async`", 7, 1),
        ("app/page.tsx", "balise HTML `<div>`", 8, 2),
        ("app/page.tsx", "balise HTML `<p>`", 8, 1),
    ]
    .iter()
    .map(|(f, m, l, c)| (f.to_string(), m.to_string(), *l, *c))
    .collect();
    assert_eq!(
        vu, attendu,
        "imports de type ignorés, Link et useRouter acceptés, actions serveur non suivies (cookies absent)"
    );
    assert_eq!(route.native[4].rewrite.suggestion(), "rien : le layout racine est un Col");

    let json = report.to_json();
    let premier = &json["routes"][0]["native"][0];
    assert_eq!(premier["code"], "react_hook");
    assert_eq!(premier["detail"], "useState");
    assert_eq!(premier["suggestion"], "signal");
    assert_eq!(json["routes"][0]["native"][6]["detail"], "next/navigation#redirect");

    let texte = report.native_text();
    assert!(texte.contains("Restent sur le site (connectées au serveur) : /"), "{texte}");
    assert!(texte.starts_with("📱 Portage natif (@naflow/ui) : 0 route(s) embarquée(s) (), 0 fichier(s)"), "{texte}");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn portage_natif_du_projet_de_reference() {
    let web = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/next-nest/apps/web");
    let texte = analyze(&web).unwrap().native_text();
    assert!(
        texte.contains("3 route(s) embarquée(s) (/, /produits, /produits/[id]), 6 fichier(s) à réécrire"),
        "{texte}"
    );
    assert!(
        texte.contains(
            "app/produits/prix.tsx\n  ↳ `useEffect` de React — ligne 3 → effect (et onCleanup)\n  ↳ `useState` de React — ligne 3 → signal\n"
        ),
        "ordre du source : {texte}"
    );
    assert!(texte.contains("  ↳ balise HTML `<a>` ×4 — ligne 15 → Link de next/link\n"), "{texte}");
    assert!(
        texte.contains("Restent sur le site (connectées au serveur) : /commandes/[id], /compte, /contact"),
        "{texte}"
    );
    assert!(
        texte.contains("À réécrire : 19 balise(s) HTML, 3 hook(s) React, 0 module(s) Next.js, 1 fonction(s)"),
        "{texte}"
    );
}

#[test]
fn chaque_reecriture_a_un_code_documente() {
    let reecritures = [
        Rewrite::HtmlTag("div".into()),
        Rewrite::ReactHook("useState".into()),
        Rewrite::NextModule("next/image".into()),
        Rewrite::NextApi("next/navigation".into(), "redirect".into()),
        Rewrite::Stylesheet("a.css".into()),
        Rewrite::AsyncComponent,
    ];
    let codes: HashSet<&str> = reecritures.iter().map(Rewrite::code).collect();
    assert_eq!(codes.len(), reecritures.len());
    let guide = include_str!("../../../docs/guide/next.md");
    for code in codes {
        assert!(guide.contains(&format!("`{code}`")), "code « {code} » absent de docs/guide/next.md");
    }
}

/// B-104 : un nom venu du dépôt (dossier, import) ne pilote pas le terminal et ne réordonne
/// pas le texte (séquence ANSI, saut de ligne, marque bidirectionnelle).
#[cfg(unix)]
#[test]
fn les_noms_du_depot_ne_pilotent_pas_le_terminal() {
    let piege = "a\u{1b}[2J\u{1b}[31mrouge\u{202e}lmth.\nfaux";
    let page_piegee = format!("app/{piege}/page.tsx");
    let dir = projet(
        "ansi",
        &[
            ("app/page.tsx", "import x from \"next/\\u001b[31mimg\";\nexport default function P() { return <p>{x}</p>; }\n"),
            (page_piegee.as_str(), "import { cookies } from 'next/headers';\nexport default async function P() { await cookies(); return null; }\n"),
        ],
    );
    let report = analyze(&dir).unwrap();
    let route = report.routes.iter().find(|r| r.path.contains("rouge")).expect("route piégée");
    let sorties = [
        ("texte", report.to_string()),
        ("markdown", report.to_markdown()),
        ("natif", report.native_text()),
        ("embarquée", report.not_embedded(std::slice::from_ref(&route.path)).join("\n")),
    ];
    for (nom, sortie) in &sorties {
        let interdit = sortie.chars().find(|c| {
            (c.is_control() && *c != '\n')
                || matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' | '\u{200e}' | '\u{200f}')
        });
        assert_eq!(interdit, None, "{nom} : caractère de contrôle dans la sortie : {sortie:?}");
        assert!(!sortie.lines().any(|l| l.starts_with("faux")), "{nom} : ligne injectée : {sortie}");
    }
    assert!(sorties[0].1.contains("a\\u{1b}[2J\\u{1b}[31mrouge\\u{202e}lmth.\\u{a}faux"), "{}", sorties[0].1);
    assert!(sorties[2].1.contains("module `next/\\u{1b}[31mimg`"), "{}", sorties[2].1);
    // Le JSON reste exact : serde_json échappe lui-même les caractères de contrôle.
    assert!(report.to_json().to_string().contains("\\u001b[31mrouge"));
    std::fs::remove_dir_all(&dir).unwrap();
}

/// B-101c1 : une page de balises HTML et de texte devient un écran `@naflow/ui`.
#[test]
fn une_page_simple_est_convertie() {
    let accueil = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/next-nest/apps/web/app/page.tsx"),
    )
    .unwrap();
    let c = crate::convert_page(&accueil, Path::new("page.tsx")).unwrap();
    assert_eq!(
        c.source,
        "import { Col, Text } from \"@naflow/ui\";\n\
         // Page statique : embarquable telle quelle dans l'app.\n\
         export default function Accueil() {\n  return (\n    <Col>\n\
         \x20     <Text size={28} bold>Boulangerie de la Gare</Text>\n\
         \x20     <Text>Pain au levain, viennoiseries du matin, commande en ligne.</Text>\n\
         \x20   </Col>\n  );\n}\n"
    );
    assert!(c.dropped.is_empty() && !c.inline_removed);

    let contact = r#""use client";
import Link from "next/link";
import { useRouter } from "next/navigation";

export default function Contact() {
  const router = useRouter();
  return (
    <section className="page" id="contact">
      <h2 style={{ color: "red" }}>Nous écrire</h2>
      <p className="intro">
        Ouvert <strong>tous les jours</strong> sauf le lundi.<br />
        Tél. <em>01 23 45 67 89</em>
      </p>
      <a href="/produits" className="lien">Nos produits</a>
      <Link href="/" className="retour">Accueil</Link>
      <button type="button" onClick={() => router.back()}>Retour</button>
      <hr />
    </section>
  );
}
"#;
    let c = crate::convert_page(contact, Path::new("page.tsx")).unwrap();
    let attendu = r#""use client";
import { Button, Col, Divider, Text } from "@naflow/ui";

import Link from "next/link";
import { useRouter } from "next/navigation";

export default function Contact() {
  const router = useRouter();
  return (
    <Col>
      <Text size={24} bold>Nous écrire</Text>
      <Text>
        Ouvert tous les jours sauf le lundi.{"\n"}
        Tél. 01 23 45 67 89
      </Text>
      <Link href="/produits">Nos produits</Link>
      <Link href="/">Accueil</Link>
      <Button onClick={() => router.back()}>Retour</Button>
      <Divider />
    </Col>
  );
}
"#;
    assert_eq!(c.source, attendu, "la directive reste en tête, Link de next/link est réutilisé");
    let retires: Vec<(&str, u32)> = c.dropped.iter().map(|(k, v)| (k.as_str(), *v)).collect();
    assert_eq!(retires, [("className", 4), ("id", 1), ("style", 1), ("type", 1)]);
    assert!(c.inline_removed);
    assert!(c.lost.is_empty(), "type=\"button\" ne change rien");

    // B-105a : un attribut de comportement n'est jamais rangé parmi les styles.
    let c = crate::convert_page(
        "export default function P() {\n  return <form className=\"f\" onSubmit={envoyer}><button type=\"submit\" disabled data-x=\"1\">Envoyer</button></form>;\n}\nfunction envoyer() {}\n",
        Path::new("page.tsx"),
    )
    .unwrap();
    assert_eq!(
        c.source,
        "import { Button, Col } from \"@naflow/ui\";\nexport default function P() {\n  return <Col><Button disabled>Envoyer</Button></Col>;\n}\nfunction envoyer() {}\n"
    );
    let perdus: Vec<(&str, u32)> = c.lost.iter().map(|(k, v)| (k.as_str(), *v)).collect();
    assert_eq!(perdus, [("onSubmit", 1), ("type", 1)]);
    let styles: Vec<&str> = c.dropped.keys().map(String::as_str).collect();
    assert_eq!(styles, ["className", "data-x"]);

    // Sans next/link, `<a>` devient le Link de @naflow/ui ; un fichier .jsx se lit aussi.
    let c = crate::convert_page(
        "export default function A() { return <nav><a href=\"/\">Accueil</a></nav>; }",
        Path::new("page.jsx"),
    )
    .unwrap();
    assert_eq!(
        c.source,
        "import { Col, Link } from \"@naflow/ui\";\nexport default function A() { return <Col><Link href=\"/\">Accueil</Link></Col>; }"
    );
}

/// B-101c1 : ce qui demande plus que des balises n'est pas converti, et la raison est dite.
#[test]
fn une_page_complexe_garde_sa_raison() {
    let cas = [
        (
            "import { useRef } from 'react';\nexport default function P() { useRef(0); return <p>x</p>; }",
            "useRef de react (conversion à venir)",
        ),
        (
            "import React from 'react';\nexport default function P() { return <p>x</p>; }",
            "React de react (conversion à venir)",
        ),
        ("export default function P() { useRef(0); return <p>x</p>; }", "hook useRef (conversion à venir)"),
        ("export default async function P() { return <p>x</p>; }", "fonction async (params est un objet en natif)"),
        (
            "import { Prix } from './prix';\nexport default function P() { return <Prix />; }",
            "import de « ./prix » (fichier non repris)",
        ),
        ("export default function P() { return <img src=\"/a.png\" />; }", "balise <img> sans équivalent simple"),
        ("export default function P() { return <p>Voir <a href=\"/\">ici</a></p>; }", "<a> dans un texte"),
        (
            "export default function P() { return <p>{true && <strong>x</strong>}</p>; }",
            "<strong> dans une expression à l'intérieur d'un texte",
        ),
        ("export default function P() { return <div {...p}>x</div>; }", "attributs étalés ({...props})"),
        ("export default function P() { return <a>x</a>; }", "<a> sans href"),
        (
            "function Text() { return null; }\nexport default function P() { return <p>x</p>; }",
            "le nom Text est déjà pris dans la page",
        ),
        (
            "import { notFound } from 'next/navigation';\nexport default function P() { notFound(); return <p>x</p>; }",
            "notFound de next/navigation",
        ),
        ("export default function P() { return <p>x</div>; }", "le fichier ne se lit pas"),
    ];
    for (code, raison) in cas {
        assert_eq!(crate::convert_page(code, Path::new("page.tsx")).unwrap_err(), raison, "{code}");
    }
}

/// Page de compteur, convertie (B-101c2) puis compilée et touchée dans `naflow-js`.
const COMPTEUR_TSX: &str = include_str!("fixtures/compteur.tsx");

/// B-101c2 : `useState` devient un signal ; le JSX qui le lit devient réactif.
#[test]
fn use_state_devient_un_signal() {
    let c = crate::convert_page(COMPTEUR_TSX, Path::new("page.tsx")).unwrap();
    let attendu = r#""use client";
import { Button, Col, Text, signal } from "@naflow/ui";

export default function Compteur() {
  const n = signal(0);
  const nom = signal<string>("Léa");
  const ouvert = signal(false);
  const remettre = () => n.set(0);
  return (
    <Col>
      <Text size={28} bold>Bonjour {nom}</Text>
      <Text>Compteur : {n}</Text>
      <Button disabled={() => n.get() >= 3} onClick={() => n.update((v) => v + 1)}>+1</Button>
      <Button onClick={() => n.set(n.get() - 1)}>-1</Button>
      <Button onClick={remettre}>Remettre à zéro</Button>
      <Button onClick={() => ouvert.set(!ouvert.get())}>Détails</Button>
      {() => ouvert.get() && <Text>{() => n.get() > 2 ? "Beaucoup" : "Peu"}</Text>}
    </Col>
  );
}
"#;
    assert_eq!(c.source, attendu);
    assert!(c.lost.is_empty(), "disabled est gardé : {:?}", c.lost);

    // Sans valeur initiale, un objet littéral, une liste.
    let c = crate::convert_page(
        "import { useState } from 'react';\nexport default function P() {\n  const [v] = useState();\n  const [l] = useState([1, 2]);\n  return <ul hidden={l.length === 0}>{l.map((x) => <li key={x}>{x}</li>)}{v}</ul>;\n}\n",
        Path::new("page.tsx"),
    )
    .unwrap();
    assert_eq!(
        c.source,
        "import { Col, signal } from \"@naflow/ui\";\nexport default function P() {\n  const v = signal(undefined);\n  const l = signal([1, 2]);\n  return <Col>{() => l.get().map((x) => <Col key={x}>{x}</Col>)}{v}</Col>;\n}\n",
        "hidden est retiré (attribut sans équivalent), la liste devient réactive"
    );

    let refus = [
        ("const d = n * 2; return <p>{d}</p>;", "lecture de n hors du JSX (à réécrire avec memo)"),
        ("return <div onClick={setN}>x</div>;", "setN utilisé sans être appelé"),
        ("return <a href={n}>x</a>;", "état lu dans href"),
        ("return <a href={`/p/${n}`}>x</a>;", "état lu dans href"),
        ("const o = { n }; return <p>x</p>;", "n en propriété abrégée"),
        ("setN(); return <p>x</p>;", "setN appelé sans une seule valeur"),
    ];
    for (corps, raison) in refus {
        let code = format!(
            "import {{ useState }} from 'react';\nexport default function P() {{ const [n, setN] = useState(0); {corps} }}"
        );
        assert_eq!(crate::convert_page(&code, Path::new("page.tsx")).unwrap_err(), raison, "{corps}");
    }
    let autres = [
        ("export default function P() { const s = useState(0); return <p>x</p>; }", "useState sans `const [x, setX] = …`"),
        ("export default function P() { const [n] = useState(() => 1); return <p>{n}</p>; }", "useState avec une fonction d'initialisation"),
        ("function A() { const n = 1; return n; }\nexport default function P() { const [n] = useState(0); return <p>{n}</p>; }", "n est déclaré plusieurs fois"),
        ("const signal = 1;\nexport default function P() { const [n] = useState(0); return <p>{n}</p>; }", "le nom signal est déjà pris dans la page"),
    ];
    for (code, raison) in autres {
        assert_eq!(crate::convert_page(code, Path::new("page.tsx")).unwrap_err(), raison, "{code}");
    }
}

/// Projet de test de B-101c3 : une page qui importe un composant voisin (avec état) et des
/// données par l'alias `@/`, le composant important les mêmes données en relatif.
pub(crate) const BOUTIQUE: [(&str, &str); 3] = [
    (
        "app/boutique/page.tsx",
        "import { Carte } from \"./carte\";\nimport { articles } from \"@/lib/donnees\";\nexport default function B() {\n  return <main>{articles.map((a) => <Carte key={a} nom={a} />)}</main>;\n}\n",
    ),
    (
        "app/boutique/carte.tsx",
        "\"use client\";\nimport { useState } from \"react\";\nimport { prix } from \"../../lib/donnees\";\nexport function Carte({ nom }: { nom: string }) {\n  const [vu, setVu] = useState(false);\n  return <div className=\"carte\"><p>{nom} : {prix(nom)}</p><button onClick={async () => setVu(true)}>{vu ? `${nom} vu` : `Voir ${nom}`}</button></div>;\n}\n",
    ),
    ("lib/donnees.ts", "export const articles = [\"pain\", \"brioche\"];\nexport function prix(n: string) { return `${n.length} €`; }\n"),
];

/// B-101c3 : les fichiers du dépôt importés par une page sont convertis et repris dans
/// `site/`, à l'image du dépôt ; les imports suivent.
#[test]
fn une_route_reprend_ses_fichiers() {
    let dir = projet("route-fichiers", &BOUTIQUE);
    let r = crate::convert_route(&dir, Path::new("app/boutique/page.tsx"), Path::new("app/boutique/page.tsx")).unwrap();
    assert_eq!(
        r.page.source,
        "import { Col } from \"@naflow/ui\";\nimport { Carte } from \"../../site/app/boutique/carte\";\nimport { articles } from \"../../site/lib/donnees\";\nexport default function B() {\n  return <Col>{articles.map((a) => <Carte key={a} nom={a} />)}</Col>;\n}\n"
    );
    let places: Vec<(String, String)> =
        r.modules.iter().map(|(m, o, _)| (crate::slash_path(m), crate::slash_path(o))).collect();
    assert_eq!(
        places,
        [
            ("site/app/boutique/carte.tsx".to_string(), "app/boutique/carte.tsx".to_string()),
            ("site/lib/donnees.ts".to_string(), "lib/donnees.ts".to_string()),
        ]
    );
    let carte = &r.modules[0].2;
    assert_eq!(
        carte.source,
        "\"use client\";\nimport { Button, Col, Text, signal } from \"@naflow/ui\";\nimport { prix } from \"../../lib/donnees\";\nexport function Carte({ nom }: { nom: string }) {\n  const vu = signal(false);\n  return <Col><Text>{nom} : {prix(nom)}</Text><Button onClick={async () => vu.set(true)}>{() => vu.get() ? `${nom} vu` : `Voir ${nom}`}</Button></Col>;\n}\n",
        "un gestionnaire async est permis ; l'import relatif reste valable dans site/"
    );
    assert_eq!(carte.dropped.keys().collect::<Vec<_>>(), ["className"]);
    assert_eq!(r.modules[1].2.source, BOUTIQUE[2].1, "des données passent telles quelles");

    // Un écran plus profond (`app/a/b/page.tsx`) : le chemin vers site/ suit.
    let r = crate::convert_route(&dir, Path::new("app/boutique/page.tsx"), Path::new("app/a/b/page.tsx")).unwrap();
    assert!(r.page.source.contains("from \"../../../site/lib/donnees\""), "{}", r.page.source);
    std::fs::remove_dir_all(&dir).unwrap();
}

/// B-101c3 : un fichier importé qui ne se convertit pas garde la page en ébauche, avec le
/// fichier en cause ; rien n'est lu hors du dépôt ; un cycle d'imports se termine.
#[test]
fn une_route_refuse_un_fichier_importe_inconvertible() {
    let cas: [(&str, &str, &str); 4] = [
        (
            "import { useRef } from \"react\";\nexport function W() { useRef(0); return <p>w</p>; }\n",
            "export function V() { return null; }\n",
            "app/x/w.tsx : useRef de react (conversion à venir)",
        ),
        (
            "export const URL = process.env.API_SECRETE ?? \"http://localhost\";\nexport function W() { return <p>{URL}</p>; }\n",
            "export function V() { return null; }\n",
            "app/x/w.tsx : process.env.API_SECRETE : variable du serveur (seules les NEXT_PUBLIC_* vont dans l'app)",
        ),
        (
            "import clsx from \"clsx\";\nexport function W() { return <p>{clsx(\"a\")}</p>; }\n",
            "export function V() { return null; }\n",
            "app/x/w.tsx : import de « clsx » (fichier non repris)",
        ),
        (
            // w importe v qui importe w : chaque fichier n'est converti qu'une fois.
            "import { V } from \"./v\";\nexport function W() { return <div><V /></div>; }\n",
            "import { W } from \"./w\";\nexport function V() { return <p>v</p>; }\nexport const autre = W;\n",
            "",
        ),
    ];
    for (w, v, raison) in cas {
        let dir = projet(
            "route-refus",
            &[
                (
                    "app/x/page.tsx",
                    "import { W } from \"./w\";\nexport default function P() { return <main><W /></main>; }\n",
                ),
                ("app/x/w.tsx", w),
                ("app/x/v.tsx", v),
            ],
        );
        let r = crate::convert_route(&dir, Path::new("app/x/page.tsx"), Path::new("app/x/page.tsx"));
        match raison {
            "" => assert_eq!(r.unwrap().modules.len(), 2, "cycle : w et v, une fois chacun"),
            raison => assert_eq!(r.unwrap_err(), raison),
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }

    // Hors du dépôt : pas lu.
    let dir = projet("route-dehors", &[("app/x/page.tsx", "")]);
    let dehors = dir.parent().unwrap().join(format!("naflow-dehors-{}.ts", std::process::id()));
    std::fs::write(&dehors, "export const secret = 1;\n").unwrap();
    let page = format!(
        "import {{ secret }} from \"../../../{}\";\nexport default function P() {{ return <p>{{secret}}</p>; }}\n",
        dehors.file_stem().unwrap().to_string_lossy()
    );
    std::fs::write(dir.join("app/x/page.tsx"), page).unwrap();
    let r = crate::convert_route(&dir, Path::new("app/x/page.tsx"), Path::new("app/x/page.tsx"));
    assert!(r.unwrap_err().ends_with(", hors du dépôt"));
    std::fs::remove_file(&dehors).unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Page avec `useEffect`, `useMemo` et `useCallback`, convertie (B-101c4) puis compilée et
/// touchée dans `naflow-js`.
const PANIER_TSX: &str = include_str!("fixtures/panier.tsx");

/// B-101c4 : `useEffect` devient `effect` relancé par ses seules dépendances d'état, son
/// nettoyage `onCleanup` ; `useMemo` devient `memo`, `useCallback` la fonction elle-même.
#[test]
fn use_effect_devient_un_effet() {
    let c = crate::convert_page(PANIER_TSX, Path::new("page.tsx")).unwrap();
    let attendu = r#""use client";
import { Button, Col, Text, effect, memo, onCleanup, signal, untrack } from "@naflow/ui";

export default function Panier({ remise = 1 }: { remise?: number }) {
  const n = signal(1);
  const autre = signal(0);
  const journal = signal("");
  const nettoyages = signal(0);
  const total = memo(() => n.get() * 3 - remise);
  const plus = () => n.update((v) => v + 1);
  effect(() => { n.get(); untrack(() => {
    journal.set(`effet pour n = ${n.get()}, autre = ${autre.get()}`);
    { onCleanup(() => nettoyages.update((c) => c + 1)); return; }
  }); });
  return (
    <Col>
      <Text>Total : {total}</Text>
      <Text>{() => total() > 5 ? "cher" : "bon marché"}</Text>
      <Text>{journal}</Text>
      <Text>Nettoyages : {nettoyages}</Text>
      <Button onClick={plus}>Plus</Button>
      <Button onClick={() => autre.update((a) => a + 1)}>Autre</Button>
    </Col>
  );
}
"#;
    assert_eq!(c.source, attendu);

    // `() => abonner()` : la valeur rendue, si c'est une fonction, est le nettoyage.
    let c = crate::convert_page(
        "import { useEffect } from 'react';\nfunction abonner() { return () => {}; }\nexport default function P() { useEffect(() => abonner(), []); return <p>x</p>; }",
        Path::new("page.tsx"),
    )
    .unwrap();
    assert!(
        c.source.contains("effect(() => { untrack(() => { const __nettoyage = (abonner()); if (typeof __nettoyage === \"function\") onCleanup(__nettoyage); }); });"),
        "{}",
        c.source
    );

    let refus = [
        ("useEffect(() => {});", "useEffect sans tableau de dépendances (à chaque rendu : pas d'équivalent en natif)"),
        ("useEffect(async () => {}, []);", "useEffect sans fonction simple (sans paramètre, pas async)"),
        ("useEffect(() => {}, [props.id]);", "useEffect avec une dépendance qui n'est pas un simple nom"),
        ("useEffect(() => { return 3; }, []);", "useEffect qui rend autre chose qu'une fonction de nettoyage"),
        (
            "useEffect(() => { const t = setTimeout(() => {}, 9); }, []);",
            "setTimeout (API du navigateur, absente de l'app native)",
        ),
        ("useEffect(() => { document.title = 'x'; }, []);", "document (API du navigateur, absente de l'app native)"),
        ("const t = useMemo(() => 1);", "useMemo sans tableau de dépendances"),
        ("useMemo(() => 1, []);", "useMemo sans `const x = useMemo(…)`"),
        ("const f = useCallback(g, []);", "useCallback sans fonction"),
    ];
    for (corps, raison) in refus {
        let code = format!(
            "import {{ useCallback, useEffect, useMemo }} from 'react';\nconst g = 1;\nexport default function P(props: {{ id: string }}) {{ {corps} return <p>x</p>; }}"
        );
        assert_eq!(crate::convert_page(&code, Path::new("page.tsx")).unwrap_err(), raison, "{corps}");
    }
    // Un nom local qui masque un nom du navigateur n'est pas refusé.
    let c = crate::convert_page(
        "function fetch(x: string) { return x; }\nexport default function P() { return <p>{fetch(\"a\")}</p>; }",
        Path::new("page.tsx"),
    );
    assert!(c.is_ok(), "{c:?}");
}

/// B-106d1 : `fetch` est gardé, et les hôtes des adresses écrites en dur sont relevés.
#[test]
fn fetch_garde_et_hotes_releves() {
    let code = r#"import { useEffect, useState } from "react";
const API = "https://api.boulangerie.fr";
export default function P({ id }: { id: string }) {
  const [prix, setPrix] = useState("…");
  useEffect(() => {
    fetch(`https://api.boulangerie.fr/produits/${id}`).then((r) => r.json()).then((p) => setPrix(p.prix));
    fetch("https://img.cdn.boulangerie.fr/a.png");
    fetch("http://vieux.boulangerie.fr/stock");
    fetch("http://localhost:4000/dev");
  }, []);
  return <p>{prix}</p>;
}
"#;
    let c = crate::convert_page(code, Path::new("page.tsx")).unwrap();
    assert!(c.source.contains("fetch(`https://api.boulangerie.fr/produits/${id}`)"), "{}", c.source);
    let hotes: Vec<&str> = c.fetch_hosts.iter().map(String::as_str).collect();
    assert_eq!(hotes, ["api.boulangerie.fr", "img.cdn.boulangerie.fr"]);
    let clair: Vec<&str> = c.insecure_hosts.iter().map(String::as_str).collect();
    assert_eq!(clair, ["vieux.boulangerie.fr"], "http hors développement : signalé ; localhost ignoré");
    assert!(!c.dynamic_fetch);

    // Construite à l'exécution, ou relative au site : signalée.
    for appel in
        ["fetch(`${API}/produits`)", "fetch(API + \"/x\")", "fetch(\"/api/produits\")", "fetch(`https://api.${API}/x`)"]
    {
        let code = format!("const API = \"x\";\nexport default function P() {{ {appel}; return <p>x</p>; }}");
        let c = crate::convert_page(&code, Path::new("page.tsx")).unwrap();
        assert!(c.dynamic_fetch && c.fetch_hosts.is_empty(), "{appel}");
    }
    // Un `fetch` déclaré par la page n'est pas celui du réseau.
    let c = crate::convert_page(
        "function fetch(x: string) { return x; }\nexport default function P() { return <p>{fetch(\"https://a.fr\")}</p>; }",
        Path::new("page.tsx"),
    )
    .unwrap();
    assert!(c.fetch_hosts.is_empty() && !c.dynamic_fetch);
}

/// B-106d1b : l'hôte est lu par le parseur d'URL (celui de `fetch`) ; une IP ou une adresse
/// mal formée est écartée et signalée, jamais déclarée.
#[test]
fn fetch_hotes_non_declarables_ecartes() {
    let code = r#"export default function P() {
  fetch("https://API.Boulangerie.FR./prix");
  fetch("https://café.boulangerie.fr/x");
  fetch("https://user:mdp@cdn.boulangerie.fr:8443/x");
  fetch("https://192.168.1.10/x");
  fetch("https://[::1]/x");
  fetch("https://ÉVIL.exemple.fr\"]\nmalin = true\n#/x");
  fetch("https://*.boulangerie.fr/x");
  fetch("https://a b.fr/x");
  fetch("http://127.0.0.1:3000/dev");
  return <p>x</p>;
}
"#;
    let c = crate::convert_page(code, Path::new("page.tsx")).unwrap();
    let hotes: Vec<&str> = c.fetch_hosts.iter().map(String::as_str).collect();
    assert_eq!(hotes, ["api.boulangerie.fr", "cdn.boulangerie.fr", "xn--caf-dma.boulangerie.fr"]);
    let ecartes: Vec<&str> = c.rejected_fetch.keys().map(String::as_str).collect();
    assert_eq!(
        ecartes,
        ["*.boulangerie.fr", "192.168.1.10", "[::1]", "a b.fr", "ÉVIL.exemple.fr\"]\nmalin = true\n"],
        "{:?}",
        c.rejected_fetch
    );
    assert!(c.rejected_fetch["192.168.1.10"].contains("adresse IP"));
    assert!(c.insecure_hosts.is_empty() && !c.dynamic_fetch, "127.0.0.1 : hôte de développement");
}

/// B-106d2 : les `fetch` d'un fichier, avec leur ligne, pour `naflow check`.
#[test]
fn fetch_calls_releves_avec_leur_ligne() {
    use crate::FetchTarget;
    let code = "const API = \"x\";\nfetch(\"https://api.x.fr/a\");\nfetch(\"http://vieux.x.fr/\");\n\nconst f = () => fetch(`${API}/b`).then(() => fetch(\"https://localhost/\"));\nfetch(\"https://10.1.2.3/\");\n";
    let calls = crate::fetch_calls(code, Path::new("api.ts")).unwrap();
    let vus: Vec<(usize, FetchTarget)> = calls.into_iter().map(|c| (c.line, c.target)).collect();
    assert_eq!(
        vus,
        [
            (2, FetchTarget::Https("api.x.fr".into())),
            (3, FetchTarget::Http("vieux.x.fr".into())),
            (5, FetchTarget::Dynamic),
            (5, FetchTarget::Dev),
            (
                6,
                FetchTarget::Undeclarable {
                    written: "10.1.2.3".into(),
                    reason: "une adresse IP ne se déclare pas : appelle l'API par un nom de domaine".into()
                }
            ),
        ]
    );
    // Un `fetch` déclaré dans le fichier n'est pas celui du réseau ; un fichier illisible est signalé.
    let local = "import { fetch } from \"./client\";\nfetch(\"https://a.fr/\");\n";
    assert!(crate::fetch_calls(local, Path::new("a.ts")).unwrap().is_empty());
    assert!(crate::fetch_calls("fetch(", Path::new("a.ts")).is_err());
    // JSX dans un .js, comme Next.js.
    let jsx = "export default () => <p onClick={() => fetch(\"https://b.fr/\")}>x</p>;\n";
    assert_eq!(crate::fetch_calls(jsx, Path::new("p.js")).unwrap().len(), 1);
}

/// B-101c5 : le format des fichiers `.env`, comme dotenv (celui de Next.js).
#[test]
fn fichiers_env_lus_comme_dotenv() {
    let texte = "# commentaire\nNEXT_PUBLIC_A=https://api.x.fr # fin\nexport NEXT_PUBLIC_B = 'tel # quel $X'\nNEXT_PUBLIC_C=\"deux\\nlignes \\\"ok\\\"\"\nNEXT_PUBLIC_D=\"sur\nplusieurs\"\nNEXT_PUBLIC_E=$AUTRE\nNEXT_PUBLIC_VIDE=\npas une ligne\n";
    let lu: Vec<(String, Result<String, String>)> = crate::parse_env(texte);
    let valeur = |nom: &str| lu.iter().find(|(n, _)| n == nom).map(|(_, v)| v.clone()).unwrap();
    assert_eq!(valeur("NEXT_PUBLIC_A"), Ok("https://api.x.fr".into()));
    assert_eq!(valeur("NEXT_PUBLIC_B"), Ok("tel # quel $X".into()), "entre apostrophes : tel quel");
    assert_eq!(valeur("NEXT_PUBLIC_C"), Ok("deux\nlignes \"ok\"".into()));
    assert_eq!(valeur("NEXT_PUBLIC_D"), Ok("sur\nplusieurs".into()));
    assert!(valeur("NEXT_PUBLIC_E").is_err(), "expansion : refusée plutôt que mal reprise");
    assert_eq!(valeur("NEXT_PUBLIC_VIDE"), Ok(String::new()));
    assert_eq!(lu.len(), 6);
}

/// B-101c5 : `process.env.NEXT_PUBLIC_*` est remplacé par sa valeur du build de production
/// (l'ordre des fichiers de Next.js), et l'hôte d'une adresse est déclaré pour `fetch`.
#[test]
fn variables_next_public_remplacees_par_leur_valeur() {
    let dir = projet(
        "env-public",
        &[
            (".env", "NEXT_PUBLIC_API_URL=https://dev.boulangerie.fr\nNEXT_PUBLIC_NOM=Boulangerie\nSECRET=jamais\n"),
            (".env.production", "NEXT_PUBLIC_API_URL=https://api.boulangerie.fr\nNEXT_PUBLIC_VIEUX=http://vieux.boulangerie.fr\n"),
            (".env.development", "NEXT_PUBLIC_NOM=Dev\n"),
            (
                "lib/api.ts",
                "export const API_URL = process.env.NEXT_PUBLIC_API_URL ?? \"http://localhost:4000\";\nexport const VIEUX = process.env.NEXT_PUBLIC_VIEUX;\n",
            ),
            (
                "app/page.tsx",
                "import { API_URL } from \"../lib/api\";\nexport default function P() {\n  const prod = process.env.NODE_ENV === \"production\";\n  return <p>{process.env.NEXT_PUBLIC_NOM} {process.env.NEXT_PUBLIC_ABSENTE} {API_URL} {String(prod)}</p>;\n}\n",
            ),
        ],
    );
    let r = crate::convert_route(&dir, Path::new("app/page.tsx"), Path::new("app/page.tsx")).unwrap();
    // Lues dans public-env.ts, de type `string | undefined` comme `process.env.X` : le code
    // garde son sens et ses types (`?? "défaut"` reste valide pour TypeScript).
    assert!(r.page.source.contains("import { publicEnv } from \"../public-env\";\n"), "{}", r.page.source);
    assert!(r.page.source.contains("{publicEnv.NEXT_PUBLIC_NOM} {publicEnv.NEXT_PUBLIC_ABSENTE}"), "{}", r.page.source);
    assert!(r.page.source.contains("const prod = publicEnv.NODE_ENV === \"production\";"), "{}", r.page.source);
    assert!(!r.page.source.contains("process"), "{}", r.page.source);
    let noms: Vec<(&str, Option<&str>)> = r.page.env_used.iter().map(|(n, v)| (n.as_str(), v.as_deref())).collect();
    assert_eq!(
        noms,
        [("NEXT_PUBLIC_ABSENTE", None), ("NEXT_PUBLIC_NOM", Some("Boulangerie")), ("NODE_ENV", Some("production"))]
    );
    let (_, _, lib) = &r.modules[0];
    assert!(lib.source.contains("import { publicEnv } from \"../../public-env\";\n"), "{}", lib.source);
    assert!(
        lib.source.contains("export const API_URL = publicEnv.NEXT_PUBLIC_API_URL ?? \"http://localhost:4000\";"),
        "{}",
        lib.source
    );
    assert_eq!(lib.env_used["NEXT_PUBLIC_API_URL"].as_deref(), Some("https://api.boulangerie.fr"));
    let hotes: Vec<&str> = lib.fetch_hosts.iter().map(String::as_str).collect();
    assert_eq!(hotes, ["api.boulangerie.fr"], ".env.production passe avant .env");
    let clair: Vec<&str> = lib.insecure_hosts.iter().map(String::as_str).collect();
    assert_eq!(clair, ["vieux.boulangerie.fr"]);
    assert!(!lib.dynamic_fetch);
    std::fs::remove_dir_all(&dir).unwrap();
}

/// B-101c5 : une variable du serveur n'entre jamais dans l'app ; un accès calculé, une
/// modification ou une expansion ne sont pas repris.
#[test]
fn variables_serveur_et_acces_calcules_refuses() {
    for (code, raison) in [
        ("export const S = process.env.SECRET;", "process.env.SECRET : variable du serveur"),
        ("export const S = process.env[\"NEXT_PUBLIC_A\"];", "process (seules les variables process.env.NEXT_PUBLIC_*"),
        ("export const S = process.env;", "process (seules"),
        ("process.env.NEXT_PUBLIC_A = \"x\";", "process.env modifié"),
        ("export const S = process.env.NEXT_PUBLIC_E;", "NEXT_PUBLIC_E (.env) : demande l'expansion"),
    ] {
        let dir = projet(
            "env-refus",
            &[
                (".env", "SECRET=jamais\nNEXT_PUBLIC_E=${SECRET}\n"),
                ("app/page.tsx", &format!("{code}\nexport default function P() {{ return <p>x</p>; }}\n")),
            ],
        );
        let r = crate::convert_route(&dir, Path::new("app/page.tsx"), Path::new("app/page.tsx"));
        let e = r.expect_err(code);
        assert!(e.contains(raison), "{code} : {e}");
        assert!(!e.contains("jamais"), "la valeur d'une variable du serveur n'est jamais montrée : {e}");
        std::fs::remove_dir_all(&dir).unwrap();
    }
    // Un `process` déclaré par la page n'est pas celui de Node.
    let c = crate::convert_page(
        "const process = { env: { A: 1 } };\nexport default function P() { return <p>{process.env.A}</p>; }",
        Path::new("page.tsx"),
    )
    .unwrap();
    assert!(c.source.contains("process.env.A") && c.env_used.is_empty(), "{}", c.source);
}

/// B-101c5 : le module des variables, une valeur JavaScript sûre par variable.
#[test]
fn module_des_variables_publiques() {
    let vars = std::collections::BTreeMap::from([
        ("NEXT_PUBLIC_A".to_string(), Some("https://api.x.fr".to_string())),
        ("NEXT_PUBLIC_B".to_string(), None),
        ("NEXT_PUBLIC_C".to_string(), Some("guillemet \" et\nligne \u{2028}".to_string())),
    ]);
    let m = crate::env_module(&vars);
    assert!(m.contains("export const publicEnv: {\n  readonly NEXT_PUBLIC_A: string | undefined;\n"), "{m}");
    assert!(m.contains("  NEXT_PUBLIC_A: \"https://api.x.fr\",\n  NEXT_PUBLIC_B: undefined,\n"), "{m}");
    assert!(m.contains("  NEXT_PUBLIC_C: \"guillemet \\\" et\\nligne \u{2028}\",\n"), "{m}");
    assert!(m.lines().filter(|l| !l.starts_with("//")).all(|l| !l.contains("process")), "{m}");
}

/// B-101c6 : l'import de `@naflow/bridge` est gardé (l'app le sert par @naflow/ui).
#[test]
fn import_du_pont_garde() {
    let code = "\"use client\";\nimport { useState } from \"react\";\nimport { haptics } from \"@naflow/bridge\";\nexport default function B() {\n  const [n, setN] = useState(0);\n  return <button onClick={async () => { setN(n + 1); await haptics.impact(\"light\"); }}>{n}</button>;\n}\n";
    let c = crate::convert_page(code, Path::new("page.tsx")).unwrap();
    assert!(c.source.contains("import { haptics } from \"@naflow/bridge\";"), "{}", c.source);
    assert!(c.source.contains("await haptics.impact(\"light\");"), "{}", c.source);
    // Un autre paquet reste refusé.
    let autre = "import { x } from \"lodash\";\nexport default function P() { return <p>{x}</p>; }\n";
    assert_eq!(
        crate::convert_page(autre, Path::new("page.tsx")).unwrap_err(),
        "import de « lodash » (fichier non repris)"
    );
}
