//! Les variables `NEXT_PUBLIC_*` d'une app Next.js (B-101c5) : Next.js les remplace par leur
//! valeur au build du site. `naflow init --natif` fait de même dans le code converti, avec
//! les valeurs du build de production.

use std::collections::BTreeMap;
use std::path::Path;

/// Les fichiers lus pour un build de production, du plus prioritaire au moins prioritaire
/// (l'ordre de Next.js) : une variable prend la valeur du premier fichier qui la définit.
pub const ENV_FILES: [&str; 4] = [".env.production.local", ".env.local", ".env.production", ".env"];

/// Une variable `NEXT_PUBLIC_*` : sa valeur, ou la raison pour laquelle elle n'est pas
/// reprise (`$AUTRE`, que Next.js remplacerait par une autre variable), et le fichier.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PublicVar {
    pub value: Result<String, String>,
    pub file: &'static str,
}

/// Les variables `NEXT_PUBLIC_*` des fichiers `.env*` de `dir` (l'app Next.js).
pub type PublicEnv = BTreeMap<String, PublicVar>;

/// Taille maximale d'un fichier `.env` lu.
const MAX_ENV: u64 = 256 * 1024;

/// Lit les variables `NEXT_PUBLIC_*` de l'app Next.js `dir`. Un fichier absent ou trop gros
/// est ignoré ; les autres variables (celles du serveur) ne sont jamais lues.
pub fn read_public_env(dir: &Path) -> PublicEnv {
    let mut env = PublicEnv::new();
    for file in ENV_FILES {
        let path = dir.join(file);
        let Some(text) = crate::resolve::read_capped(&path, MAX_ENV) else { continue };
        for (name, value) in parse_env(&text) {
            if name.starts_with("NEXT_PUBLIC_") {
                env.entry(name).or_insert(PublicVar { value, file });
            }
        }
    }
    env
}

/// Le format dotenv : `NOM=valeur`, `export NOM=valeur`, commentaires `#`, valeurs entre
/// `'…'` (telles quelles), `"…"` (avec `\n`) ou nues (sans le commentaire de fin). Une
/// valeur qui demande une expansion (`$AUTRE`) est refusée plutôt que mal reprise.
pub fn parse_env(text: &str) -> Vec<(String, Result<String, String>)> {
    let mut out = Vec::new();
    let mut lines = text.lines();
    while let Some(line) = lines.next() {
        let line = line.trim();
        let line = line.strip_prefix("export ").map(str::trim_start).unwrap_or(line);
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((name, rest)) = line.split_once('=') else { continue };
        let name = name.trim();
        if name.is_empty() || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') {
            continue;
        }
        let rest = rest.trim_start();
        let expansion = || Err("demande l'expansion d'une autre variable ($…), non reprise".to_string());
        let value = if let Some(body) = rest.strip_prefix('\'') {
            match body.find('\'') {
                Some(end) => Ok(body[..end].to_string()),
                None => continue,
            }
        } else if let Some(body) = rest.strip_prefix('"') {
            // Une valeur entre guillemets peut tenir sur plusieurs lignes.
            let mut body = body.to_string();
            while !closing_quote(&body) {
                match lines.next() {
                    Some(next) => {
                        body.push('\n');
                        body.push_str(next);
                    }
                    None => break,
                }
            }
            let Some(end) = closing_quote_at(&body) else { continue };
            let raw = &body[..end];
            if raw.contains('$') {
                expansion()
            } else {
                Ok(raw.replace("\\n", "\n").replace("\\\"", "\""))
            }
        } else {
            let raw = match rest.find(" #") {
                Some(i) => &rest[..i],
                None => rest,
            }
            .trim_end();
            if raw.contains('$') {
                expansion()
            } else {
                Ok(raw.to_string())
            }
        };
        out.push((name.to_string(), value));
    }
    out
}

fn closing_quote(body: &str) -> bool {
    closing_quote_at(body).is_some()
}

/// La position du `"` qui ferme la valeur (pas un `\"`).
fn closing_quote_at(body: &str) -> Option<usize> {
    let bytes = body.as_bytes();
    (0..bytes.len()).find(|&i| bytes[i] == b'"' && (i == 0 || bytes[i - 1] != b'\\'))
}
