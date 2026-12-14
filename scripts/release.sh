#!/usr/bin/env bash
set -euo pipefail

if [ "$#" -lt 1 ]; then
    echo "Usage: $0 <version> [summary]" >&2
    echo "Example: $0 0.1.4 \"Amélioration des shaders WebGL\"" >&2
    exit 1
fi

RAW_VERSION="$1"
VERSION="${RAW_VERSION#v}"
TAG="v${VERSION}"
SUMMARY="${2:-Publication de la version ${TAG}.}"
ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"

cd "$ROOT_DIR"

if ! [[ "$VERSION" =~ ^[0-9]+\.[0-9]+\.[0-9]+([.-][0-9A-Za-z.-]+)?$ ]]; then
    echo "Erreur : format de version invalide '$RAW_VERSION' (attendu ex. 0.1.4)." >&2
    exit 1
fi

if [ -n "$(git status --porcelain)" ]; then
    echo "Erreur : le dépôt contient des modifications non validées. Commitez ou nettoyez avant de lancer une release." >&2
    exit 1
fi

if git rev-parse "$TAG" >/dev/null 2>&1; then
    echo "Erreur : le tag '$TAG' existe déjà." >&2
    exit 1
fi

PREV_VERSION="$(grep -m1 '^version = ' Cargo.toml | cut -d'"' -f2)"
PREV_TAG="v${PREV_VERSION}"

python3 - "$VERSION" "$PREV_VERSION" "$SUMMARY" <<'PY'
import pathlib, re, sys

ver, prev_ver, summary = sys.argv[1], sys.argv[2], sys.argv[3]
tag = f"v{ver}"
prev_tag = f"v{prev_ver}"

def replace_once(path_str, pattern, repl):
    p = pathlib.Path(path_str)
    text = p.read_text(encoding="utf-8")
    new_text, count = re.subn(pattern, repl, text, count=1, flags=re.MULTILINE)
    if count != 1:
        raise RuntimeError(f"Expected 1 match in {path_str} for {pattern}, got {count}")
    p.write_text(new_text, encoding="utf-8")

replace_once(
    "Cargo.toml",
    r'^(\[workspace\.package\]\nversion\s*=\s*")[^"]+(")',
    rf'\g<1>{ver}\g<2>',
)
replace_once(
    "apps/driftely-ui/tauri.conf.json",
    r'^(\s*"version":\s*")[^"]+(")',
    rf'\g<1>{ver}\g<2>',
)
replace_once(
    "plasma-wallpaper/metadata.json",
    r'^(\s*"Version":\s*")[^"]+(")',
    rf'\g<1>{ver}\g<2>',
)
replace_once(
    "scripts/build-deb.sh",
    r'^(VERSION="\$\{1:-)[^}]+(\}")',
    rf'\g<1>{ver}\g<2>',
)
replace_once(
    "scripts/build-deb.sh",
    r'(cat >"\$STAGE_DIR/usr/share/doc/\$PKG_NAME/changelog" <<EOF\ndriftely-wallpaper \(\$VERSION\) unstable; urgency=medium\n\n)[\s\S]*?(\n\n -- Driftely Contributors)',
    rf'\g<1>  * {summary}\g<2>',
)

readme = pathlib.Path("README.md")
rtext = readme.read_text(encoding="utf-8")
rtext = rtext.replace(f"releases/download/{prev_tag}/driftely-wallpaper_{prev_ver}_amd64.deb", f"releases/download/{tag}/driftely-wallpaper_{ver}_amd64.deb")
rtext = rtext.replace(f"driftely-wallpaper_{prev_ver}_amd64.deb", f"driftely-wallpaper_{ver}_amd64.deb")
rtext = rtext.replace(" *(dernière version)*", "")
marker = "### Versions publiées\n\n"
if marker not in rtext:
    raise RuntimeError("Missing '### Versions publiées' section in README.md")
entry = f"- **[`{tag}`](https://github.com/mariano07n-sys/Driftely-Wallpaper/releases/tag/{tag})** *(dernière version)* : {summary}\n"
rtext = rtext.replace(marker, marker + entry, 1)
readme.write_text(rtext, encoding="utf-8")
PY

echo "Exécution des tests workspace (mise à jour de Cargo.lock)..."
cargo test --workspace

echo "Construction locale du paquet .deb pour vérification..."
./scripts/build-deb.sh "$VERSION"

git add Cargo.toml Cargo.lock apps/driftely-ui/tauri.conf.json plasma-wallpaper/metadata.json scripts/build-deb.sh README.md
git commit -m "chore: release ${TAG}"
git tag -a "$TAG" -m "Driftely Wallpaper ${TAG}"

echo "Push de main puis du tag ${TAG} (déclenchement automatique de GitHub Actions)..."
git push origin main
git push origin "$TAG"

echo "Release ${TAG} poussée ! Le workflow GitHub Actions va publier le .deb sur GitHub Releases."
