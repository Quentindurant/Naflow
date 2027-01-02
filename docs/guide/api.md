# Guide de l'API

Tout s'importe avec `use naflow::prelude::*;`.

## 1. Réactivité

```rust
let compteur = signal(0);                    // Signal<i32>, Copy
compteur.get();                              // lit et s'abonne (dans un effet ou une vue)
compteur.set(5);
compteur.update(|c| *c += 1);
compteur.with(|c| c.to_string());           // emprunt sans clone (utile pour String/Vec)
compteur.get_untracked();                    // lit sans s'abonner

let double = memo(move || compteur.get() * 2);   // recalculé seulement si compteur change,
                                                 // ne notifie que si la valeur change
effect(move || println!("compteur = {}", compteur.get()));

batch(|| { a.set(1); b.set(2); });          // un seul passage des effets
untrack(|| compteur.get());                  // lecture sans dépendance
on_cleanup(|| println!("vue détruite"));    // appelé quand le scope est détruit
```

| Fonction | Rôle |
|---|---|
| `signal(v)` | État réactif |
| `memo(f)` | Valeur dérivée mise en cache |
| `effect(f)` | Effet de bord ré-exécuté quand ses dépendances changent |
| `batch(f)` | Regroupe plusieurs écritures |
| `untrack(f)` | Lit sans s'abonner |
| `on_cleanup(f)` | Nettoyage à la destruction du scope courant |

## 2. Propriétés réactives

Chaque modificateur accepte au choix **une valeur**, **un signal**, **un memo** ou **une
closure** :

```rust
text("fixe")
text(move || format!("{} articles", panier.with(|p| p.len())))
el().bg(Color::WHITE)
el().bg(move || if actif.get() { theme::PRIMARY } else { theme::OUTLINE })
el().opacity(opacite_signal)
```

Seule la propriété concernée est mise à jour quand ses dépendances changent.

## 3. Conteneurs

| Widget | Description |
|---|---|
| `col(enfants)` | Colonne (flexbox vertical) |
| `row(enfants)` | Ligne, éléments centrés verticalement |
| `stack(enfants)` | Superposition (les enfants occupent la même cellule) |
| `el()` | Boîte vide stylable |
| `card(enfants)` | Carte (fond blanc, coins arrondis, ombre) |
| `scroll(vue)` / `hscroll(vue)` | Zone défilante verticale / horizontale (inertie, rebond) |
| `spacer()` | Prend l'espace restant |
| `divider()` | Séparateur fin |
| `empty()` | Rien (n'occupe pas de place) |

Les enfants sont un tuple (jusqu'à 16 éléments), un `Vec<V>`, une vue seule ou `()`.

## 4. Contenu

| Widget | Description |
|---|---|
| `text(contenu)` | Texte (mise en forme complète, emoji, retour à la ligne) |
| `button(libellé)` | Bouton principal |
| `button_tonal(libellé)` | Bouton secondaire |
| `text_input(signal_string)` | Champ de saisie lié à un `Signal<String>`, avec `.placeholder()` et `.on_submit()` |
| `toggle(signal_bool)` | Interrupteur animé |
| `image(id)` | Image chargée avec `naflow::load_image(octets)` |

```rust
let logo = naflow::load_image(include_bytes!("../assets/logo.png")).unwrap();
image(logo).size(64.0, 64.0).radius(16.0)
```

## 5. Vues dynamiques

```rust
// Change de vue selon l'état (l'ancienne est entièrement libérée)
dynamic(move || match onglet.get() {
    Onglet::Accueil => accueil().any(),
    Onglet::Profil => profil().any(),
})

// Affiche une vue si la condition est vraie
show(move || connecte.get(), || text("Bienvenue"))

// Liste à clés : seuls les éléments ajoutés ou retirés sont construits ou détruits
for_each(move || taches.get(), |t| t.id, |t| ligne_tache(t))

// Liste virtualisée : seules les lignes visibles existent (100 000+ éléments)
virtual_list(move || 100_000, 72.0, |i| text(format!("Ligne {i}")))
```

`.any()` convertit des vues de types différents en un même type (`AnyView`).

## 6. Mise en page (flexbox)

| Catégorie | Modificateurs |
|---|---|
| Taille | `width`, `height`, `size(w, h)`, `width_pct`, `height_pct`, `fill_width`, `fill`, `min_width`, `min_height`, `max_width`, `max_height`, `aspect_ratio` |
| Espacement | `padding`, `padding_xy`, `padding_x`, `padding_y`, `padding_top/bottom/left/right`, `margin`, `margin_x`, `margin_y`, `margin_top/bottom`, `gap` |
| Flex | `grow(v)` (= `flex: v` de React Native), `flex_grow`, `shrink`, `basis`, `wrap` |
| Alignement | `align_start/center/end/stretch`, `justify_start/center/end/between/around/evenly`, `center`, `self_start/center/end/stretch` |
| Position | `absolute`, `top`, `bottom`, `left`, `right`, `inset`, `hidden` |

Les valeurs sont en **points logiques** (dp sur Android, pt sur iOS).

## 7. Apparence

| Modificateur | Effet |
|---|---|
| `bg(couleur)` | Fond |
| `hover_bg`, `pressed_bg` | Fond au survol ou à l'appui |
| `radius(r)` / `radii(Radii)` | Coins arrondis (tous, ou un par coin) |
| `border(épaisseur, couleur)` | Bordure |
| `shadow(Shadow)` / `elevation(niveau)` | Ombre |
| `opacity(o)` | Opacité (s'applique à tout le sous-arbre) |
| `clip()` | Coupe les enfants qui débordent (avec coins arrondis) |
| `translate`, `translate_x`, `translate_y`, `scale` | Transformations |
| `pressed_scale(s)`, `pressed_opacity(o)` | Retour visuel à l'appui |
| `disabled(v)` | Désactivé (valeur ou signal) : les appuis sur l'élément et ses descendants sont ignorés, il est peint à 40 % d'opacité |

Couleurs : `Color::hex(0x6750A4)`, `Color::rgb(103, 80, 164)`, `Color::rgba(…)`,
`.with_alpha(0.5)`, `.lerp(autre, t)`, `.darken(t)`. Thème : `theme::PRIMARY`,
`PRIMARY_CONTAINER`, `ON_PRIMARY_CONTAINER`, `SURFACE`, `SURFACE_CARD`, `ON_SURFACE`,
`ON_SURFACE_MUTED`, `OUTLINE`, `SUCCESS`, `DANGER`.

## 8. Texte

`font_size`, `color`, `weight(FontWeight::…)`, `bold`, `semibold`, `medium`,
`text_align(TextAlign::…)`, `text_center`, `line_height`.

Ces propriétés **s'héritent** : `.color()` sur une colonne colore tous les textes qu'elle
contient.

## 9. Événements

| Modificateur | Déclenché quand |
|---|---|
| `on_click(f)` | Appui puis relâchement sur l'élément (annulé si le doigt glisse) |
| `on_press(f(bool))` | Début et fin d'appui |
| `on_hover(f(bool))` | Survol (souris) |
| `on_submit(f)` | Touche Entrée dans un `text_input` |
| `on_mount(f(NodeId))` | Création du nœud |
| `label("id")` | Identifiant pour les tests (et bientôt l'accessibilité) |

### Zone sûre (encoche, barres système)

`safe_area(vue)` décale son contenu des bords que le téléphone cache : encoche, barre
d'état, barre de navigation. Il occupe la place disponible et y étire le contenu. Un
`.bg(...)` posé dessus va jusqu'aux bords de l'écran.

```rust
safe_area(col((entete(), contenu(), barre_d_onglets()))).bg(theme::SURFACE)
```

`insets()` donne les marges (`top`, `right`, `bottom`, `left`, en pixels logiques). Le
signal est suivi : `.padding_top(move || insets().top)` se met à jour à chaque rotation.
Android (rectangle de contenu de la fenêtre) et iOS (`safeAreaInsets`, lu par winit) fournissent les marges ; sur ordinateur elles valent zéro. iOS : compilé, jamais lancé sur un iPhone (pas de Mac).
Dans les tests : `Headless::set_safe_area(Insets { top: 47.0, bottom: 34.0, ..Default::default() })`.

### Lecteurs d'écran (TalkBack, VoiceOver)

Chaque écran est décrit pour les lecteurs d'écran, sans rien écrire : un `text` se lit,
un `button` se lit « Valider, bouton », un `toggle` se lit « interrupteur, activé », un
`text_input` se lit avec sa valeur. Un conteneur sans rôle ne se voit pas, et une `image`
sans libellé est décorative. Pour préciser :

```rust
button("+").accessibility_label("Augmenter le compteur")   // bouton à symbole ou à icône
image(logo).accessibility_label("Naflow")                   // image porteuse de sens
text("⚡").accessibility_hidden()                            // décoration : jamais lue
row(carte).on_click(ouvrir).accessibility_hint("Ouvre le profil")
text("Réglages").role(Role::Heading)                         // navigation par titres
```

`label("id")` reste un identifiant de test, jamais lu à voix haute. Dans les tests :
`h.accessibility_tree().speech()` donne ce qu'un lecteur d'écran lirait, et
`h.accessibility_click(Role::Button, "Augmenter le compteur")` agit comme un double appui.
L'arbre est transmis au système sur Android (vérifié sur l'émulateur) et sur iOS (posé
sur le simulateur, VoiceOver pas encore essayé) ; voir l'[ADR 0020](../adr/0020-accessibilite-accesskit.md)
et la [RFC 0008](../rfc/0008-accessibilite-lecteurs-d-ecran.md).

### Taille du texte choisie par l'utilisateur (accessibilité)

Tous les textes et champs de saisie suivent la taille de police choisie dans les réglages
du téléphone : échelle de police d'Android, Dynamic Type d'iOS. Une taille explicite
(`.font_size(24.0)`) est multipliée elle aussi, et la mise en page suit. Rien à faire dans
l'app : le facteur est lu au démarrage et à chaque retour au premier plan. Il est borné
entre 0,5 et 3,5 ; il vaut 1 sur ordinateur. Prévoyez des écrans qui défilent et des
textes qui passent à la ligne : à 200 %, un titre prend deux fois plus de place.

Dans les tests : `Headless::set_text_scale(1.3)`.

### Bouton retour (Android)

`on_back(f)` enregistre un gestionnaire du bouton (ou geste) retour. `f` renvoie `true`
s'il l'a traité (l'app reste ouverte), `false` pour laisser la main au précédent.

```rust
let detail = signal(false);
show(move || detail.get(), move || {
    on_back(move || { detail.set(false); true }); // le retour ferme le détail
    text("Détail")
})
```

Ordre : le champ de saisie actif perd d'abord le focus, puis les gestionnaires sont
essayés du plus récent au plus ancien (l'écran ouvert par-dessus passe en premier). Un
gestionnaire disparaît avec la portée qui l'a créé (écran démonté). Si personne ne traite
le retour, l'app se ferme, comme une app Android native. Sur ordinateur, la touche
« précédent » d'un clavier ne ferme pas la fenêtre.

### Plusieurs écrans (routeur)

`naflow::router` ([RFC 0006](../rfc/0006-routeur-ecrans-navigation.md)) gère une pile
d'écrans avec les routes de Next.js :

```rust
use naflow::router::{navigate, router, Routes};

router(
    Routes::new()
        .page("/", |_| button("Produit 42").on_click(|| navigate("/produits/42")))
        .page("/produits/[id]", |p| text(format!("Produit {}", p.get("id").unwrap_or("?"))))
        .page("/docs/[...slug]", |p| text(p.all("slug").join(" › "))),
)
```

| Fonction | Effet |
|---|---|
| `navigate("/produits/42")` | Ouvre l'écran par-dessus le courant |
| `back()` | Ferme l'écran du dessus (comme le bouton retour) ; `false` s'il n'y en a qu'un |
| `replace("/x")` | Remplace l'écran du dessus |
| `reset("/")` | Ferme tout et ouvre cet écran |
| `pathname()`, `depth()` | Adresse affichée et nombre d'écrans ouverts (réactifs) |

- **Motifs** : segment fixe, `[id]`, `[...slug]` (un segment ou plus), `[[...slug]]`
  (zéro ou plus), groupes `(nom)` ignorés. Priorités de Next.js : à chaque niveau, fixe,
  puis `[id]`, puis les attrape-tout. Requête (`?…`), ancre et `/` final sont ignorés ;
  les paramètres sont décodés (`%20`). Deux motifs équivalents (`/a/[x]` et `/a/[y]`)
  ou un motif mal formé arrêtent l'app au démarrage, avec un message clair.
- **L'écran du dessous reste construit**, masqué : au retour, son état est intact. Un écran
  fermé est détruit avec sa portée (effets, `on_cleanup`, `on_back`).
- **Retour** : il ferme l'écran du dessus, puis l'app. Un écran peut l'intercepter avec
  `on_back` (son gestionnaire passe avant celui du routeur) ; ceux d'un écran masqué ne
  sont jamais appelés.
- **Adresse inconnue** : « Page introuvable », ou `Routes::not_found(|path| …)`. Premier
  écran : `/`, ou `Routes::initial("/accueil")`.
- Les paramètres viendront aussi des liens profonds : ce sont des chaînes **non fiables**,
  à valider dans l'écran.

**Layouts** : `layout(motif, |params, children| …)` enveloppe tous les écrans sous ce
chemin (`/` : toute l'app ; `/produits` : `/produits` et `/produits/42`). Il place
`children`, l'écran courant, où il veut. Les layouts s'imbriquent du plus court au plus long.
Un layout reste construit tant qu'on navigue sous lui (l'en-tête, sa saisie, ne bougent pas),
et il est détruit quand plus aucun écran ouvert n'est sous lui. Un layout à paramètres
(`/produits/[id]`) est propre à ses valeurs : `/produits/1` et `/produits/2` ont chacun le
leur.

```rust
Routes::new()
    .layout("/", |_, children| col((barre(), children)).grow(1.0))
    .layout("/produits/[id]", |p, children| col((onglets_produit(p), children)))
```

Un layout qui n'affiche pas `children` est signalé au démarrage.

**Place** : le routeur prend la place restante de son parent (sans déborder sur un en-tête
ou une barre d'onglets voisins). Un layout et un écran remplissent celle du routeur, et
`children` celle qui reste dans le layout, comme la racine d'une app : pas besoin de
`.grow(1.0)`. La démo
(`examples/demo`, onglet « Liste ») ouvre le détail d'un élément avec le routeur.

À venir (RFC 0006) : routes par fichiers en TypeScript (`Link`, `useRouter`), transitions
animées, onglets, modales, liens profonds.

## 10. Animations

```rust
let ouvert = signal(false);
let largeur = animated(move || if ouvert.get() { 280.0 } else { 80.0 }, Transition::spring());
let teinte = animated(move || if ouvert.get() { theme::PRIMARY } else { theme::OUTLINE }, Transition::ease(0.25));

el().width(largeur).height(48.0).bg(teinte).radius(24.0)
```

| Transition | Comportement |
|---|---|
| `Transition::spring()` | Ressort amorti, interruptible (raideur 500, amortissement 38) |
| `Transition::bouncy()` | Ressort rebondissant (300 / 14) |
| `Transition::ease(durée)` | Courbe d'accélération sur une durée fixe |
| `Transition::Instant` | Sans animation |

Types animables : `f32`, `Color`, `Point`.

## 11. Point d'entrée

```rust
naflow::main!(app);                 // titre par défaut
naflow::main!(app, "Mon App");      // génère start() (desktop/iOS) et android_main (Android)
naflow::VERSION                     // version de Naflow, ex. "0.1.0"
```
