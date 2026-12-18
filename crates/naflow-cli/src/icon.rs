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
    load_checked(dir, path, "app.icone", MIN_SIDE)
}

/// Côté minimal de l'avant-plan d'une icône adaptative : 108 dp à la densité de référence.
pub const ADAPTIVE_MIN_SIDE: u32 = 108;

/// Lit et vérifie l'avant-plan d'une icône adaptative (`app.icone_adaptative`) : PNG,
/// carré, au moins 108 px (432 × 432 recommandé).
pub fn load_adaptive(dir: &Path, path: &str) -> Result<Icon, CliError> {
    load_checked(dir, path, "app.icone_adaptative", ADAPTIVE_MIN_SIDE)
}

fn load_checked(dir: &Path, path: &str, field: &str, min_side: u32) -> Result<Icon, CliError> {
    let file = dir.join(path);
    let size = std::fs::metadata(&file)
        .map_err(|e| CliError::new(format!("{field} : {} introuvable ({e})", file.display())))?
        .len();
    if size > MAX_ICON_SIZE {
        return Err(CliError::new(format!("{field} : « {path} » est trop lourde ({size} octets, 4 Mo au plus)")));
    }
    let bytes = std::fs::read(&file)
        .map_err(|e| CliError::new(format!("{field} : lecture de {} impossible : {e}", file.display())))?;
    let (width, height) = png_size(&bytes)
        .ok_or_else(|| CliError::new(format!("{field} : « {path} » n'est pas une image PNG valide")))?;
    if width != height {
        return Err(CliError::new(format!(
            "{field} : « {path} » fait {width} × {height} px ; l'icône doit être carrée \
             ({RECOMMENDED_SIDE} × {RECOMMENDED_SIDE} recommandé)"
        )));
    }
    if width < min_side {
        return Err(CliError::new(format!(
            "{field} : « {path} » fait {width} × {height} px ; il faut au moins {min_side} × {min_side} \
             ({RECOMMENDED_SIDE} × {RECOMMENDED_SIDE} recommandé)"
        )));
    }
    Ok(Icon { path: path.to_string(), side: width, bytes })
}

/// Dossier de densité de l'avant-plan d'une icône adaptative de `side` pixels (108 dp à
/// cette densité).
pub fn adaptive_density_folder(side: u32) -> &'static str {
    [(432, "mipmap-xxxhdpi"), (324, "mipmap-xxhdpi"), (216, "mipmap-xhdpi"), (162, "mipmap-hdpi")]
        .into_iter()
        .find(|(min, _)| side >= *min)
        .map_or("mipmap-mdpi", |(_, folder)| folder)
}

/// Retrait de l'avant-plan sur chaque bord (fraction de 108 dp). Une icône « maskable » du
/// web garde son contenu utile dans le cercle central de 80 % ; Android garantit un cercle
/// de 66 dp sur 108. L'image est donc réduite à 66 / 0,8 = 82,5 dp, soit un retrait de
/// (108 − 82,5) / 2 / 108 ≈ 11,8 %. Elle couvre encore les 72 dp visibles.
pub const ADAPTIVE_INSET: &str = "11.8%";

/// Le fichier `mipmap-anydpi-v26/ic_launcher.xml` d'une icône adaptative.
pub fn adaptive_icon_xml() -> String {
    format!(
        r#"<?xml version="1.0" encoding="utf-8"?>
<!-- Généré par la CLI naflow depuis naflow.toml (app.icone_adaptative). -->
<adaptive-icon xmlns:android="http://schemas.android.com/apk/res/android">
    <background android:drawable="@color/ic_launcher_background"/>
    <foreground>
        <inset android:drawable="@mipmap/ic_launcher_foreground" android:inset="{ADAPTIVE_INSET}"/>
    </foreground>
</adaptive-icon>
"#
    )
}

/// Le fichier `values/ic_launcher_background.xml` : la couleur de fond (format Android
/// `#AARRGGBB`).
pub fn adaptive_background_xml(color: naflow_config::Color) -> String {
    format!(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<resources>\n    \
         <color name=\"ic_launcher_background\">#{:08X}</color>\n</resources>\n",
        color.to_argb()
    )
}

/// Écrit le dossier de ressources Android (`.naflow/android/res`) : l'icône simple dans le
/// dossier de sa densité, et l'icône adaptative (avant-plan, fond, XML) si elle est donnée.
/// Le dossier est recréé à chaque fois (pas de reste d'une icône précédente). Renvoie les
/// fichiers écrits.
pub fn write_android_resources(
    dir: &Path,
    icon: Option<&Icon>,
    adaptive: Option<(&Icon, naflow_config::Color)>,
) -> Result<Vec<PathBuf>, CliError> {
    let res = dir.join(ANDROID_RES_DIR);
    let fail =
        |what: &Path, e: std::io::Error| CliError::new(format!("écriture de {} impossible : {e}", what.display()));
    if res.exists() {
        std::fs::remove_dir_all(&res).map_err(|e| fail(&res, e))?;
    }
    // Le dossier .naflow/ est généré : on le signale à git, même si le projet ne l'ignore pas.
    let naflow_dir = dir.join(".naflow");
    std::fs::create_dir_all(&naflow_dir).map_err(|e| fail(&naflow_dir, e))?;
    let ignore = naflow_dir.join(".gitignore");
    if !ignore.exists() {
        std::fs::write(&ignore, "# Généré par la CLI naflow depuis naflow.toml : ne pas versionner.\n*\n")
            .map_err(|e| fail(&ignore, e))?;
    }
    let mut written = Vec::new();
    let mut write = |folder: &str, name: &str, bytes: &[u8]| -> Result<(), CliError> {
        let folder = res.join(folder);
        std::fs::create_dir_all(&folder).map_err(|e| fail(&folder, e))?;
        let file = folder.join(name);
        std::fs::write(&file, bytes).map_err(|e| fail(&file, e))?;
        written.push(file);
        Ok(())
    };
    if let Some(icon) = icon {
        write(icon.folder(), "ic_launcher.png", &icon.bytes)?;
    }
    if let Some((foreground, background)) = adaptive {
        write(adaptive_density_folder(foreground.side), "ic_launcher_foreground.png", &foreground.bytes)?;
        write("values", "ic_launcher_background.xml", adaptive_background_xml(background).as_bytes())?;
        write("mipmap-anydpi-v26", "ic_launcher.xml", adaptive_icon_xml().as_bytes())?;
    }
    Ok(written)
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
        let fichiers = write_android_resources(&dir, Some(&icone), None).unwrap();
        assert_eq!(fichiers, [dir.join(".naflow/android/res/mipmap-xxxhdpi/ic_launcher.png")]);
        assert_eq!(std::fs::read(&fichiers[0]).unwrap(), png(512, 512));
        assert!(std::fs::read_to_string(dir.join(".naflow/.gitignore")).unwrap().contains('*'));

        // Une icône plus petite : l'ancienne densité disparaît.
        std::fs::write(dir.join("assets/icone.png"), png(96, 96)).unwrap();
        let icone = load(&dir, "assets/icone.png").unwrap();
        write_android_resources(&dir, Some(&icone), None).unwrap();
        assert!(dir.join(".naflow/android/res/mipmap-xhdpi/ic_launcher.png").is_file());
        assert!(!dir.join(".naflow/android/res/mipmap-xxxhdpi").exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn icone_adaptative_avant_plan_fond_et_xml() {
        let dir = temp("adaptative");
        std::fs::write(dir.join("assets/masque.png"), png(432, 432)).unwrap();
        let avant_plan = load_adaptive(&dir, "assets/masque.png").unwrap();
        let fond = naflow_config::Color { r: 0x1E, g: 0x3A, b: 0x5F, a: 0xFF };
        let fichiers = write_android_resources(&dir, None, Some((&avant_plan, fond))).unwrap();
        let res = dir.join(".naflow/android/res");
        assert_eq!(
            fichiers,
            [
                res.join("mipmap-xxxhdpi/ic_launcher_foreground.png"),
                res.join("values/ic_launcher_background.xml"),
                res.join("mipmap-anydpi-v26/ic_launcher.xml"),
            ]
        );
        let couleur = std::fs::read_to_string(&fichiers[1]).unwrap();
        assert!(couleur.contains(r#"<color name="ic_launcher_background">#FF1E3A5F</color>"#), "{couleur}");
        let xml = std::fs::read_to_string(&fichiers[2]).unwrap();
        assert!(xml.contains("<adaptive-icon") && xml.contains("@color/ic_launcher_background"), "{xml}");
        assert!(xml.contains(r#"android:drawable="@mipmap/ic_launcher_foreground" android:inset="11.8%""#), "{xml}");

        // Densité de l'avant-plan : 108 dp à chaque densité.
        let densites: Vec<_> =
            [108, 161, 162, 216, 324, 432, 1024].iter().map(|&s| adaptive_density_folder(s)).collect();
        assert_eq!(
            densites,
            [
                "mipmap-mdpi",
                "mipmap-mdpi",
                "mipmap-hdpi",
                "mipmap-xhdpi",
                "mipmap-xxhdpi",
                "mipmap-xxxhdpi",
                "mipmap-xxxhdpi"
            ]
        );
        // Trop petit pour un avant-plan.
        std::fs::write(dir.join("assets/petit.png"), png(96, 96)).unwrap();
        let e = load_adaptive(&dir, "assets/petit.png").unwrap_err().to_string();
        assert!(e.contains("app.icone_adaptative") && e.contains("108 × 108"), "{e}");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn retrait_de_l_avant_plan_coherent() {
        // Le cercle utile de 80 % d'une icône « maskable » doit tenir dans les 66 dp garantis
        // par Android, et l'image doit encore couvrir les 72 dp visibles.
        let retrait: f64 = ADAPTIVE_INSET.trim_end_matches('%').parse::<f64>().unwrap() / 100.0;
        let image_dp = 108.0 * (1.0 - 2.0 * retrait);
        assert!((image_dp * 0.8 - 66.0).abs() < 0.2, "{image_dp}");
        assert!(image_dp > 72.0, "{image_dp}");
    }
}
