#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
WALLPAPER_PKG="$ROOT_DIR/plasma-wallpaper"

if ! command -v kpackagetool6 >/dev/null 2>&1; then
    echo "Erreur : kpackagetool6 est introuvable. KDE Plasma 6 est requis." >&2
    exit 1
fi

install_or_upgrade() {
    local pkg_type="$1"
    local pkg_path="$2"
    local pkg_id="$3"
    local user_pkg_dir="${XDG_DATA_HOME:-$HOME/.local/share}/plasma/wallpapers/$pkg_id"

    if [ -d "$user_pkg_dir" ]; then
        echo "Mise à jour de $pkg_id ($pkg_type)..."
        if ! kpackagetool6 --type "$pkg_type" --upgrade "$pkg_path"; then
            echo "Nouvelle tentative d'installation locale de $pkg_id..."
            kpackagetool6 --type "$pkg_type" --install "$pkg_path"
        fi
    else
        echo "Installation de $pkg_id ($pkg_type)..."
        kpackagetool6 --type "$pkg_type" --install "$pkg_path"
    fi
}

install_or_upgrade "Plasma/Wallpaper" "$WALLPAPER_PKG" "org.driftely.wallpaper"

# Nettoyer un éventuel ancien script KWin de mise en pause (< 0.1.1)
if command -v qdbus6 >/dev/null 2>&1; then
    qdbus6 org.kde.KWin /Scripting unloadScript driftely-fullscreen-watcher >/dev/null 2>&1 || true
elif command -v qdbus >/dev/null 2>&1; then
    qdbus org.kde.KWin /Scripting unloadScript driftely-fullscreen-watcher >/dev/null 2>&1 || true
fi
kpackagetool6 --type KWin/Script --remove driftely-fullscreen-watcher >/dev/null 2>&1 || true

echo "Plugin KDE Plasma 6 installé avec succès."
echo "Vous pouvez maintenant compiler l'application avec : cargo build --release"
