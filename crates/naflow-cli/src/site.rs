//! Ce qu'un site dit de lui-même (B-011b) : `naflow web <url>` y prend le nom de l'app, son
//! icône et la couleur de lancement, pour qu'une seule commande suffise.
//!
//! Sources, dans l'ordre : le manifeste web (`<link rel="manifest">` : `short_name`, `name`,
//! `icons`, `background_color`), puis `<link rel="apple-touch-icon">` et `<title>`.
//!
//! Tout ce qui vient du site est **non fiable** : tailles bornées, adresses http(s)
//! seulement, PNG vérifié (en-tête, carré, ≥ 48 px), nom nettoyé et raccourci, couleur
//! acceptée seulement en `#RGB` ou `#RRGGBB`. Un site injoignable ou incomplet n'empêche
//! rien : on garde alors les valeurs par défaut.

use url::Url;

use crate::host::Host;
use crate::icon;

/// Taille maximale de la page d'accueil lue.
pub const MAX_HTML: usize = 2 * 1024 * 1024;
/// Taille maximale du manifeste.
pub const MAX_MANIFEST: usize = 512 * 1024;
/// Taille maximale d'une icône.
pub const MAX_ICON: usize = 4 * 1024 * 1024;
/// Longueur maximale du nom affiché sous l'icône.
pub const MAX_NAME: usize = 30;

/// Ce que le site a fourni ; chaque champ vaut `None` s'il ne l'a pas fourni.
#[derive(Debug, Default, PartialEq)]
pub struct SiteInfo {
    /// Nom à afficher sous l'icône.
    pub name: Option<String>,
    /// Couleur de lancement, `#RRGGBB`.
    pub background: Option<String>,
    /// Icône PNG carrée vérifiée, et son adresse.
    pub icon: Option<(Vec<u8>, String)>,
    /// Icône « maskable » (PNG carré de 108 px au moins), avant-plan de l'icône adaptative
    /// Android, et son adresse.
    pub adaptive_icon: Option<(Vec<u8>, String)>,
    /// Ce qui a été trouvé ou non, pour l'utilisateur.
    pub notes: Vec<String>,
}

/// Lit le site `start` : page d'accueil, manifeste, icône.
pub fn discover(host: &dyn Host, start: &str) -> SiteInfo {
    let mut info = SiteInfo::default();
    let Ok(base) = Url::parse(start) else {
        info.notes.push(format!("adresse illisible : {start}"));
        return info;
    };
    let html = match host.fetch(base.as_str(), MAX_HTML) {
        Ok(bytes) => String::from_utf8_lossy(&bytes).into_owned(),
        Err(e) => {
            info.notes.push(format!("site injoignable ({e}) : nom et icône par défaut"));
            return info;
        }
    };
    let links = links(&html);
    let mut manifest = Manifest::default();
    // Le premier manifeste dont l'adresse est acceptée (http ou https).
    let manifests: Vec<&Link> = links.iter().filter(|l| l.has_rel("manifest")).collect();
    for href in manifests.iter().map(|l| l.href.as_str()).filter(|h| resolve(&base, h).is_none()) {
        info.notes.push(format!("adresse du manifeste refusée : {href}"));
    }
    match manifests.iter().find_map(|l| resolve(&base, &l.href)) {
        Some(url) => match host.fetch(url.as_str(), MAX_MANIFEST) {
            Ok(bytes) => match parse_manifest(&bytes, &url) {
                Ok(m) => {
                    info.notes.push(format!("manifeste lu : {url}"));
                    manifest = m;
                }
                Err(e) => info.notes.push(format!("manifeste illisible ({e}) : {url}")),
            },
            Err(e) => info.notes.push(format!("manifeste injoignable ({e}) : {url}")),
        },
        None if manifests.is_empty() => info.notes.push("pas de manifeste web (<link rel=\"manifest\">)".into()),
        None => {}
    }

    info.name = manifest
        .short_name
        .as_deref()
        .and_then(clean_name)
        .or_else(|| manifest.name.as_deref().and_then(clean_name))
        .or_else(|| title(&html).as_deref().and_then(clean_name));
    info.background = manifest.background.as_deref().and_then(normalize_color);

    // Icônes candidates : celles du manifeste (de la plus grande à la plus petite), puis
    // l'icône Apple de la page.
    let mut candidates = manifest.icons;
    candidates.extend(
        links
            .iter()
            .filter(|l| l.has_rel("apple-touch-icon"))
            .filter_map(|l| Some((resolve(&base, &l.href)?, l.side().unwrap_or(180)))),
    );
    for (url, _) in candidates {
        match host.fetch(url.as_str(), MAX_ICON) {
            Ok(bytes) => match icon::png_size(&bytes) {
                Some((w, h)) if w == h && w >= icon::MIN_SIDE => {
                    info.notes.push(format!("icône {w} × {h} px : {url}"));
                    info.icon = Some((bytes, url.to_string()));
                    break;
                }
                Some((w, h)) => {
                    info.notes.push(format!("icône ignorée ({w} × {h} px, carrée de 48 px au moins) : {url}"))
                }
                None => info.notes.push(format!("icône ignorée (pas un PNG) : {url}")),
            },
            Err(e) => info.notes.push(format!("icône injoignable ({e}) : {url}")),
        }
    }

    // Icône « maskable » : dessinée pour être rognée par le lanceur, donc idéale pour l'icône
    // adaptative d'Android (sa zone utile, un cercle de 80 %, tient dans la zone sûre).
    for (url, _) in manifest.maskable {
        match host.fetch(url.as_str(), MAX_ICON) {
            Ok(bytes) => match icon::png_size(&bytes) {
                Some((w, h)) if w == h && w >= icon::ADAPTIVE_MIN_SIDE => {
                    info.notes.push(format!("icône adaptative {w} × {h} px : {url}"));
                    info.adaptive_icon = Some((bytes, url.to_string()));
                    break;
                }
                Some((w, h)) => info.notes.push(format!(
                    "icône adaptative ignorée ({w} × {h} px, carrée de {} px au moins) : {url}",
                    icon::ADAPTIVE_MIN_SIDE
                )),
                None => info.notes.push(format!("icône adaptative ignorée (pas un PNG) : {url}")),
            },
            Err(e) => info.notes.push(format!("icône adaptative injoignable ({e}) : {url}")),
        }
    }
    info
}

/// Le manifeste web, réduit à ce qui sert.
#[derive(Debug, Default, PartialEq)]
struct Manifest {
    name: Option<String>,
    short_name: Option<String>,
    background: Option<String>,
    /// Icônes PNG « any », de la plus grande à la plus petite.
    icons: Vec<(Url, u32)>,
    /// Icônes PNG « maskable », de la plus grande à la plus petite.
    maskable: Vec<(Url, u32)>,
}

fn parse_manifest(bytes: &[u8], url: &Url) -> Result<Manifest, String> {
    let json: serde_json::Value = serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
    let text = |key: &str| json.get(key).and_then(|v| v.as_str()).map(str::to_string);
    // PNG seulement, triées de la plus grande à la plus petite. Une icône « maskable » serait
    // rognée comme icône classique : elle ne sert qu'à l'icône adaptative.
    let png_icons = |wanted: &str| {
        let mut found: Vec<(Url, u32)> = json
            .get("icons")
            .and_then(|v| v.as_array())
            .into_iter()
            .flatten()
            .filter_map(|icon| {
                let src = icon.get("src")?.as_str()?;
                let kind = icon.get("type").and_then(|v| v.as_str()).unwrap_or("");
                let purpose = icon.get("purpose").and_then(|v| v.as_str()).unwrap_or("any");
                let png = kind == "image/png" || (kind.is_empty() && src.to_ascii_lowercase().ends_with(".png"));
                if !png || !purpose.split_whitespace().any(|p| p == wanted) {
                    return None;
                }
                let side = icon.get("sizes").and_then(|v| v.as_str()).and_then(largest_square).unwrap_or(0);
                Some((resolve(url, src)?, side))
            })
            .collect();
        found.sort_by_key(|icon| std::cmp::Reverse(icon.1));
        found
    };
    Ok(Manifest {
        name: text("name"),
        short_name: text("short_name"),
        background: text("background_color"),
        icons: png_icons("any"),
        maskable: png_icons("maskable"),
    })
}

/// Plus grand côté carré d'un attribut `sizes` (`"48x48 192x192"`).
fn largest_square(sizes: &str) -> Option<u32> {
    sizes
        .split_whitespace()
        .filter_map(|s| {
            let (w, h) = s.to_ascii_lowercase().split_once('x').map(|(w, h)| (w.to_string(), h.to_string()))?;
            let (w, h): (u32, u32) = (w.parse().ok()?, h.parse().ok()?);
            (w == h).then_some(w)
        })
        .max()
}

/// Adresse absolue d'un lien de la page, http ou https seulement.
fn resolve(base: &Url, href: &str) -> Option<Url> {
    let url = base.join(href.trim()).ok()?;
    matches!(url.scheme(), "http" | "https").then_some(url)
}

/// Nom affichable : espaces réduits, sans caractère de contrôle, `MAX_NAME` caractères au plus.
fn clean_name(raw: &str) -> Option<String> {
    let words: Vec<&str> = raw.split_whitespace().collect();
    let joined: String = words.join(" ").chars().filter(|c| !c.is_control()).collect();
    let name: String = joined.chars().take(MAX_NAME).collect();
    let name = name.trim().to_string();
    (!name.is_empty()).then_some(name)
}

/// `#RGB` ou `#RRGGBB` → `#RRGGBB` en majuscules ; le reste (noms, rgb()…) est ignoré.
fn normalize_color(raw: &str) -> Option<String> {
    let hex = raw.trim().strip_prefix('#')?;
    if !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let full = match hex.len() {
        3 => hex.chars().flat_map(|c| [c, c]).collect(),
        6 => hex.to_string(),
        _ => return None,
    };
    Some(format!("#{}", full.to_ascii_uppercase()))
}

/// Une balise `<link>` de la page.
#[derive(Debug, PartialEq)]
struct Link {
    rel: String,
    href: String,
    sizes: Option<String>,
}

impl Link {
    fn has_rel(&self, rel: &str) -> bool {
        self.rel.split_whitespace().any(|r| r.eq_ignore_ascii_case(rel))
    }

    fn side(&self) -> Option<u32> {
        self.sizes.as_deref().and_then(largest_square)
    }
}

/// Les balises `<link rel=… href=…>` de la page (analyse volontairement simple : attributs
/// entre guillemets doubles, simples ou sans guillemets).
fn links(html: &str) -> Vec<Link> {
    let lower = html.to_ascii_lowercase();
    let mut found = Vec::new();
    let mut from = 0;
    while let Some(start) = lower[from..].find("<link") {
        let start = from + start + "<link".len();
        let end = lower[start..].find('>').map_or(lower.len(), |e| start + e);
        let attrs = attributes(&html[start..end]);
        let get = |name: &str| attrs.iter().find(|(k, _)| k == name).map(|(_, v)| decode(v));
        if let (Some(rel), Some(href)) = (get("rel"), get("href")) {
            found.push(Link { rel, href, sizes: get("sizes") });
        }
        from = end;
    }
    found
}

fn attributes(tag: &str) -> Vec<(String, String)> {
    let mut attrs = Vec::new();
    let mut rest = tag;
    loop {
        rest = rest.trim_start_matches(|c: char| c.is_whitespace() || c == '/');
        let Some(eq) = rest.find('=') else { break };
        let name = rest[..eq].trim().to_ascii_lowercase();
        let after = rest[eq + 1..].trim_start();
        let (value, next) = match after.chars().next() {
            Some(q @ ('"' | '\'')) => match after[1..].find(q) {
                Some(close) => (&after[1..1 + close], &after[close + 2..]),
                None => (&after[1..], ""),
            },
            _ => {
                let end = after.find(char::is_whitespace).unwrap_or(after.len());
                (&after[..end], &after[end..])
            }
        };
        // Un nom contenant un espace vient d'un attribut sans valeur (`<link async rel=…>`).
        let name = name.rsplit(char::is_whitespace).next().unwrap_or_default().to_string();
        attrs.push((name, value.to_string()));
        rest = next;
    }
    attrs
}

/// Le contenu de `<title>`, s'il y en a un.
fn title(html: &str) -> Option<String> {
    let lower = html.to_ascii_lowercase();
    let open = lower.find("<title")?;
    let start = open + lower[open..].find('>')? + 1;
    let end = start + lower[start..].find("</title")?;
    Some(decode(&html[start..end]))
}

/// Entités HTML courantes.
fn decode(text: &str) -> String {
    text.replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&apos;", "'")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&nbsp;", " ")
        .replace("&amp;", "&")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::host::fake::FakeHost;

    /// Un PNG minimal (en-tête suffisant pour `png_size`) de `side` × `side` px.
    fn png(side: u32) -> Vec<u8> {
        let mut b = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0, 0, 0, 13];
        b.extend_from_slice(b"IHDR");
        b.extend_from_slice(&side.to_be_bytes());
        b.extend_from_slice(&side.to_be_bytes());
        b.extend_from_slice(&[8, 6, 0, 0, 0]);
        b
    }

    const ACCUEIL: &str = r#"<!doctype html><html><head>
        <meta charset="utf-8"><title>  La Boulangerie &amp; Cie — Accueil </title>
        <link rel="stylesheet" href="/style.css">
        <link rel=manifest href="/site.webmanifest">
        <link rel="apple-touch-icon" sizes="180x180" href="apple.png">
      </head><body>…</body></html>"#;

    const MANIFESTE: &str = r##"{
        "name": "La Boulangerie de la Gare",
        "short_name": "Boulangerie",
        "background_color": "#fa0",
        "icons": [
          {"src": "/icones/96.png", "sizes": "96x96", "type": "image/png"},
          {"src": "/icones/512-masque.png", "sizes": "512x512", "type": "image/png", "purpose": "maskable"},
          {"src": "icones/512.png", "sizes": "512x512", "type": "image/png", "purpose": "any maskable"},
          {"src": "/icones/logo.svg", "sizes": "any", "type": "image/svg+xml"}
        ]
    }"##;

    fn site() -> FakeHost {
        FakeHost::new()
            .page("https://boulangerie.fr/", ACCUEIL)
            .page("https://boulangerie.fr/site.webmanifest", MANIFESTE)
            .page("https://boulangerie.fr/icones/512.png", png(512))
            .page("https://boulangerie.fr/icones/96.png", png(96))
            .page("https://boulangerie.fr/apple.png", png(180))
    }

    #[test]
    fn nom_icone_et_couleur_tires_du_manifeste() {
        let host = site();
        let info = discover(&host, "https://boulangerie.fr/");
        assert_eq!(info.name.as_deref(), Some("Boulangerie"), "short_name d'abord");
        assert_eq!(info.background.as_deref(), Some("#FFAA00"));
        let (bytes, url) = info.icon.unwrap();
        assert_eq!(url, "https://boulangerie.fr/icones/512.png", "la plus grande « any », pas la seule maskable");
        assert_eq!(icon::png_size(&bytes), Some((512, 512)));
        // Icône adaptative : la maskable injoignable est notée, la suivante (« any maskable ») prise.
        let (_, url) = info.adaptive_icon.unwrap();
        assert_eq!(url, "https://boulangerie.fr/icones/512.png");
        assert!(info.notes.iter().any(|n| n.starts_with("icône adaptative injoignable")), "{:?}", info.notes);
    }

    #[test]
    fn icone_maskable_trop_petite_ignoree() {
        let manifeste =
            r#"{"icons": [{"src": "/m.png", "sizes": "96x96", "type": "image/png", "purpose": "maskable"}]}"#;
        let host = FakeHost::new()
            .page("https://boulangerie.fr/", ACCUEIL)
            .page("https://boulangerie.fr/site.webmanifest", manifeste)
            .page("https://boulangerie.fr/m.png", png(96));
        let info = discover(&host, "https://boulangerie.fr/");
        assert!(info.adaptive_icon.is_none());
        assert!(info.notes.iter().any(|n| n.contains("icône adaptative ignorée (96 × 96 px")), "{:?}", info.notes);
    }

    #[test]
    fn sans_manifeste_titre_et_icone_apple() {
        let host = FakeHost::new()
            .page("https://boulangerie.fr/", ACCUEIL.replace("rel=manifest", "rel=preload"))
            .page("https://boulangerie.fr/apple.png", png(180));
        let info = discover(&host, "https://boulangerie.fr/");
        assert_eq!(info.name.as_deref(), Some("La Boulangerie & Cie — Accueil"), "titre décodé, espaces réduits");
        assert_eq!(info.background, None);
        assert_eq!(info.icon.unwrap().1, "https://boulangerie.fr/apple.png");
    }

    #[test]
    fn icone_invalide_ignoree_au_profit_de_la_suivante() {
        let host = site().page("https://boulangerie.fr/icones/512.png", b"<html>pas une image</html>".to_vec());
        let info = discover(&host, "https://boulangerie.fr/");
        assert_eq!(info.icon.unwrap().1, "https://boulangerie.fr/icones/96.png");
        assert!(info.notes.iter().any(|n| n.starts_with("icône ignorée (pas un PNG)")), "{:?}", info.notes);
    }

    #[test]
    fn site_injoignable_rien_n_est_bloque() {
        let info = discover(&FakeHost::new(), "https://hors-ligne.fr/");
        assert_eq!((info.name, info.background, info.icon), (None, None, None));
        assert!(info.notes[0].starts_with("site injoignable"), "{:?}", info.notes);
    }

    #[test]
    fn contenu_hostile_neutralise() {
        let manifeste = r##"{"short_name": "\u0007  Mon\napp  ", "background_color": "red",
            "icons": [{"src": "file:///etc/passwd", "type": "image/png", "sizes": "512x512"},
                      {"src": "javascript:alert(1).png", "sizes": "512x512"}]}"##;
        let host = FakeHost::new()
            .page(
                "https://site.fr/",
                r#"<link rel="manifest" href="data:application/json,{}"><link rel="manifest" href="/m.json">"#,
            )
            .page("https://site.fr/m.json", manifeste);
        let info = discover(&host, "https://site.fr/");
        assert_eq!(info.name.as_deref(), Some("Mon app"), "contrôles et espaces retirés");
        assert_eq!(info.background, None, "couleur nommée ignorée");
        assert_eq!(info.icon, None);
        assert!(
            host.fetched.borrow().iter().all(|u| u.starts_with("https://")),
            "jamais autre chose que http(s) : {:?}",
            host.fetched.borrow()
        );
    }

    #[test]
    fn analyse_des_balises() {
        let l = links(r#"<LINK REL='icon shortcut' HREF='/a.png' sizes="16x16 32x32"/><link href=b rel=x>"#);
        assert_eq!(
            l[0],
            Link { rel: "icon shortcut".into(), href: "/a.png".into(), sizes: Some("16x16 32x32".into()) }
        );
        assert!(l[0].has_rel("icon") && l[0].has_rel("SHORTCUT"));
        assert_eq!(l[0].side(), Some(32));
        assert_eq!(l[1].href, "b");
        assert_eq!(largest_square("48x48 192X192 any 300x200"), Some(192));
        assert_eq!(normalize_color("#1e3a5f"), Some("#1E3A5F".into()));
        assert_eq!(clean_name(&"é".repeat(40)).map(|n| n.chars().count()), Some(MAX_NAME), "nom raccourci");
        assert_eq!(clean_name(" \t\n "), None);
        assert_eq!(normalize_color("#12345"), None);
    }
}
