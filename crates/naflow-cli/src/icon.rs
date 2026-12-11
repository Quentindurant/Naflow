//! Icône de l'app : le PNG de `app.icone` devient la ressource Android `@mipmap/ic_launcher`.
//!
//! Sans dépendance : on lit seulement l'en-tête du PNG (signature et bloc `IHDR`) pour
//! vérifier le format et la taille, puis on copie le fichier tel quel dans le dossier de
//! densité qui correspond à sa taille. Android le réduit pour les écrans moins denses.

use std::path::{Path, PathBuf};

use naflow_config::ANDROID_RES_DIR;

use crate::CliError;

/// Signature d'un fichier PNG.
const PNG_SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', b'\r', b'\n', 0x1a, b'\n'];

/// Taille maximale acceptée pour l'icône (protection contre un fichier aberrant).
pub const MAX_ICON_SIZE: u64 = 4 * 1024 * 1024;

/// Côté minimal (en pixels) : l'icône de lanceur fait 48 dp, soit 48 px en densité `mdpi`.
pub const MIN_SIDE: u32 = 48;

/// Côté recommandé : 512 px (Google Play demande une icône de 512 × 512).
pub const RECOMMENDED_SIDE: u32 = 512;

/// Largeur et hauteur d'un PNG, lues dans son en-tête.
pub fn png_size(bytes: &[u8]) -> Option<(u32, u32)> {
    if bytes.len() < 24 || bytes[..8] != PNG_SIGNATURE || &bytes[12..16] != b"IHDR" {
        return None;
    }
    let width = u32::from_be_bytes(bytes[16..20].try_into().ok()?);
    let height = u32::from_be_bytes(bytes[20..24].try_into().ok()?);
    (width > 0 && height > 0).then_some((width, height))
}

/// Dossier de densité Android pour une icône de `side` pixels (48 dp à cette densité).
pub fn density_folder(side: u32) -> Option<&'static str> {
    [(192, "mipmap-xxxhdpi"), (144, "mipmap-xxhdpi"), (96, "mipmap-xhdpi"), (72, "mipmap-hdpi"), (48, "mipmap-mdpi")]
        .into_iter()
        .find(|(min, _)| side >= *min)
        .map(|(_, folder)| folder)
}

/// Icône vérifiée, prête à être écrite.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Icon {
    /// Chemin relatif au projet (`app.icone`).
    pub path: String,
    /// Côté en pixels (l'icône est carrée).
    pub side: u32,
    /// Contenu du fichier.
    pub bytes: Vec<u8>,
}

impl Icon {
    /// Dossier de densité où l'icône est placée.
    pub fn folder(&self) -> &'static str {
        density_folder(self.side).expect("taille vérifiée au chargement")
    }
}

/// Lit et vérifie l'icône `path` (relative au projet `dir`) : PNG, carrée, au moins 48 px.
pub fn load(dir: &Path, path: &str) -> Result<Icon, CliError> {
    let file = dir.join(path);
    let size = std::fs::metadata(&file)
        .map_err(|e| CliError::new(format!("app.icone : {} introuvable ({e})", file.display())))?
        .len();
    if size > MAX_ICON_SIZE {
        return Err(CliError::new(format!("app.icone : « {path} » est trop lourde ({size} octets, 4 Mo au plus)")));
    }
    let bytes = std::fs::read(&file)
        .map_err(|e| CliError::new(format!("app.icone : lecture de {} impossible : {e}", file.display())))?;
    let (width, height) = png_size(&bytes)
        .ok_or_else(|| CliError::new(format!("app.icone : « {path} » n'est pas une image PNG valide")))?;
    if width != height {
        return Err(CliError::new(format!(
            "app.icone : « {path} » fait {width} × {height} px ; l'icône doit être carrée \
             ({RECOMMENDED_SIDE} × {RECOMMENDED_SIDE} recommandé)"
        )));
    }
    if width < MIN_SIDE {
        return Err(CliError::new(format!(
            "app.icone : « {path} » fait {width} × {height} px ; il faut au moins {MIN_SIDE} × {MIN_SIDE} \
             ({RECOMMENDED_SIDE} × {RECOMMENDED_SIDE} recommandé)"
        )));
    }
    Ok(Icon { path: path.to_string(), side: width, bytes })
}

/// Écrit le dossier de ressources Android (`.naflow/android/res`) : l'icône seule, dans le
/// dossier de sa densité. Le dossier est recréé à chaque fois (pas de reste d'une icône
/// précédente). Renvoie le chemin du fichier écrit.
pub fn write_android_resources(dir: &Path, icon: &Icon) -> Result<PathBuf, CliError> {
    let res = dir.join(ANDROID_RES_DIR);
    let fail =
        |what: &Path, e: std::io::Error| CliError::new(format!("écriture de {} impossible : {e}", what.display()));
    if res.exists() {
        std::fs::remove_dir_all(&res).map_err(|e| fail(&res, e))?;
    }
    let folder = res.join(icon.folder());
    std::fs::create_dir_all(&folder).map_err(|e| fail(&folder, e))?;
    // Le dossier .naflow/ est généré : on le signale à git, même si le projet ne l'ignore pas.
    let naflow_dir = dir.join(".naflow");
    let ignore = naflow_dir.join(".gitignore");
    if !ignore.exists() {
        std::fs::write(&ignore, "# Généré par la CLI naflow depuis naflow.toml : ne pas versionner.\n*\n")
            .map_err(|e| fail(&ignore, e))?;
    }
    let file = folder.join("ic_launcher.png");
    std::fs::write(&file, &icon.bytes).map_err(|e| fail(&file, e))?;
    Ok(file)
}

/// En-tête PNG minimal (signature + IHDR) de `w` × `h` pixels, pour les tests.
#[cfg(test)]
pub(crate) fn test_png(w: u32, h: u32) -> Vec<u8> {
    let mut bytes = PNG_SIGNATURE.to_vec();
    bytes.extend_from_slice(&13u32.to_be_bytes());
    bytes.extend_from_slice(b"IHDR");
    bytes.extend_from_slice(&w.to_be_bytes());
    bytes.extend_from_slice(&h.to_be_bytes());
    bytes.extend_from_slice(&[8, 6, 0, 0, 0]);
    bytes
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::icon::test_png as png;

    fn temp(test: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("naflow-icone-{test}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("assets")).unwrap();
        dir
    }

    #[test]
    fn taille_lue_dans_l_en_tete() {
        assert_eq!(png_size(&png(512, 512)), Some((512, 512)));
        assert_eq!(png_size(&png(300, 200)), Some((300, 200)));
        assert_eq!(png_size(b"GIF89a................................"), None);
        assert_eq!(png_size(&png(512, 512)[..20]), None, "en-tête tronqué");
        assert_eq!(png_size(&png(0, 0)), None);
    }

    #[test]
    fn densite_selon_la_taille() {
        assert_eq!(density_folder(512), Some("mipmap-xxxhdpi"));
        assert_eq!(density_folder(192), Some("mipmap-xxxhdpi"));
        assert_eq!(density_folder(150), Some("mipmap-xxhdpi"));
        assert_eq!(density_folder(96), Some("mipmap-xhdpi"));
        assert_eq!(density_folder(72), Some("mipmap-hdpi"));
        assert_eq!(density_folder(48), Some("mipmap-mdpi"));
        assert_eq!(density_folder(47), None);
    }

    #[test]
    fn icones_refusees_avec_une_explication() {
        let dir = temp("refus");
        for (nom, contenu, attendu) in [
            ("absente.png", None, "introuvable"),
            ("texte.png", Some(b"pas une image".to_vec()), "pas une image PNG"),
            ("large.png", Some(png(300, 200)), "carrée"),
            ("petite.png", Some(png(32, 32)), "au moins 48"),
        ] {
            if let Some(contenu) = contenu {
                std::fs::write(dir.join("assets").join(nom), contenu).unwrap();
            }
            let e = load(&dir, &format!("assets/{nom}")).unwrap_err().to_string();
            assert!(e.contains("app.icone") && e.contains(attendu), "{nom} : {e}");
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn ressources_ecrites_puis_remplacees() {
        let dir = temp("ecriture");
        std::fs::write(dir.join("assets/icone.png"), png(512, 512)).unwrap();
        let icone = load(&dir, "assets/icone.png").unwrap();
        let fichier = write_android_resources(&dir, &icone).unwrap();
        assert_eq!(fichier, dir.join(".naflow/android/res/mipmap-xxxhdpi/ic_launcher.png"));
        assert_eq!(std::fs::read(&fichier).unwrap(), png(512, 512));
        assert!(std::fs::read_to_string(dir.join(".naflow/.gitignore")).unwrap().contains('*'));

        // Une icône plus petite : l'ancienne densité disparaît.
        std::fs::write(dir.join("assets/icone.png"), png(96, 96)).unwrap();
        let icone = load(&dir, "assets/icone.png").unwrap();
        write_android_resources(&dir, &icone).unwrap();
        assert!(dir.join(".naflow/android/res/mipmap-xhdpi/ic_launcher.png").is_file());
        assert!(!dir.join(".naflow/android/res/mipmap-xxxhdpi").exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
