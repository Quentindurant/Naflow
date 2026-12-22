#!/usr/bin/env bash
# Performances d'une révision comparées à celles d'une révision de référence (B-003), sur
# la même machine et dans le même job : les machines de la CI varient trop d'un job à
# l'autre pour comparer à des chiffres enregistrés.
#
# 1. compile le bench de la référence (git worktree) puis celui de la copie de travail ;
# 2. les lance en alternance, TOURS fois chacun (9 par défaut : une mesure isolée varie
#    beaucoup d'un lancement à l'autre, la meilleure de 9 est stable) ;
# 3. garde la meilleure médiane de chaque mesure et compare (`bench --comparer`) : échec si
#    une mesure est plus lente de plus de 25 % (et de plus de 0,05 ms).
#
# Usage : scripts/bench-comparer.sh <révision-de-référence|""> <dossier-de-sortie>
# Sans référence (ou si elle ne sait pas encore écrire ses mesures), seules les mesures de
# la copie de travail sont prises. Le tableau est écrit dans <sortie>/resume.md.
set -euo pipefail
REFERENCE="${1-}"
SORTIE="${2:?usage : $0 <révision-de-référence> <dossier-de-sortie>}"
TOURS="${TOURS:-9}"
RACINE="$(git rev-parse --show-toplevel)"
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$RACINE/target}"
mkdir -p "$SORTIE/reference" "$SORTIE/actuel"

comparer=1
if [ -z "$REFERENCE" ]; then
  echo "Pas de révision de référence : mesures seules." | tee "$SORTIE/resume.md"
  comparer=0
else
  rm -rf "$SORTIE/source-reference"
  git -C "$RACINE" worktree add --detach "$SORTIE/source-reference" "$REFERENCE" > /dev/null
  if grep -q -- "--mesures" "$SORTIE/source-reference/examples/demo/src/bin/bench.rs"; then
    (cd "$SORTIE/source-reference" && cargo build --release -p naflow-demo --bin bench)
    cp "$CARGO_TARGET_DIR/release/bench" "$SORTIE/bench-reference"
  else
    echo "La référence ${REFERENCE:0:12} ne sait pas encore écrire ses mesures (avant B-003) : mesures seules." \
      | tee "$SORTIE/resume.md"
    comparer=0
  fi
  git -C "$RACINE" worktree remove --force "$SORTIE/source-reference"
  # Même dossier `target` : les crates du dépôt ont le même nom d'artefact des deux côtés,
  # et cargo ne juge leur fraîcheur qu'à la date des fichiers. Les sources de la référence
  # (copiées après le checkout) sont plus récentes : sans ceci, la copie de travail
  # réutiliserait les crates compilés depuis la référence (PR #59 : le bench « actuel »
  # était en partie celui de la référence).
  git -C "$RACINE" ls-files -z -- crates examples Cargo.toml Cargo.lock | (cd "$RACINE" && xargs -0 touch -c)
fi

(cd "$RACINE" && cargo build --release -p naflow-demo --bin bench)
cp "$CARGO_TARGET_DIR/release/bench" "$SORTIE/bench-actuel"

for tour in $(seq 1 "$TOURS"); do
  if [ "$comparer" = 1 ]; then
    "$SORTIE/bench-reference" --mesures "$SORTIE/reference/$tour.tsv" > /dev/null
  fi
  "$SORTIE/bench-actuel" --mesures "$SORTIE/actuel/$tour.tsv" > /dev/null
done

if [ "$comparer" = 1 ]; then
  echo "Référence : ${REFERENCE:0:12} ; meilleure médiane sur $TOURS tours de chaque côté, en alternance." \
    > "$SORTIE/resume.md"
  echo >> "$SORTIE/resume.md"
  set +e
  "$SORTIE/bench-actuel" --comparer "$SORTIE/reference" "$SORTIE/actuel" >> "$SORTIE/resume.md" 2>&1
  code=$?
  set -e
  cat "$SORTIE/resume.md"
  exit "$code"
fi
cat "$SORTIE/actuel/1.tsv"
