# ADR 0020 — Accessibilité : un arbre déduit dans le noyau, au format d'AccessKit

| Statut | Date |
|---|---|
| Acceptée | 2027-01-02 |

## Contexte
Naflow dessine son interface lui-même ([ADR 0001](0001-rust-et-rendu-propre.md)) : pour
TalkBack et VoiceOver, l'écran n'est qu'une surface. La
[RFC 0008](../rfc/0008-accessibilite-lecteurs-d-ecran.md) propose de décrire l'interface
sous forme d'un arbre d'accessibilité transmis au système par
[AccessKit](https://accesskit.dev/) (`accesskit` 0.25, MIT ou Apache-2.0). C'est la
bibliothèque d'egui, de Bevy et de Slint. Pour chaque plateforme, un adaptateur traduit cet
arbre vers l'API du système. Il faut décider où vit ce modèle, quelle API l'app voit, et
comment un rôle est attribué quand l'app n'en dit rien.

## Décision
- **Le modèle vit dans le noyau** (`naflow_core::a11y`). `Tree::accessibility_tree()` en
  produit une vue simple, testable en headless (`A11yTree`, `speech()`).
  `Tree::accesskit_update()` le convertit en `accesskit::TreeUpdate`. Le noyau reste sans
  `unsafe` : `accesskit` n'est qu'un modèle de données, sans dépendance.
- **Nos propres types dans l'API** : `Role` (9 rôles : texte, titre, bouton, lien,
  interrupteur, champ, image, zone de défilement, groupe) et `Semantics`. Les types
  d'AccessKit restent dans la conversion, pour qu'une nouvelle version d'AccessKit ne casse
  pas les apps.
- **Par défaut, rien à écrire**, selon les règles de React Native :
  - le rôle est déduit du widget. `button`, `button_tonal` et `toggle` portent leur rôle ;
    un élément avec `on_click` est un bouton ;
  - un contrôle (bouton, lien, interrupteur) se lit d'un bloc : ses textes forment son
    libellé ;
  - un conteneur sans rôle ni libellé est transparent ;
  - une image sans libellé est décorative.
- **API explicite** : `accessibility_label`, `accessibility_hint`, `accessibility_hidden`,
  `role` et `accessibility_toggled`. Chacune accepte une valeur fixe ou une closure
  réactive, comme les autres propriétés. `label("id")` reste un identifiant de test, qui
  n'est jamais lu à voix haute.
- **Identifiants stables** : l'identifiant AccessKit d'un nœud est sa clé `SlotMap`
  (`KeyData::as_ffi`), dont la version impaire ne vaut jamais 0. `0` est réservé à la
  racine (la fenêtre). `a11y::node_id` fait le chemin inverse pour les actions.
- **Actions** : `App::accessibility_action(nœud, Action)` traite `Click` (le même
  gestionnaire que le doigt, ignoré si l'élément ou un parent est désactivé) et `Focus`
  (champ de saisie). Les adaptateurs y passeront par la file de
  l'[ADR 0014](0014-file-du-thread-de-l-interface.md).
- **Android (pour B-030b)** : `accesskit_android::InjectingAdapter`, avec le dex embarqué,
  sur la vue de NativeActivity trouvée par l'API publique. On n'utilise pas
  `accesskit_winit`, dont l'adaptateur Android ne gère que GameActivity.

## Conséquences
- ➕ Les lecteurs d'écran auront le même arbre sur Android, iOS et le bureau. Il se teste
  sans téléphone (`Headless::accessibility_tree`, `accessibility_click`).
- ➕ La démo se lit déjà correctement en headless, et les défauts se voient dans un test :
  boutons « − »/« + » lus comme des symboles, interrupteur sans nom, émojis lus.
- ➕ Coût mesuré sur l'accueil de la démo (69 nœuds d'interface, 29 accessibles) :
  5,2 µs par mise à jour complète (moyenne de 1 000, `--release`, conteneur de
  développement). Ce n'est pas encore appelé à chaque frame.
- ➖ Une dépendance de plus dans le noyau (`accesskit`, sans dépendance obligatoire).
- ➖ La mise à jour est complète à chaque fois. L'envoi des seuls nœuds modifiés viendra
  avec l'adaptateur Android, s'il le faut (mesure d'abord).
- ➖ Rien n'atteint encore le système : les adaptateurs sont les phases B-030b (Android) et
  B-030c (iOS).

## Alternatives écartées
- **Exposer directement `accesskit::Role`** : plus de 180 rôles, qui changent avec les
  versions d'AccessKit. 9 rôles couvrent les widgets de Naflow ; on en ajoutera au besoin.
- **Réutiliser `label("id")` comme texte lu** : un identifiant de test (« `plus` ») n'est
  pas une phrase pour un humain, et les tests de la démo en dépendent déjà.
- **Aucun rôle déduit (tout explicite)** : chaque app devrait tout annoter ; l'objectif de
  la RFC est l'accessibilité sans rien écrire.
