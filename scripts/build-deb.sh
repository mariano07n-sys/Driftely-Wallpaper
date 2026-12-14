#!/usr/bin/env bash
set -euo pipefail
umask 0022

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
PKG_NAME="driftely-wallpaper"
VERSION="${1:-0.1.3}"
ARCH="$(dpkg --print-architecture)"
STAGE_DIR="$ROOT_DIR/target/deb-pkg/${PKG_NAME}_${VERSION}_${ARCH}"
DIST_DIR="$ROOT_DIR/dist"
DEB_PATH="$DIST_DIR/${PKG_NAME}_${VERSION}_${ARCH}.deb"

SKIP_BUILD="${DRIFTELY_SKIP_BUILD:-0}"
if [ "$SKIP_BUILD" != "1" ]; then
    echo "Compilation des binaires release..."
    cargo build --release --manifest-path "$ROOT_DIR/Cargo.toml"
fi

CLI_BIN="$ROOT_DIR/target/release/driftely"
UI_BIN="$ROOT_DIR/target/release/driftely-ui"
if [ ! -x "$CLI_BIN" ] || [ ! -x "$UI_BIN" ]; then
    echo "Erreur : binaires release introuvables dans $ROOT_DIR/target/release/" >&2
    exit 1
fi

rm -rf "$STAGE_DIR"
mkdir -p \
    "$STAGE_DIR/DEBIAN" \
    "$STAGE_DIR/usr/bin" \
    "$STAGE_DIR/usr/lib/driftely" \
    "$STAGE_DIR/usr/share/applications" \
    "$STAGE_DIR/usr/share/driftely/plasma-wallpaper" \
    "$STAGE_DIR/usr/share/plasma/wallpapers/org.driftely.wallpaper" \
    "$STAGE_DIR/usr/share/icons/hicolor/128x128/apps" \
    "$STAGE_DIR/usr/share/icons/hicolor/32x32/apps" \
    "$STAGE_DIR/usr/share/doc/$PKG_NAME" \
    "$STAGE_DIR/etc/xdg/autostart" \
    "$DIST_DIR"

cp "$CLI_BIN" "$STAGE_DIR/usr/bin/driftely"
cp "$UI_BIN" "$STAGE_DIR/usr/bin/driftely-ui"
if command -v strip >/dev/null 2>&1; then
    strip --strip-unneeded "$STAGE_DIR/usr/bin/driftely" "$STAGE_DIR/usr/bin/driftely-ui" || true
fi
chmod 0755 "$STAGE_DIR/usr/bin/driftely" "$STAGE_DIR/usr/bin/driftely-ui"

cp -a "$ROOT_DIR/plasma-wallpaper/." "$STAGE_DIR/usr/share/plasma/wallpapers/org.driftely.wallpaper/"
cp -a "$ROOT_DIR/plasma-wallpaper/." "$STAGE_DIR/usr/share/driftely/plasma-wallpaper/"

install -m 0755 "$ROOT_DIR/packaging/deb/install-missing-deps.sh" "$STAGE_DIR/usr/lib/driftely/install-missing-deps.sh"
install -m 0644 "$ROOT_DIR/packaging/deb/org.driftely.app.desktop" "$STAGE_DIR/usr/share/applications/org.driftely.app.desktop"
install -m 0644 "$ROOT_DIR/packaging/deb/driftely-autostart.desktop" "$STAGE_DIR/etc/xdg/autostart/driftely.desktop"
install -m 0644 "$ROOT_DIR/apps/driftely-ui/icons/icon.png" "$STAGE_DIR/usr/share/icons/hicolor/128x128/apps/driftely.png"
install -m 0644 "$ROOT_DIR/apps/driftely-ui/icons/32x32.png" "$STAGE_DIR/usr/share/icons/hicolor/32x32/apps/driftely.png"
install -m 0644 "$ROOT_DIR/README.md" "$STAGE_DIR/usr/share/doc/$PKG_NAME/README.md"

cat >"$STAGE_DIR/usr/share/doc/$PKG_NAME/copyright" <<'EOF'
Format: https://www.debian.org/doc/packaging-manuals/copyright-format/1.0/
Upstream-Name: Driftely-Wallpaper
Source: https://github.com/mariano07n-sys/Driftely-Wallpaper

Files: *
Copyright: 2026 Driftely Contributors
License: GPL-3.0-or-later
 On Debian systems, the complete text of the GNU General Public License version 3
 can be found in `/usr/share/common-licenses/GPL-3'.
EOF
chmod 0644 "$STAGE_DIR/usr/share/doc/$PKG_NAME/copyright"

cat >"$STAGE_DIR/usr/share/doc/$PKG_NAME/changelog" <<EOF
driftely-wallpaper ($VERSION) unstable; urgency=medium

  * Refonte complète de l'interface compagnon Tauri en Soft Liquid Glass
    (Bleu Ciel / Azur, Rouge Ambre, givre perle-violette à micro-grain et
    titres serif italique) avec aperçu dynamique du fond actif.
  * Nouvelle icône squircle verre liquide 128x128 et 32x32 pour le lanceur
    KDE Plasma et la zone de notification.
  * Automatisation des builds et publications GitHub Releases via GitHub Actions.

 -- Driftely Contributors <maintainers@driftely.org>  $(date -R)
EOF
gzip -9n "$STAGE_DIR/usr/share/doc/$PKG_NAME/changelog"
chmod 0644 "$STAGE_DIR/usr/share/doc/$PKG_NAME/changelog.gz"

find "$STAGE_DIR/usr/share" -type d -exec chmod 0755 {} +
find "$STAGE_DIR/usr/share" -type f -exec chmod 0644 {} +
chmod 0644 "$STAGE_DIR/etc/xdg/autostart/driftely.desktop"

INSTALLED_SIZE="$(du -sk "$STAGE_DIR" | cut -f1)"

cat >"$STAGE_DIR/DEBIAN/control" <<EOF
Package: $PKG_NAME
Version: $VERSION
Section: video
Priority: optional
Architecture: $ARCH
Maintainer: Driftely Contributors <maintainers@driftely.org>
Homepage: https://github.com/mariano07n-sys/Driftely-Wallpaper
Installed-Size: $INSTALLED_SIZE
Depends: libc6, libgcc-s1, libstdc++6, libdbus-1-3, apt
Recommends: libgtk-3-0t64 | libgtk-3-0, libwebkit2gtk-4.1-0, libjavascriptcoregtk-4.1-0, libsoup-3.0-0, libglib2.0-0t64 | libglib2.0-0, libayatana-appindicator3-1 | libappindicator3-1, libcairo2, libpango-1.0-0, libgdk-pixbuf-2.0-0, ffmpeg, yt-dlp, kdialog, unzip, kpackagetool6, qml6-module-qtmultimedia, qml6-module-qtquick-effects, qml6-module-qtwebengine
Description: Animated video and web wallpaper manager for KDE Plasma 6
 Driftely Wallpaper provides a native KDE Plasma 6 Wallpaper plugin, a
 CLI/daemon, and a Tauri companion app supporting live wallpaper switching,
 local videos, YouTube/URL streams, HTML wallpapers, startup restoration,
 and automatic screen aspect-ratio adaptation.
EOF

cat >"$STAGE_DIR/DEBIAN/conffiles" <<'EOF'
/etc/xdg/autostart/driftely.desktop
EOF

cat >"$STAGE_DIR/DEBIAN/postinst" <<'EOF'
#!/bin/sh
set -e

case "$1" in
    configure)
        if command -v gtk-update-icon-cache >/dev/null 2>&1; then
            gtk-update-icon-cache -q /usr/share/icons/hicolor || true
        fi
        if command -v update-desktop-database >/dev/null 2>&1; then
            update-desktop-database -q /usr/share/applications || true
        fi

        if [ -n "${SUDO_USER:-}" ] && [ "$SUDO_USER" != "root" ]; then
            USER_HOME="$(getent passwd "$SUDO_USER" | cut -d: -f6 || true)"
            if [ -n "$USER_HOME" ] && [ -d "$USER_HOME" ]; then
                rm -rf "$USER_HOME/.local/share/kwin/scripts/driftely-fullscreen-watcher"
                rm -rf "$USER_HOME/.local/share/plasma/wallpapers/org.driftely.wallpaper"
            fi
        fi

        if [ -x /usr/lib/driftely/install-missing-deps.sh ]; then
            if ! MISSING_OUT="$(/usr/lib/driftely/install-missing-deps.sh --check 2>&1)"; then
                echo "Driftely: $MISSING_OUT"
                echo "Driftely: installation des dépendances manquantes lancée en arrière-plan (/var/log/driftely-deps-install.log)."
                mkdir -p /var/log /var/lib/driftely /run/lock
                if command -v systemd-run >/dev/null 2>&1 && [ -d /run/systemd/system ]; then
                    systemctl reset-failed driftely-deps-install.service >/dev/null 2>&1 || true
                    systemd-run \
                        --unit=driftely-deps-install \
                        --description="Installation en arrière-plan des dépendances Driftely Wallpaper" \
                        --collect \
                        --no-block \
                        /usr/lib/driftely/install-missing-deps.sh --background-worker </dev/null >/dev/null 2>&1 || true
                else
                    (
                        for fd in /proc/self/fd/*; do
                            fd_num="${fd##*/}"
                            case "$fd_num" in
                                0|1|2) ;;
                                *) eval "exec ${fd_num}>&-" 2>/dev/null || true ;;
                            esac
                        done
                        nohup setsid /usr/lib/driftely/install-missing-deps.sh --background-worker </dev/null >/var/log/driftely-deps-install.log 2>&1 &
                    )
                fi
            else
                echo "Driftely: $MISSING_OUT"
            fi
        fi
        ;;
esac

exit 0
EOF
chmod 0755 "$STAGE_DIR/DEBIAN/postinst"

cat >"$STAGE_DIR/DEBIAN/postrm" <<'EOF'
#!/bin/sh
set -e

case "$1" in
    remove|purge)
        if command -v gtk-update-icon-cache >/dev/null 2>&1; then
            gtk-update-icon-cache -q /usr/share/icons/hicolor || true
        fi
        if command -v update-desktop-database >/dev/null 2>&1; then
            update-desktop-database -q /usr/share/applications || true
        fi
        ;;
esac

if [ "$1" = "purge" ]; then
    rm -rf /var/lib/driftely /var/log/driftely-deps-install.log /run/lock/driftely-deps.lock
fi

exit 0
EOF
chmod 0755 "$STAGE_DIR/DEBIAN/postrm"

chmod 0755 "$STAGE_DIR" "$STAGE_DIR/DEBIAN"
chmod 0644 "$STAGE_DIR/DEBIAN/control" "$STAGE_DIR/DEBIAN/conffiles"
find "$STAGE_DIR" -type d -exec chmod 0755 {} +
chmod 0755 "$STAGE_DIR/usr/bin/driftely" "$STAGE_DIR/usr/bin/driftely-ui" "$STAGE_DIR/usr/lib/driftely/install-missing-deps.sh" "$STAGE_DIR/DEBIAN/postinst" "$STAGE_DIR/DEBIAN/postrm"

dpkg-deb --root-owner-group --build "$STAGE_DIR" "$DEB_PATH"
echo "Paquet .deb généré : $DEB_PATH"
