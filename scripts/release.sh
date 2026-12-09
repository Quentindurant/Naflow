#!/usr/bin/env bash
# Prépare une nouvelle version de Naflow (voir VERSIONING.md).
#
#   scripts/release.sh 0.2.0
#
# 1. vérifie : version SemVer valide et supérieure, arbre git propre, CHANGELOG [Unreleased] non vide
# 2. lance les tests (NAFLOW_SKIP_TESTS=1 pour les sauter, déconseillé)
# 3. met à jour la version (Cargo.toml + Cargo.lock) et le CHANGELOG (section datée + liens)
# 4. crée le commit « chore(release): vX.Y.Z » et le tag annoté vX.Y.Z
# Rien n'est poussé : à faire ensuite avec  git push origin main --follow-tags
set -euo pipefail
cd "$(dirname "$0")/.."

NEW="${1:-}"
REPO="https://github.com/Quentindurant/Naflow"
die() { echo "❌ $*" >&2; exit 1; }

[[ "$NEW" =~ ^[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.]+)?$ ]] || die "usage : scripts/release.sh X.Y.Z (SemVer), reçu « $NEW »"
OLD=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
[ -n "$OLD" ] || die "version introuvable dans Cargo.toml"
[ "$NEW" != "$OLD" ] || die "la version est déjà $OLD"
# (cas particulier SemVer : 1.0.0 est supérieure à 1.0.0-rc.1)
if [ "${OLD%%-*}" != "$NEW" ]; then
  [ "$(printf '%s\n%s\n' "$OLD" "$NEW" | sort -V | tail -1)" = "$NEW" ] || die "$NEW n'est pas supérieure à $OLD"
fi
git rev-parse -q --verify "refs/tags/v$NEW" >/dev/null && die "le tag v$NEW existe déjà"
[ -z "$(git status --porcelain)" ] || die "arbre de travail non propre : commite ou range tes changements"

ENTRIES=$(awk '/^## \[Unreleased\]/{on=1; next} on && /^## \[/{exit} on && /^[-*] /{n++} END{print n+0}' CHANGELOG.md)
[ "$ENTRIES" -gt 0 ] || die "aucune entrée sous ## [Unreleased] dans CHANGELOG.md"

if [ "${NAFLOW_SKIP_TESTS:-0}" != "1" ]; then
  echo "▶ Tests…"
  cargo test --workspace --release --quiet
fi

echo "▶ Version $OLD → $NEW"
awk -v old="$OLD" -v new="$NEW" '!done && $0 == "version = \"" old "\"" {print "version = \"" new "\""; done=1; next} {print}' \
  Cargo.toml > Cargo.toml.tmp && mv Cargo.toml.tmp Cargo.toml
# Versions des dépendances internes (naflow-* = { path = …, version = "X.Y.Z" }).
sed -E "s/^(naflow[a-z-]* = \{ path = \"[^\"]+\", version = \")$OLD(\" \})/\1$NEW\2/" \
  Cargo.toml > Cargo.toml.tmp && mv Cargo.toml.tmp Cargo.toml
# Version des exemples (naflow.toml), qui suit celle du workspace.
for f in examples/*/naflow.toml; do
  [ -f "$f" ] || continue
  sed "s/^version = \"$OLD\"/version = \"$NEW\"/" "$f" > "$f.tmp" && mv "$f.tmp" "$f"
done
cargo update --workspace --quiet

DATE=$(date +%Y-%m-%d)
awk -v new="$NEW" -v old="$OLD" -v date="$DATE" -v repo="$REPO" '
  /^## \[Unreleased\]/ {print; print ""; print "## [" new "] - " date; next}
  /^\[Unreleased\]: / {print "[Unreleased]: " repo "/compare/v" new "...HEAD"; print "[" new "]: " repo "/compare/v" old "...v" new; next}
  {print}
' CHANGELOG.md > CHANGELOG.md.tmp && mv CHANGELOG.md.tmp CHANGELOG.md

git add Cargo.toml Cargo.lock CHANGELOG.md examples/*/naflow.toml
git commit -q -m "chore(release): v$NEW"
git tag -a "v$NEW" -m "Naflow v$NEW"
echo "✅ v$NEW prête (commit + tag). Publie avec :  git push origin main --follow-tags"
