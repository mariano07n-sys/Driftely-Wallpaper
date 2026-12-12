#!/usr/bin/env bash
set -euo pipefail

LOG_FILE="/var/log/driftely-deps-install.log"
STATUS_DIR="/var/lib/driftely"
STATUS_FILE="$STATUS_DIR/deps-status"
LOCK_FILE="/run/lock/driftely-deps.lock"

# Format: "pkg_or_alt1|pkg_or_alt2:optional_probe_type:probe_target"
DEPENDENCY_RULES=(
  "libgtk-3-0t64|libgtk-3-0:pkg:"
  "libwebkit2gtk-4.1-0:pkg:"
  "libjavascriptcoregtk-4.1-0:pkg:"
  "libsoup-3.0-0:pkg:"
  "libglib2.0-0t64|libglib2.0-0:pkg:"
  "libayatana-appindicator3-1|libappindicator3-1:pkg:"
  "libcairo2:pkg:"
  "libpango-1.0-0:pkg:"
  "libgdk-pixbuf-2.0-0:pkg:"
  "libdbus-1-3:pkg:"
  "ffmpeg:bin:ffmpeg"
  "yt-dlp:bin:yt-dlp"
  "kdialog:bin:kdialog"
  "unzip:bin:unzip"
  "kpackagetool6:bin:kpackagetool6"
  "qml6-module-qtmultimedia:qml:QtMultimedia"
  "qml6-module-qtquick-effects:qml:QtQuick/Effects"
  "qml6-module-qtwebengine:qml:QtWebEngine"
)

log_msg() {
  local ts
  ts="$(date '+%Y-%m-%d %H:%M:%S')"
  printf '[%s] %s\n' "$ts" "$*"
}

is_pkg_installed() {
  local pkg="$1"
  dpkg-query -W -f='${Status}' "$pkg" 2>/dev/null | grep -qx "install ok installed"
}

has_qml_module() {
  local subdir="$1"
  local base
  for base in /usr/lib/x86_64-linux-gnu/qt6/qml /usr/lib/aarch64-linux-gnu/qt6/qml /usr/lib/qt6/qml; do
    if [ -d "$base/$subdir" ]; then
      return 0
    fi
  done
  return 1
}

rule_satisfied() {
  local pkgs_spec="$1"
  local probe_type="$2"
  local probe_target="$3"

  local IFS='|'
  local pkg
  for pkg in $pkgs_spec; do
    if is_pkg_installed "$pkg"; then
      return 0
    fi
  done

  case "$probe_type" in
    bin)
      command -v "$probe_target" >/dev/null 2>&1 && return 0
      ;;
    qml)
      has_qml_module "$probe_target" && return 0
      ;;
  esac
  return 1
}

resolve_candidate_pkg() {
  local pkgs_spec="$1"
  local IFS='|'
  local pkg
  local first=""
  for pkg in $pkgs_spec; do
    if [ -z "$first" ]; then
      first="$pkg"
    fi
    if apt-cache show "$pkg" >/dev/null 2>&1; then
      printf '%s\n' "$pkg"
      return 0
    fi
  done
  printf '%s\n' "$first"
}

collect_missing_packages() {
  local missing=()
  local rule pkgs_spec probe_type probe_target candidate
  for rule in "${DEPENDENCY_RULES[@]}"; do
    IFS=':' read -r pkgs_spec probe_type probe_target <<<"$rule"
    if ! rule_satisfied "$pkgs_spec" "$probe_type" "$probe_target"; then
      candidate="$(resolve_candidate_pkg "$pkgs_spec")"
      if [ -n "$candidate" ]; then
        missing+=("$candidate")
      fi
    fi
  done
  if [ "${#missing[@]}" -gt 0 ]; then
    printf '%s\n' "${missing[@]}"
  fi
}

wait_for_dpkg_idle() {
  local tries=0
  while [ "$tries" -lt 90 ]; do
    if ! pgrep -x dpkg >/dev/null 2>&1 \
      && ! pgrep -x apt >/dev/null 2>&1 \
      && ! pgrep -x apt-get >/dev/null 2>&1 \
      && ! pgrep -x aptitude >/dev/null 2>&1 \
      && ! pgrep -x packagekitd >/dev/null 2>&1; then
      if command -v fuser >/dev/null 2>&1; then
        if ! fuser /var/lib/dpkg/lock-frontend /var/lib/dpkg/lock /var/lib/apt/lists/lock >/dev/null 2>&1; then
          return 0
        fi
      else
        return 0
      fi
    fi
    sleep 2
    tries=$((tries + 1))
  done
  return 0
}

notify_desktop_user() {
  local title="$1"
  local body="$2"
  local user="${SUDO_USER:-}"
  if [ -z "$user" ] && command -v loginctl >/dev/null 2>&1; then
    user="$(loginctl list-sessions --no-legend 2>/dev/null | awk 'NR==1 {print $3}')"
  fi
  [ -z "$user" ] && return 0
  local uid
  uid="$(id -u "$user" 2>/dev/null || true)"
  [ -z "$uid" ] && return 0
  local bus="unix:path=/run/user/${uid}/bus"
  if [ -S "/run/user/${uid}/bus" ] && command -v runuser >/dev/null 2>&1; then
    if command -v notify-send >/dev/null 2>&1; then
      runuser -u "$user" -- env DBUS_SESSION_BUS_ADDRESS="$bus" notify-send -i driftely "$title" "$body" >/dev/null 2>&1 || true
    fi
  fi
}

install_missing_now() {
  mkdir -p "$(dirname "$LOG_FILE")" "$STATUS_DIR" /run/lock
  exec 9>"$LOCK_FILE"
  if ! flock -n 9; then
    log_msg "Un autre processus d'installation des dépendances Driftely est déjà actif."
    return 0
  fi

  printf 'running\n' >"$STATUS_FILE"
  log_msg "Vérification des dépendances Driftely Wallpaper..."

  wait_for_dpkg_idle
  sleep 1

  mapfile -t initial_missing < <(collect_missing_packages)
  if [ "${#initial_missing[@]}" -eq 0 ]; then
    log_msg "Toutes les dépendances requises sont déjà installées."
    printf 'ok\n' >"$STATUS_FILE"
    return 0
  fi

  log_msg "Dépendances manquantes détectées : ${initial_missing[*]}"
  log_msg "Mise à jour de l'index APT..."
  if ! DEBIAN_FRONTEND=noninteractive apt-get -o DPkg::Lock::Timeout=180 update -qq; then
    log_msg "Avertissement : apt-get update a échoué (hors ligne ou source indisponible) ; tentative d'installation depuis le cache."
  fi

  mapfile -t resolved_missing < <(collect_missing_packages)
  if [ "${#resolved_missing[@]}" -eq 0 ]; then
    log_msg "Toutes les dépendances sont maintenant satisfaites."
    printf 'ok\n' >"$STATUS_FILE"
    return 0
  fi

  log_msg "Installation en arrière-plan de : ${resolved_missing[*]}"
  if DEBIAN_FRONTEND=noninteractive apt-get -o DPkg::Lock::Timeout=180 install -y --no-install-recommends "${resolved_missing[@]}"; then
    mapfile -t remaining < <(collect_missing_packages)
    if [ "${#remaining[@]}" -eq 0 ]; then
      log_msg "Toutes les dépendances Driftely ont été installées avec succès."
      printf 'ok\n' >"$STATUS_FILE"
      notify_desktop_user "Driftely Wallpaper" "Toutes les dépendances système ont été installées."
      return 0
    fi
    log_msg "Avertissement : certaines dépendances restent manquantes : ${remaining[*]}"
    printf 'partial:%s\n' "${remaining[*]}" >"$STATUS_FILE"
    return 1
  else
    log_msg "Erreur lors de l'installation des dépendances via apt-get."
    printf 'error\n' >"$STATUS_FILE"
    notify_desktop_user "Driftely Wallpaper" "Échec partiel de l'installation des dépendances (voir /var/log/driftely-deps-install.log)."
    return 1
  fi
}

case "${1:---check}" in
  --check)
    mapfile -t missing < <(collect_missing_packages)
    if [ "${#missing[@]}" -eq 0 ]; then
      echo "OK: toutes les dépendances Driftely Wallpaper sont installées."
      exit 0
    fi
    echo "Dépendances manquantes : ${missing[*]}"
    exit 1
    ;;
  --install)
    install_missing_now
    ;;
  --background-worker)
    install_missing_now >>"$LOG_FILE" 2>&1
    ;;
  *)
    echo "Usage: $0 [--check|--install|--background-worker]" >&2
    exit 2
    ;;
esac
