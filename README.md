# Driftely-Wallpaper

**Driftely-Wallpaper** est un gestionnaire open-source de fonds d'écran vidéo, flux YouTube/URL et pages Web/HTML animées pour **KDE Plasma 6** (Wayland et X11), inspiré de *Lively Wallpaper* et écrit en Rust, QML et JavaScript.

> Navigation rapide : [Fonctionnalités](#fonctionnalités) • [Installation](#installation) • [Architecture](#architecture) • [Utilisation](#utilisation) • [Compiler depuis les sources](#compiler-depuis-les-sources) • [Licence](#licence)

---

## Fonctionnalités

- **Plugin natif KDE Plasma 6 (`org.driftely.wallpaper`)** : lecture vidéo matérielle/FFmpeg via `QtMultimedia`, images statiques, et chargement dynamique `QtWebEngine` pour les fonds interactifs HTML/Web.
- **Lancement direct au démarrage & changement dynamique en direct** : restauration automatique des fonds d'écran enregistrés à l'ouverture de session (`startup_restore`), démarrage silencieux en arrière-plan dans la zone de notification (`driftely-ui --minimized`), et synchronisation instantanée des changements de fond d'écran sur les écrans actifs sans mise en pause bloquante.
- **Importation locale & distante** : sélecteur natif KDE (`kdialog`, avec repli `zenity`), glisser-déposer, saisie directe de chemins locaux, copie optionnelle dans la bibliothèque Driftely, import d'archives `.zip` / dossiers HTML et téléchargement/streaming via `yt-dlp`.
- **Système d'adaptabilité des formats vidéo à l'écran du PC** :
  - *Temps réel (QML)* : le mode `Adaptive` (par défaut) compare dynamiquement le ratio de la vidéo à celui de chaque écran ; il recadre proprement si les ratios sont proches, ou bascule automatiquement en mode `BlurFit` (vidéo complète centrée sur un arrière-plan flouté synchronisé via `ShaderEffectSource` + `MultiEffect`) lorsque le format diffère (ex. vidéo verticale `9:16` sur écran `16:9`).
  - *Ré-encodage sur mesure (`ffmpeg`)* : diagnostic de compatibilité par écran, badges visuels dans la bibliothèque et adaptation H.264/MP4 (`Auto`, `BlurFill`, `CropFill`, `FitPad`, `Stretch`, `OptimizeCodec`) depuis l'interface ou la CLI (`driftely adapt`).
- **Application compagnon Tauri v2 + CLI** : interface légère HTML/CSS/JS sans dépendance `npm`, icône dans la zone de notification et binaire CLI `driftely`.

---

## Installation

Pour installer **Driftely-Wallpaper** sur Debian, Ubuntu, Parrot OS ou toute distribution basée sur Debian avec KDE Plasma 6 (`amd64`), [cliquez ici pour télécharger directement le paquet `.deb` (`driftely-wallpaper_0.1.3_amd64.deb`)](https://github.com/mariano07n-sys/Driftely-Wallpaper/releases/download/v0.1.3/driftely-wallpaper_0.1.3_amd64.deb).

*(Vous pouvez également consulter toutes les versions publiées sur la page des [Releases GitHub](https://github.com/mariano07n-sys/Driftely-Wallpaper/releases).)*

Une fois le fichier téléchargé, installez-le avec :

```bash
sudo dpkg -i ~/Téléchargements/driftely-wallpaper_0.1.3_amd64.deb
```

*(Ou via `sudo apt install ./driftely-wallpaper_0.1.3_amd64.deb`.)*

### Ce que fait le paquet `.deb` à l'installation

1. Installe les binaires `/usr/bin/driftely-ui` et `/usr/bin/driftely`.
2. Installe le plugin Plasma `/usr/share/plasma/wallpapers/org.driftely.wallpaper` (et nettoie d'éventuelles anciennes versions locales).
3. Configure l'entrée de menu système et le démarrage automatique en arrière-plan (`/etc/xdg/autostart/driftely.desktop`).
4. Vérifie automatiquement toutes les dépendances système manquantes (bibliothèques GTK/WebKit2GTK/AppIndicator, `ffmpeg`, `yt-dlp`, `kdialog`, `unzip`, `kpackagetool6`, modules QML Qt6 `QtMultimedia`, `QtQuick.Effects`, `QtWebEngine`) et lance leur installation en arrière-plan via `apt-get` si certaines sont absentes (journal disponible dans `/var/log/driftely-deps-install.log`).

### Versions publiées

- **[`v0.1.3`](https://github.com/mariano07n-sys/Driftely-Wallpaper/releases/tag/v0.1.3)** *(dernière version)* : refonte complète de l'interface en **Soft Liquid Glass** (Bleu Ciel / Azur, Rouge Ambre, givre violet à micro-grain et serif italique), nouvelle icône squircle verre liquide `128×128`/`32×32`, et automatisation des releases GitHub.
- **[`v0.1.2`](https://github.com/mariano07n-sys/Driftely-Wallpaper/releases/tag/v0.1.2)** : correction du blocage `QtMultimedia` (`MediaPlayer` bloqué à l'arrêt lors d'un changement de vidéo à chaud sous Qt 6.8) pour un changement dynamique et fluide en direct.
- **[`v0.1.1`](https://github.com/mariano07n-sys/Driftely-Wallpaper/releases/tag/v0.1.1)** : suppression du système de pause, synchronisation temps réel Plasma 6, correction du contraste sombre sur *Écran cible* et nettoyage des anciens scripts KWin/surcharges locales.
- **[`v0.1.0`](https://github.com/mariano07n-sys/Driftely-Wallpaper/releases/tag/v0.1.0)** : première release open-source avec plugin Plasma 6, lancement au démarrage, importation locale/URL, adaptation des formats vidéo et paquet `.deb`.

## Architecture

- **`plasma-wallpaper/`** (`org.driftely.wallpaper`) : plugin natif `Plasma/Wallpaper` (QML / Qt6) avec `VideoLayer.qml` (lecture vidéo continue `autoPlay` et arrière-plan flouté `Adaptive`/`BlurFit`) et `WebLayer.qml` (`QtWebEngine`), relié au signal temps réel de changement d'état.
- **`crates/driftely-core`** : bibliothèque centrale — gestion des médias locaux, extraction de métadonnées/miniatures (`ffprobe` / `ffmpeg`), import URL/YouTube (`yt-dlp`), moteur d'adaptation de format vidéo (`adapt.rs`) et persistance TOML/JSON.
- **`crates/driftely-kde`** : pilotage de `org.kde.PlasmaShell` (`evaluateScript`), synchronisation live (`live_state`), restauration des fonds d'écran au démarrage, gestion XDG autostart et daemon de démarrage.
- **`crates/driftely-cli`** : binaire CLI `driftely` et mode daemon autonome (`driftely daemon`).
- **`apps/driftely-ui`** : application compagnon **Tauri v2** (backend Rust + `tray-icon` + interface web locale).
- **`packaging/deb/`** & **`scripts/`** : scripts d'installation KDE et de construction du paquet `.deb`.

---

## Utilisation

### Interface graphique

Lancez **Driftely Wallpaper** depuis le menu d'applications KDE ou en ligne de commande :

```bash
driftely-ui
```

L'application se réduit dans la zone de notification à la fermeture et démarre automatiquement en mode minimisé (`driftely-ui --minimized`) à l'ouverture de session KDE.

### Ligne de commande (`driftely`)

```bash
# Lister les écrans détectés par KDE Plasma
driftely screens

# Importer une vidéo locale, un dossier HTML ou une URL YouTube
driftely import /chemin/vers/video.mp4 --copy
driftely import-url "https://www.youtube.com/watch?v=..." --mode download

# Adapter une vidéo au format et à la résolution de votre écran via ffmpeg
driftely adapt <ID_OU_CHEMIN> --screen 0 --strategy auto

# Appliquer un fond d'écran (mode adaptatif par défaut)
driftely set <ID_OU_CHEMIN> --screen all --fill adaptive

# Restaurer immédiatement les fonds d'écran sauvegardés
driftely restore

# Activer/désactiver le lancement au démarrage de KDE
driftely autostart --enable
```

---

## Compiler depuis les sources

### Prérequis système

- KDE Plasma 6 (`plasma-workspace`, `kpackagetool6`)
- Modules QML Qt 6 (`qml6-module-qtmultimedia`, `qml6-module-qtquick-effects`, et `qml6-module-qtwebengine` pour les fonds Web)
- Outils runtime : `ffmpeg`, `yt-dlp`, `kdialog`, `unzip`
- Outils de compilation Rust + Tauri v2 : `rustc` / `cargo`, `libgtk-3-dev`, `libwebkit2gtk-4.1-dev`, `libdbus-1-dev`, `dpkg-deb`

### Étapes de compilation

```bash
# 1. Installer ou mettre à jour les plugins KDE Plasma 6 pour l'utilisateur courant
./scripts/install-kde.sh

# 2. Compiler les binaires release (driftely + driftely-ui)
cargo build --release

# 3. Exécuter les tests unitaires du workspace
cargo test --workspace

# 4. (Optionnel) Construire le paquet Debian .deb dans dist/
./scripts/build-deb.sh
```

---

## Licence

Distribué sous licence **GNU General Public License v3.0 or later** (`GPL-3.0-or-later`). Voir le fichier [LICENSE](LICENSE) pour plus de détails.
