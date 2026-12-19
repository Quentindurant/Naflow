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
    assert_eq!(report.app_dir, PathBuf::from("app"));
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
    assert_eq!(report.app_dir, PathBuf::from("src/app"));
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
        [("/api/[id]", Verdict::Serveur), ("/note", Verdict::Connectee), ("/vote", Verdict::Connectee)]
    );
    let note = &report.route("/note").unwrap().reasons;
    assert_eq!((note[0].cause.clone(), note[0].line), (Cause::ServerAction, 2));
    let vote = &report.route("/vote").unwrap().reasons;
    assert_eq!((vote[0].file.as_path(), vote[0].line), (Path::new("app/vote/vote.tsx"), 2));
    assert!(report.notes.iter().any(|n| n.starts_with("middleware.ts")), "{:?}", report.notes);
    assert!(report.notes.iter().any(|n| n.starts_with("pages/")), "{:?}", report.notes);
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
    assert!(e.contains("pas de dossier app/"), "{e}");
    std::fs::remove_dir_all(&vide).unwrap();
}
