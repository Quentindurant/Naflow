use super::*;

fn p(s: &str) -> Pattern {
    Pattern::parse(s).unwrap()
}

fn params(pattern: &str, path: &str) -> Option<Vec<(String, Vec<String>)>> {
    p(pattern).matches(path).map(|params| params.0)
}

fn v(items: &[&str]) -> Vec<String> {
    items.iter().map(|s| s.to_string()).collect()
}

#[test]
fn segments_fixes_et_dynamiques() {
    assert_eq!(params("/", "/"), Some(vec![]));
    assert_eq!(params("/", ""), Some(vec![]));
    assert_eq!(params("/produits", "/produits"), Some(vec![]));
    assert_eq!(params("/produits", "/produits/"), Some(vec![]), "/ final ignoré");
    assert_eq!(params("/produits", "/produit"), None);
    assert_eq!(params("/produits", "/produits/42"), None);
    assert_eq!(params("/produits/[id]", "/produits/42"), Some(vec![("id".into(), v(&["42"]))]));
    assert_eq!(params("/produits/[id]", "/produits"), None);
    assert_eq!(
        params("/[categorie]/[id]", "/livres/7?tri=prix#haut"),
        Some(vec![("categorie".into(), v(&["livres"])), ("id".into(), v(&["7"]))]),
        "requête et ancre ignorées"
    );
}

#[test]
fn attrape_tout_et_groupes() {
    assert_eq!(params("/docs/[...slug]", "/docs/a/b"), Some(vec![("slug".into(), v(&["a", "b"]))]));
    assert_eq!(params("/docs/[...slug]", "/docs"), None, "au moins un segment");
    assert_eq!(params("/docs/[[...slug]]", "/docs"), Some(vec![("slug".into(), vec![])]));
    assert_eq!(params("/docs/[[...slug]]", "/docs/a"), Some(vec![("slug".into(), v(&["a"]))]));
    assert_eq!(params("/(boutique)/panier", "/panier"), Some(vec![]), "groupe invisible");
    assert!(p("/(boutique)/panier").same_as(&p("/panier")));
    let decoded = p("/recherche/[q]").matches("/recherche/caf%C3%A9%20cr%C3%A8me").unwrap();
    assert_eq!(decoded.get("q"), Some("café crème"));
    assert_eq!(p("/[x]").matches("/100%").unwrap().get("x"), Some("100%"), "séquence invalide gardée");
}

#[test]
fn motifs_invalides() {
    for (motif, raison) in [
        ("produits", "commence par /"),
        ("/docs/[...slug]/fin", "attrape-tout"),
        ("/[]", "invalide"),
        ("/[a b]", "invalide"),
        ("/[1id]", "invalide"),
        ("/[id]/[id]", "répété"),
        ("/a[b", "mal formé"),
    ] {
        let err = Pattern::parse(motif).unwrap_err();
        assert!(err.to_string().contains(raison), "{motif} : {err}");
    }
}

#[test]
fn priorites_de_next() {
    let routes = Routes::new()
        .page("/produits/[id]", |_| text("dynamique"))
        .page("/produits/nouveau", |_| text("fixe"))
        .page("/produits/[...reste]", |_| text("attrape-tout"))
        .page("/[[...tout]]", |_| text("facultatif"))
        .page("/[section]/liste", |_| text("section"));
    let motif = |path: &str| routes.resolve(path).map(|(p, _)| p.as_str().to_string());
    assert_eq!(motif("/produits/nouveau").as_deref(), Some("/produits/nouveau"));
    assert_eq!(motif("/produits/42").as_deref(), Some("/produits/[id]"));
    assert_eq!(motif("/produits/42/avis").as_deref(), Some("/produits/[...reste]"));
    assert_eq!(motif("/produits/liste").as_deref(), Some("/produits/[id]"), "fixe avant dynamique, niveau par niveau");
    assert_eq!(motif("/").as_deref(), Some("/[[...tout]]"));
    assert_eq!(motif("/a/b/c").as_deref(), Some("/[[...tout]]"));
    assert!(Routes::new().page("/", |_| text("x")).resolve("/inconnue").is_none());
}

#[test]
#[should_panic(expected = "en conflit")]
fn deux_motifs_equivalents_sont_refuses() {
    let _ = Routes::new().page("/a/[x]", |_| text("1")).page("/a/[y]", |_| text("2"));
}

#[test]
#[should_panic(expected = "invalide")]
fn un_motif_invalide_est_refuse_au_demarrage() {
    let _ = Routes::new().page("/[...a]/b", |_| text("1"));
}

#[test]
fn layouts_par_prefixe() {
    assert!(p("/produits").matches_prefix("/produits").is_some());
    assert!(p("/produits").matches_prefix("/produits/42/avis").is_some());
    assert!(p("/produits").matches_prefix("/prod").is_none());
    assert_eq!(p("/u/[id]").matches_prefix("/u/7/profil").unwrap().get("id"), Some("7"));
    assert!(p("/").matches_prefix("/tout/ce/qui/existe").is_some());
    let routes = Routes::new().layout("/produits/[id]", |_, c| c).layout("/", |_, c| c).layout("/produits", |_, c| c);
    let ordre: Vec<&str> =
        routes.layouts_for("/produits/3").iter().map(|(i, _)| routes.layouts[*i].0.as_str()).collect();
    assert_eq!(ordre, ["/", "/produits", "/produits/[id]"], "du plus englobant au plus précis");
}

#[test]
#[should_panic(expected = "deux layouts")]
fn deux_layouts_pour_les_memes_adresses_sont_refuses() {
    let _ = Routes::new().layout("/a/[x]", |_, c| c).layout("/a/[y]", |_, c| c);
}
