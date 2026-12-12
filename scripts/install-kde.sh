#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
WALLPAPER_PKG="$ROOT_DIR/plasma-wallpaper"
KWIN_PKG="$ROOT_DIR/kwin-script"

if ! command -v kpackagetool6 >/dev/null 2>&1; then
    echo "Erreur : kpackagetool6 est introuvable. KDE Plasma 6 est requis." >&2
    exit 1
fi

install_or_upgrade() {
    local pkg_type="$1"
    local pkg_path="$2"
    local pkg_id="$3"

    if kpackagetool6 --type "$pkg_type" --show "$pkg_id" >/dev/null 2>&1; then
        echo "Mise à jour de $pkg_id ($pkg_type)..."
        kpackagetool6 --type "$pkg_type" --upgrade "$pkg_path"
    else
        echo "Installation de $pkg_id ($pkg_type)..."
        kpackagetool6 --type "$pkg_type" --install "$pkg_path"
    fi
}

install_or_upgrade "Plasma/Wallpaper" "$WALLPAPER_PKG" "org.driftely.wallpaper"
install_or_upgrade "KWin/Script" "$KWIN_PKG" "driftely-fullscreen-watcher"

echo "Plugins KDE Plasma 6 installés avec succès."
echo "Vous pouvez maintenant compiler l'application avec : cargo build --release"
