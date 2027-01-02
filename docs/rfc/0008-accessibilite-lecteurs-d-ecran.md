# RFC 0008 — Accessibilité : lecteurs d'écran (TalkBack, VoiceOver) avec AccessKit

- **Statut** : Proposée ; A1 faite (B-030a, #110 : modèle du noyau ; A2 faite : B-030b, #111, Android vérifié par `uiautomator` sur l'émulateur ; A3 faite : B-030c, #112, adaptateur iOS posé sur le simulateur, [ADR 0020](../adr/0020-accessibilite-accesskit.md))
- **Date** : 2027-01-01
- **Version cible** : 0.5 → 0.7 (obligatoire pour la 1.0, voir la [feuille de route](../roadmap.md))
- **Backlog** : B-030 (découpé en B-030a à B-030e, section 4), priorité n° 10 de
  [PRIORITES.md](../agent/PRIORITES.md)
- **Liée à** : [ADR 0001](../adr/0001-rust-et-rendu-propre.md) (rendu propre : l'accessibilité
  n'est pas gratuite), [ADR 0006](../adr/0006-winit-nativeactivity.md) (NativeActivity),
  [ADR 0010](../adr/0010-noyau-rust-langages-en-couches.md) (noyau Rust),
  [ADR 0014](../adr/0014-file-du-thread-de-l-interface.md) (retour sur le thread de l'interface),
  B-031 (taille du texte du système, faite : #108)

## 1. Le problème

Naflow dessine lui-même son interface avec le GPU ([ADR 0001](../adr/0001-rust-et-rendu-propre.md)).
Pour Android et iOS, l'écran n'est donc qu'**une seule surface** sans contenu lisible. Avec
TalkBack ou VoiceOver, un utilisateur aveugle n'entend rien : ni les textes, ni les
boutons, ni les champs. Il ne peut rien activer.

Aujourd'hui :
- `Element::label("id")` existe, mais c'est un identifiant de test (« `compteur-plus` »),
  pas un texte à lire ;
- l'arbre (`naflow_core::tree::Tree`) ne connaît pas le **rôle** d'un nœud : un bouton est
  un conteneur avec un texte et un `on_click` ;
- rien n'est transmis au système.

Une app qu'un lecteur d'écran ne peut pas utiliser est refusée par beaucoup de clients,
publics notamment. Elle est aussi exclue de certains marchés (directive européenne sur
l'accessibilité, en vigueur depuis juin 2025). Flutter et React Native le font ; Naflow
doit le faire aussi bien.

## 2. Objectifs

1. **Par défaut, sans rien écrire** : avec les widgets de base (`text`, `button`,
   `text_input`, `toggle`, `image`, `scroll`), TalkBack et VoiceOver lisent l'écran dans
   l'ordre, annoncent le rôle (« bouton », « interrupteur, activé ») et activent ce qu'on
   touche deux fois.
2. **Pour préciser, une API courte**, la même en Rust et en TypeScript : un libellé, une
   indication et un rôle, ou masquer un élément décoratif. En TypeScript, on reprend les
   noms de React Native (`accessibilityLabel`, `accessibilityRole`…) ; la conversion Next.js
   reprend `aria-label`, `alt` et `role`.
3. **Testable sans téléphone** : l'arbre d'accessibilité se lit et se vérifie en headless
   (`Headless`), comme le reste de l'interface.
4. **Vérifié sur l'émulateur en CI** : les nœuds sont visibles par `uiautomator`, qui passe
   par les services d'accessibilité d'Android.
5. **Rien à payer quand aucun lecteur d'écran n'est actif** : l'arbre d'accessibilité n'est
   construit que si le système le demande. Le coût sera mesuré avec `bench` avant d'être
   affirmé.

Hors objectifs, pour cette RFC : contrôle de contraste (outil de `naflow check`, plus tard),
navigation au clavier physique (AccessKit la permettra, mais elle n'est pas prioritaire
sur mobile), régions « live » et annonces (question ouverte 6.3).

## 3. Conception

### 3.1 AccessKit

[AccessKit](https://accesskit.dev/) est la bibliothèque Rust d'accessibilité utilisée par
egui, Bevy et Slint. L'app décrit un arbre de nœuds (rôle, libellé, valeur, rectangle,
actions). Pour chaque plateforme, un **adaptateur** le traduit vers l'API du système :
`AccessibilityNodeProvider` sur Android, `UIAccessibility` sur iOS, AT-SPI sur Linux, UIA
sur Windows.

Versions relevées le 2027-01-01, dans les sources des crates :

| Crate | Version | Dépend de | Licence |
|---|---|---|---|
| `accesskit` (le modèle) | 0.25.2 | — | MIT OR Apache-2.0 |
| `accesskit_android` | 0.10.0 | `jni` 0.22 (la nôtre) | MIT OR Apache-2.0 |
| `accesskit_ios` | 0.3.0 | `objc2` 0.5 (celle de winit 0.30) | MIT OR Apache-2.0 |
| `accesskit_winit` | 0.34.3 | `winit` 0.30 (la nôtre) | Apache-2.0 |

Toutes ces licences sont déjà acceptées par `deny.toml`. `cargo deny check` sera lancé à
l'ajout.

**Limite trouvée** : l'adaptateur Android d'`accesskit_winit` cherche la vue de rendu dans
le champ `mSurfaceView` d'une **GameActivity**. Naflow utilise **NativeActivity**
([ADR 0006](../adr/0006-winit-nativeactivity.md)), qui n'a pas ce champ. Sur Android, Naflow
appellera donc directement `accesskit_android::InjectingAdapter` (section 3.4). Sur iOS et
sur le bureau, `accesskit_winit` convient tel quel.

### 3.2 Le noyau : rôle et description de chaque nœud

Chaque nœud de l'arbre reçoit une description d'accessibilité :

```rust
pub struct A11y {
    pub role: Option<Role>,      // déduit du widget si absent
    pub label: Option<Prop<String>>, // texte lu ; déduit des textes enfants si absent
    pub hint: Option<Prop<String>>,  // « Touchez deux fois pour… » (indication)
    pub hidden: bool,            // décoratif : ni lu ni atteignable
}
```

**Rôles déduits** : `text` → texte statique ; `button`, `button_tonal` et tout élément
avec `on_click` → bouton ; `text_input` → champ (avec sa valeur et son indication de
saisie) ; `toggle` → interrupteur (avec son état) ; `image` → image (masquée sans
libellé) ; `scroll` → zone qui défile. Un conteneur sans rôle ni libellé n'apparaît pas :
ses enfants remontent d'un niveau, comme le fait React Native.

**Libellé déduit** : pour un bouton ou un élément cliquable, c'est la concaténation de ses
textes descendants (`button("Valider")` se lit « Valider, bouton »). Les textes ainsi
fusionnés ne sont pas relus une deuxième fois.

**Actions** : `Click` appelle le même gestionnaire que l'appui (`on_click`, bascule du
`toggle`) ; `Focus` sur un champ ouvre le clavier ; `ScrollIntoView`, `ScrollUp` et
`ScrollDown` (noms des actions d'AccessKit 0.25) font défiler les `scroll` ; `SetValue` remplit un champ. Une action arrive sur
le thread de l'interface par la file de l'[ADR 0014](../adr/0014-file-du-thread-de-l-interface.md)
(les rappels d'Android arrivent sur le thread Java) ; elle est traitée comme un évènement.

**Géométrie** : le rectangle de chaque nœud est `painted`, déjà calculé en pixels physiques.
L'ordre de lecture est l'ordre de l'arbre. Un nœud transformé (animation `scale`,
`translate`) garde son rectangle peint.

**Construction** : un module `naflow_core::a11y` produit un `accesskit::TreeUpdate`
depuis l'arbre. La première fois, l'arbre est complet. Ensuite, la mise à jour ne contient
que les nœuds modifiés depuis la dernière frame (les identifiants `NodeId` du slotmap
deviennent des `accesskit::NodeId` stables). Le noyau reste sans `unsafe` : `accesskit`
n'est qu'un modèle de données.

### 3.3 API

Rust :

```rust
button("+").accessibility_label("Augmenter le compteur")
image(logo).accessibility_label("Naflow")
icone_decorative().accessibility_hidden()
row((avatar, nom)).on_click(ouvrir).accessibility_hint("Ouvre le profil")
element.role(Role::Heading)     // titres : navigation par titres de TalkBack/VoiceOver
```

`label("id")` reste un identifiant de test : les deux ne sont pas mélangés, car un
identifiant de test n'est pas fait pour être lu à voix haute.

TypeScript (`@naflow/ui`, noms de React Native) :

```tsx
<Button accessibilityLabel="Augmenter le compteur">+</Button>
<Image src={logo} accessibilityLabel="Naflow" />
<View accessibilityElementsHidden />
<Text accessibilityRole="header">Réglages</Text>
```

La conversion Next.js (`naflow init --natif`) traduit `aria-label` → `accessibilityLabel`,
`alt` → `accessibilityLabel`, `aria-hidden` → `accessibilityElementsHidden`, et
`role="heading"` ou les balises `<h1>`…`<h6>` → `accessibilityRole="header"`. Un site déjà
accessible reste donc accessible une fois converti.

Tests (`Headless`) :

```rust
let arbre = h.accessibility_tree();            // nœuds : rôle, libellé, valeur, actions
assert!(arbre.contains(Role::Button, "Augmenter le compteur"));
h.accessibility_action("Augmenter le compteur", Action::Click); // comme TalkBack
```

### 3.4 Android

- Dépendance : `accesskit_android` avec la fonctionnalité `embedded-dex`. La classe Java
  `dev.accesskit.android.Delegate` est alors chargée depuis un `.dex` embarqué, par
  `InMemoryDexClassLoader` (API 26 ; la démo vise déjà `min_sdk_version = 26`). Aucun
  Gradle, aucun fichier Java dans le projet de l'app.
- Vue hôte : la vue de NativeActivity, trouvée par l'API **publique**
  `getWindow().getDecorView().findViewById(android.R.id.content).getChildAt(0)`. On ne lit
  pas le champ privé `mNativeContentView`, qui pourrait tomber sous les restrictions des API
  cachées d'Android 9+.
- `InjectingAdapter::new` pose un `AccessibilityDelegate` et un écouteur de survol
  (exploration tactile) sur cette vue.
- Après chaque frame, `naflow-shell` appelle `update_if_active` : la mise à jour n'est
  construite que si un service d'accessibilité est actif.
- Vérification en CI : sur l'émulateur, `adb shell uiautomator dump` doit lister les textes
  et les boutons de la démo, avec leur rôle (`class="android.widget.Button"`). Aujourd'hui
  ce dump ne montre que la vue vide (voir B-005 dans `verification.md`).

### 3.5 iOS

- `accesskit_winit` (ou directement `accesskit_ios::SubclassingAdapter`) sur la `UIView`
  de winit.
- Vérification en CI : au lancement sur le simulateur, l'app ne doit pas planter, et une
  ligne de journal doit indiquer que l'adaptateur est actif. Pour l'essai réel, il faut
  VoiceOver, et le simulateur ne le fournit pas ; on peut en revanche interroger l'arbre avec
  l'**Accessibility Inspector** de Xcode (question ouverte 6.2). VoiceOver sur un vrai
  iPhone restera une vérification manuelle, notée comme telle dans `verification.md`.

### 3.6 Bureau

`accesskit_winit` (AT-SPI sous Linux, UIA sous Windows, NSAccessibility sous macOS). Cela
ne coûte presque rien de plus, et Orca permet un essai sous Linux, mais ce n'est pas
prioritaire.

## 4. Phases

| Phase | Backlog | Contenu | Preuve |
|---|---|---|---|
| A1 | B-030a | Modèle dans le noyau : rôles déduits, libellés fusionnés, masquage, `accessibility_label`/`hint`/`hidden`/`role`, `TreeUpdate` complet puis incrémental | Tests headless (`accessibility_tree`, action `Click` qui passe par `on_click`) ; mesure `bench` avant/après |
| A2 | B-030b | Android : `InjectingAdapter` sur la vue de NativeActivity, actions par la file de l'ADR 0014 | CI : `uiautomator dump` sur l'émulateur liste les textes et boutons de la démo |
| A3 | B-030c | iOS : adaptateur sur la `UIView` de winit | CI : lancement sur le simulateur sans plantage, ligne de journal ; VoiceOver sur iPhone : manuel |
| A4 | B-030d | TypeScript : props de React Native dans `@naflow/ui`, conversion `aria-*`/`alt`/`h1`… par `naflow init --natif` | Tests de la conversion, tsc, exemple TypeScript lu par `uiautomator` |
| A5 | B-030e | Finitions : annonces (`announce("…")`), ordre de lecture forcé, regroupements | Tests headless |

Chaque phase a sa PR. Si cette RFC est acceptée, A1 s'accompagne d'un ADR qui acte le choix
d'AccessKit et de l'intégration Android sans `accesskit_winit`.

## 5. Alternatives écartées

- **Écrire nous-mêmes un `AccessibilityNodeProvider` (Java/JNI) et l'équivalent iOS** : c'est
  ce que fait `accesskit_android`, mais il faudrait le maintenir pour chaque version
  d'Android et d'iOS. AccessKit est maintenu, utilisé par egui, Bevy et Slint, et sous
  licence compatible.
- **Vues natives invisibles superposées** (un `View` Android par bouton) : le coût est
  énorme, il faut les synchroniser à chaque défilement, et c'est fragile avec les
  animations.
- **Passer par `accesskit_winit` sur Android** : il ne marche qu'avec GameActivity. Changer
  d'activité reviendrait sur l'[ADR 0006](../adr/0006-winit-nativeactivity.md) et ajouterait
  Gradle à la construction, ce qui va contre la priorité n° 3 (« déploiement simple »).
- **Réutiliser `label("id")` comme libellé lu** : un identifiant de test (« `compteur-plus` »)
  n'est pas une phrase pour un humain, et les deux besoins évoluent séparément.

## 6. Questions ouvertes

1. **Vue hôte sur Android** : le premier enfant de `android.R.id.content` est-il bien la
   `NativeContentView` qui reçoit les évènements de survol sur toutes les versions
   d'Android visées (8 à 15) ? À vérifier dès A2 sur l'émulateur (API 26 et 34).
2. **iOS en CI** : l'Accessibility Inspector ou `XCUITest` (qui lit l'arbre
   d'accessibilité) peuvent-ils s'exécuter sur le runner macOS sans écran ? Sinon, A3 se
   limite au lancement et au journal.
3. **Annonces et régions live** : le compteur de la démo change ; faut-il annoncer la
   nouvelle valeur ? React Native propose `accessibilityLiveRegion` : on suivra ce modèle
   en A5.
4. **Taille de la mise à jour** : sur une liste de 10 000 éléments virtualisée, seuls les
   éléments rendus existent dans l'arbre. Comment TalkBack fait-il défiler plus loin ?
   Probablement par l'action `ScrollDown` d'AccessKit ; à vérifier en A2.
5. **Langue du contenu** : faut-il transmettre la langue des textes (`lang`) pour que la
   synthèse vocale prononce bien ? AccessKit le permet, mais la langue n'est pas encore
   connue du noyau.
