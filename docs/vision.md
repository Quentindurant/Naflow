# Vision de Naflow

> **Faire une vraie app mobile doit être aussi simple que mettre un site en ligne,
> sans rien sacrifier à la performance native.**

## Le constat

Aujourd'hui, pour sortir une application mobile, on a trois options.

| Option | Ce qui coince |
|---|---|
| **React Native / Expo** | Runtime JavaScript, empilement d'outils (Node, Metro, Gradle, CocoaPods, Xcode), montées de version douloureuses. Expo simplifie beaucoup, mais au prix d'une forte dépendance à son cloud de build. |
| **Flutter** | Nouveau langage (Dart), ramasse-miettes, et il faut quand même maintenir un projet Android Studio et un projet Xcode pour publier. |
| **PWA** | Le plus simple : c'est pour ça que la majorité des « apps » commencent ainsi. Mais l'app n'est pas dans l'App Store, les API sont limitées sur iOS et l'expérience reste celle d'un site. |

Le vrai point de douleur n'est pas seulement la performance, c'est **le déploiement** :
certificats, profils de provisioning, keystores, Gradle, Xcode, fiches des stores. C'est
là que les développeurs abandonnent et se rabattent sur une PWA.

## La promesse : trois piliers

### 1. Performance native sans compromis
- **Rust** compilé en natif : pas de VM, pas de ramasse-miettes, pas de pont JavaScript.
- **Réactivité à grain fin** : un changement d'état met à jour une seule propriété, pas un
  arbre de composants.
- **Rendu GPU maison** : une image identique sur toutes les plateformes, en un seul appel
  au GPU par frame.
- **Sobriété** : 0 frame dessinée quand rien ne bouge, donc une batterie préservée.

### 2. Déploiement en une commande → [RFC 0001](rfc/0001-cli-naflow.md)
```bash
naflow new mon-app
naflow dev android          # compile, installe, lance, affiche les logs
naflow publish android      # AAB signé → Google Play (piste interne)
naflow publish ios          # IPA signée → TestFlight
```
Aucun projet Gradle ou Xcode à maintenir, et un seul fichier de configuration (`naflow.toml`).

### 3. Du web à l'app → [RFC 0002](rfc/0002-site-web-vers-app.md), [RFC 0003](rfc/0003-depot-github-vers-app.md)
```bash
naflow web https://monsite.fr           # un site en ligne → app
npx naflow init && git push             # un dépôt Next.js / NestJS → app, recompilée à chaque push
```
Ou en un clic : on donne le lien GitHub du projet, puis on clique sur « Créer mon app
mobile ». Le code TypeScript est réutilisé tel quel, et le même front continue de tourner
dans le navigateur.
Le site devient une vraie app Android et iOS, fluide, hors-ligne, avec notifications, et
publiable sur les stores. On peut ensuite **migrer écran par écran** vers du natif Naflow,
sans tout réécrire d'un coup.

## Principes

1. **Mesurer avant d'affirmer.** Chaque promesse de performance s'appuie sur un benchmark
   reproductible ([performance.md](performance.md)) et chaque fonctionnalité sur un test.
2. **Traçabilité totale.** Chaque changement est décrit (commit conventionnel + CHANGELOG),
   chaque décision technique est expliquée (ADR), chaque grosse fonctionnalité est conçue
   avant d'être codée (RFC). Voir [CONTRIBUTING.md](../CONTRIBUTING.md).
3. **Honnêteté sur l'état réel.** Ce qui est vérifié, seulement compilé ou pas encore testé
   est écrit noir sur blanc ([verification.md](verification.md)).
4. **Simplicité de l'API.** Une app tient dans une fonction, et toute propriété peut être
   réactive.
5. **Pas d'enfermement.** Pas de cloud obligatoire : tout se construit sur ta machine ou ta CI.
6. **Accessibilité de première classe.** C'est un prérequis pour la version 1.0, pas une option.

## Objectifs mesurables

| Indicateur | Objectif v1.0 | État v0.1.0 |
|---|---|---|
| Taille de l'APK (app de démo, ARM64) | < 5 Mo | ✅ 4,2 Mo |
| Temps CPU d'une frame après changement d'état | < 2 ms | ✅ 0,7 ms (CPU serveur) |
| Frames dessinées au repos | 0 | ✅ 0 |
| Liste de 100 000 éléments, frame de défilement | < 1 ms | ✅ 0,035 ms |
| Démarrage à froid sur un téléphone milieu de gamme | < 300 ms | ⏳ non mesuré (pas d'appareil) |
| Commandes pour publier sur un store | 1 | ⏳ RFC 0001 |
| Du site web à l'APK | < 5 min, 1 commande | ⏳ RFC 0002 |
| Dépôt GitHub Next.js + NestJS → APK | 1 clic, < 10 min, 0 ligne de code web modifiée | ⏳ RFC 0003 |
| Lecteurs d'écran (TalkBack / VoiceOver) | complets | ❌ à faire |

## Ce qu'il reste pour dépasser Flutter et React Native

Soyons lucides : ces deux projets ont des années d'avance sur certains points. Voici
l'écart à combler, dans l'ordre de priorité ([roadmap.md](roadmap.md)).

1. **Tester sur de vrais appareils**, Android et iOS, avec un tableau de compatibilité.
2. **Web/TypeScript → app en un clic** (Next.js, NestJS, depuis GitHub) : notre
   différenciation numéro 1, car c'est là que les équipes perdent le plus de temps.
3. **Outillage de déploiement** (CLI, publication sur les stores) : notre différenciation numéro 2.
4. **Accessibilité**, **saisie de texte complète** (sélection, IME), **multi-touch**.
5. **Navigation** (pile, onglets, transitions, bouton retour), **safe area**.
6. **Modules natifs** (caméra, notifications, stockage, réseau) et pont vers Kotlin et Swift.
7. **Expérience de développement** : hot reload, inspecteur, messages d'erreur clairs.
8. **Communauté** : documentation, exemples, modèles d'apps.
