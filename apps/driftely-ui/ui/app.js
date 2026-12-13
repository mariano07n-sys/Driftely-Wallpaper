const tauriCore = window.__TAURI__?.core;
const tauriEvent = window.__TAURI__?.event;
const tauriWebview = window.__TAURI__?.webview;

const invoke = (cmd, args = {}) => {
  if (!tauriCore?.invoke) {
    return Promise.reject(new Error("API Tauri indisponible"));
  }
  return tauriCore.invoke(cmd, args);
};

const toAssetSrc = (path) => {
  if (!path) return "";
  return tauriCore?.convertFileSrc ? tauriCore.convertFileSrc(path) : path;
};

function escapeHtml(raw) {
  return String(raw ?? "")
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;")
    .replace(/'/g, "&#39;");
}

const state = {
  bootstrap: null,
  selectedScreen: "all",
  filter: "all",
  search: "",
  toastTimer: null,
  adaptingItemId: null,
};

const els = {
  navButtons: document.querySelectorAll(".nav-btn"),
  views: document.querySelectorAll(".view"),
  screenSelect: document.getElementById("screen-select"),
  controlsTargetLabel: document.getElementById("controls-target-label"),
  pluginStatusPill: document.getElementById("plugin-status-pill"),
  daemonStatusPill: document.getElementById("daemon-status-pill"),
  pluginBanner: document.getElementById("plugin-banner"),
  autoPauseBanner: document.getElementById("auto-pause-banner"),
  autoPauseTitle: document.getElementById("auto-pause-title"),
  autoPauseDesc: document.getElementById("auto-pause-desc"),
  btnAutoPauseAction: document.getElementById("btn-auto-pause-action"),
  grid: document.getElementById("wallpaper-grid"),
  libraryEmpty: document.getElementById("library-empty"),
  searchInput: document.getElementById("search-input"),
  filterPills: document.querySelectorAll(".pill"),
  btnPauseToggle: document.getElementById("btn-pause-toggle"),
  ctrlFill: document.getElementById("ctrl-fill"),
  ctrlMuted: document.getElementById("ctrl-muted"),
  ctrlVolume: document.getElementById("ctrl-volume"),
  ctrlVolumeVal: document.getElementById("ctrl-volume-val"),
  ctrlSpeed: document.getElementById("ctrl-speed"),
  ctrlSpeedVal: document.getElementById("ctrl-speed-val"),
  ctrlWebInteractive: document.getElementById("ctrl-web-interactive"),
  screensList: document.getElementById("screens-list"),
  diagnosticsList: document.getElementById("diagnostics-list"),
  setPauseFullscreen: document.getElementById("set-pause-fullscreen"),
  setPauseMaximized: document.getElementById("set-pause-maximized"),
  setPauseBattery: document.getElementById("set-pause-battery"),
  setPauseLock: document.getElementById("set-pause-lock"),
  setMinimizeTray: document.getElementById("set-minimize-tray"),
  setAutostart: document.getElementById("set-autostart"),
  setStartupRestore: document.getElementById("set-startup-restore"),
  setYtdlpQuality: document.getElementById("set-ytdlp-quality"),
  localModal: document.getElementById("local-modal"),
  localPathsInput: document.getElementById("local-paths-input"),
  localCopyLibrary: document.getElementById("local-copy-library"),
  localAutoApply: document.getElementById("local-auto-apply"),
  localAdaptMode: document.getElementById("local-adapt-mode"),
  localScreenFormatLabel: document.getElementById("local-screen-format-label"),
  localProgressBox: document.getElementById("local-progress-box"),
  localProgressFill: document.getElementById("local-progress-fill"),
  localProgressLabel: document.getElementById("local-progress-label"),
  btnSubmitLocal: document.getElementById("btn-submit-local"),
  adaptModal: document.getElementById("adapt-modal"),
  adaptItemTitle: document.getElementById("adapt-item-title"),
  adaptFormatComparison: document.getElementById("adapt-format-comparison"),
  adaptStrategy: document.getElementById("adapt-strategy"),
  adaptApplyAfter: document.getElementById("adapt-apply-after"),
  adaptReplaceOriginal: document.getElementById("adapt-replace-original"),
  adaptProgressBox: document.getElementById("adapt-progress-box"),
  adaptProgressFill: document.getElementById("adapt-progress-fill"),
  adaptProgressLabel: document.getElementById("adapt-progress-label"),
  btnSubmitAdapt: document.getElementById("btn-submit-adapt"),
  urlModal: document.getElementById("url-modal"),
  urlInput: document.getElementById("url-input"),
  urlMode: document.getElementById("url-mode"),
  urlProgressBox: document.getElementById("url-progress-box"),
  urlProgressFill: document.getElementById("url-progress-fill"),
  urlProgressLabel: document.getElementById("url-progress-label"),
  btnSubmitUrl: document.getElementById("btn-submit-url"),
  dropOverlay: document.getElementById("drop-overlay"),
  toast: document.getElementById("toast"),
};

function showToast(message) {
  els.toast.textContent = message;
  els.toast.classList.remove("hidden");
  clearTimeout(state.toastTimer);
  state.toastTimer = setTimeout(() => {
    els.toast.classList.add("hidden");
  }, 3600);
}

function formatDuration(secs) {
  if (!secs || secs <= 0) return "";
  const total = Math.round(secs);
  const m = Math.floor(total / 60);
  const s = total % 60;
  return `${m}:${String(s).padStart(2, "0")}`;
}

function gcd(a, b) {
  let x = Math.abs(Math.round(a));
  let y = Math.abs(Math.round(b));
  while (y !== 0) {
    const t = x % y;
    x = y;
    y = t;
  }
  return Math.max(1, x);
}

function simplifyRatio(width, height) {
  if (!width || !height) return "inconnu";
  const r = width / height;
  const known = [
    ["16:9", 16 / 9],
    ["16:10", 16 / 10],
    ["21:9", 21 / 9],
    ["32:9", 32 / 9],
    ["4:3", 4 / 3],
    ["5:4", 5 / 4],
    ["3:2", 3 / 2],
    ["1:1", 1],
    ["9:16", 9 / 16],
    ["10:16", 10 / 16],
    ["3:4", 3 / 4],
  ];
  for (const [label, target] of known) {
    if (Math.abs(r - target) / target <= 0.035) return label;
  }
  const d = gcd(width, height);
  return `${Math.round(width / d)}:${Math.round(height / d)}`;
}

function getTargetScreenFormat() {
  const screens = state.bootstrap?.screens || [];
  let chosen = null;
  if (state.selectedScreen !== "all") {
    chosen = screens.find((s) => String(s.screen) === state.selectedScreen) || null;
  }
  if (!chosen && screens.length > 0) {
    chosen = screens[0];
  }
  if (!chosen) {
    return { width: 1920, height: 1080, ratioLabel: "16:9", label: "1920×1080 (16:9)" };
  }
  const ratioLabel = simplifyRatio(chosen.width, chosen.height);
  return {
    width: chosen.width,
    height: chosen.height,
    ratioLabel,
    label: `Écran ${chosen.screen} — ${chosen.width}×${chosen.height} (${ratioLabel})`,
  };
}

function computeFormatCompatibility(item, screenFmt) {
  if (item.kind === "web") {
    return { cls: "", text: "Web / HTML adaptatif" };
  }
  if (!item.width || !item.height) {
    return { cls: "", text: `Ratio inconnu • Auto (${screenFmt.ratioLabel})` };
  }
  const vr = item.width / item.height;
  const sr = screenFmt.width / screenFmt.height;
  const delta = Math.max(vr / sr, sr / vr);
  const vLabel = simplifyRatio(item.width, item.height);

  if (delta <= 1.04) {
    return { cls: "ok", text: `${vLabel} • Compatible écran (${screenFmt.ratioLabel})` };
  }
  if (delta <= 1.25) {
    return { cls: "ok", text: `${vLabel} → ${screenFmt.ratioLabel} • Recadrage léger` };
  }
  return { cls: "warn", text: `${vLabel} → ${screenFmt.ratioLabel} • Fond flouté auto` };
}

function activeAssignmentForTarget() {
  const assignments = state.bootstrap?.config?.active_assignments || {};
  return assignments[state.selectedScreen] || assignments.all || null;
}

function isTargetPaused() {
  const a = activeAssignmentForTarget();
  return Boolean(a?.manual_paused);
}

function switchView(viewName) {
  els.navButtons.forEach((btn) => {
    btn.classList.toggle("active", btn.dataset.view === viewName);
  });
  els.views.forEach((view) => {
    view.classList.toggle("active", view.id === `view-${viewName}`);
  });
}

function renderStatus() {
  const b = state.bootstrap;
  if (!b) return;

  if (b.plugin_installed) {
    els.pluginStatusPill.textContent = "Plugin Plasma 6 actif";
    els.pluginStatusPill.className = "status-pill ok";
    els.pluginBanner.classList.add("hidden");
  } else {
    els.pluginStatusPill.textContent = "Plugin Plasma non installé";
    els.pluginStatusPill.className = "status-pill warn";
    els.pluginBanner.classList.remove("hidden");
  }

  const d = b.daemon_status;
  const reason = d?.active_pause_reason || null;
  if (d?.paused_screens?.length) {
    const reasonLabel =
      reason === "battery"
        ? "Batterie"
        : reason === "fullscreen"
          ? "Plein écran"
          : reason === "maximized"
            ? "Fenêtre maximisée"
            : reason === "screen_locked"
              ? "Session verrouillée"
              : reason === "manual"
                ? "Manuelle"
                : `${d.paused_screens.length} écran`;
    els.daemonStatusPill.textContent = `Pause auto • ${reasonLabel}`;
    els.daemonStatusPill.className = "status-pill warn";

    if (reason === "battery") {
      els.autoPauseTitle.textContent = "Lecture vidéo en pause (PC sur batterie)";
      els.autoPauseDesc.textContent =
        "La règle « Mettre en pause sur batterie » suspend le fond d'écran animé lorsqu'il n'est pas branché.";
      els.btnAutoPauseAction.textContent = "Autoriser la lecture sur batterie";
      els.btnAutoPauseAction.classList.remove("hidden");
      els.autoPauseBanner.classList.remove("hidden");
    } else if (reason === "fullscreen" || reason === "maximized") {
      els.autoPauseTitle.textContent = `Lecture en pause (${reasonLabel})`;
      els.autoPauseDesc.textContent =
        "Le fond d'écran reprendra automatiquement dès que la fenêtre concernée sera réduite ou fermée.";
      els.btnAutoPauseAction.classList.add("hidden");
      els.autoPauseBanner.classList.remove("hidden");
    } else {
      els.autoPauseBanner.classList.add("hidden");
    }
  } else {
    els.autoPauseBanner.classList.add("hidden");
    if (d?.kwin_watcher_active) {
      els.daemonStatusPill.textContent = d.on_battery ? "KWin actif • Batterie" : "KWin actif • Lecture";
      els.daemonStatusPill.className = "status-pill ok";
    } else {
      els.daemonStatusPill.textContent = "Watcher KWin en attente";
      els.daemonStatusPill.className = "status-pill muted";
    }
  }

  els.btnPauseToggle.textContent = isTargetPaused() ? "Reprendre la lecture" : "Mettre en pause";
}

function renderScreensDropdown() {
  const screens = state.bootstrap?.screens || [];
  const previous = state.selectedScreen;
  els.screenSelect.innerHTML = `<option value="all">Tous les écrans</option>`;
  for (const s of screens) {
    const opt = document.createElement("option");
    opt.value = String(s.screen);
    const ratio = simplifyRatio(s.width, s.height);
    opt.textContent = `Écran ${s.screen} (${s.width}×${s.height} • ${ratio})`;
    els.screenSelect.appendChild(opt);
  }
  const hasPrev = [...els.screenSelect.options].some((o) => o.value === previous);
  state.selectedScreen = hasPrev ? previous : "all";
  els.screenSelect.value = state.selectedScreen;
  els.controlsTargetLabel.textContent =
    state.selectedScreen === "all" ? "Tous les écrans" : `Écran ${state.selectedScreen}`;
}

function renderLibrary() {
  const items = state.bootstrap?.library?.items || [];
  const activeId = activeAssignmentForTarget()?.wallpaper_id || null;
  const query = state.search.trim().toLowerCase();
  const screenFmt = getTargetScreenFormat();

  const filtered = items.filter((item) => {
    if (state.filter !== "all" && item.kind !== state.filter) return false;
    if (query && !item.title.toLowerCase().includes(query)) return false;
    return true;
  });

  els.grid.innerHTML = "";
  els.libraryEmpty.classList.toggle("hidden", items.length > 0);

  for (const item of filtered) {
    const card = document.createElement("article");
    card.className = `card${item.id === activeId ? " active-card" : ""}`;

    const kindLabel =
      item.origin === "adapted_video"
        ? "ADAPTÉ"
        : item.origin === "you_tube_download"
          ? "YOUTUBE"
          : item.kind === "web"
            ? "WEB / HTML"
            : item.kind === "image"
              ? "IMAGE"
              : "VIDÉO";

    const codecPart = item.codec ? ` • ${item.codec.toUpperCase()}` : "";
    const res =
      item.width && item.height
        ? `${item.width}×${item.height}${codecPart}`
        : item.kind === "web"
          ? "Interactif"
          : "Média";
    const dur = formatDuration(item.duration_secs);
    const compat = computeFormatCompatibility(item, screenFmt);
    const thumbSrc = item.thumbnail_path
      ? toAssetSrc(item.thumbnail_path)
      : item.kind === "image"
        ? toAssetSrc(item.source)
        : "";

    card.innerHTML = `
      <div class="card-thumb">
        ${
          thumbSrc
            ? `<img src="${escapeHtml(thumbSrc)}" alt="" loading="lazy" />`
            : `<div class="thumb-placeholder">${escapeHtml(kindLabel)}</div>`
        }
        <span class="badge">${escapeHtml(kindLabel)}</span>
      </div>
      <div class="card-body">
        <div class="card-title" title="${escapeHtml(item.title)}">${escapeHtml(item.title)}</div>
        <div class="card-meta">
          <span>${escapeHtml(res)}</span>
          <span>${escapeHtml(dur)}</span>
        </div>
        <div class="format-pill ${compat.cls}">${escapeHtml(compat.text)}</div>
        <div class="card-actions">
          <button class="btn btn-primary btn-apply">Appliquer</button>
          ${
            item.kind === "video"
              ? `<button class="btn btn-secondary btn-adapt" title="Adapter la vidéo au format de l'écran">Adapter</button>`
              : ""
          }
          <button class="btn btn-danger btn-remove" title="Supprimer">Suppr.</button>
        </div>
      </div>
    `;

    card.querySelector(".card-thumb").addEventListener("click", () => applyItem(item));
    card.querySelector(".btn-apply").addEventListener("click", () => applyItem(item));
    const adaptBtn = card.querySelector(".btn-adapt");
    if (adaptBtn) {
      adaptBtn.addEventListener("click", () => openAdaptModal(item));
    }
    card.querySelector(".btn-remove").addEventListener("click", () => removeItem(item));
    els.grid.appendChild(card);
  }
}

function renderControlsAndScreens() {
  const a = activeAssignmentForTarget();
  els.ctrlFill.value = a?.fill_mode || "adaptive";
  els.ctrlMuted.checked = a ? Boolean(a.muted) : true;
  const volPct = Math.round((a?.volume ?? 0) * 100);
  els.ctrlVolume.value = String(volPct);
  els.ctrlVolumeVal.textContent = `${volPct}%`;
  const spd = Number(a?.playback_rate ?? 1.0);
  els.ctrlSpeed.value = String(spd);
  els.ctrlSpeedVal.textContent = `${spd.toFixed(2)}x`;
  els.ctrlWebInteractive.checked = Boolean(a?.web_interactive);

  const screens = state.bootstrap?.screens || [];
  els.screensList.innerHTML = "";
  if (screens.length === 0) {
    const err = state.bootstrap?.screens_error;
    els.screensList.innerHTML = `<div class="info-card"><div><strong>Aucun écran Plasma détecté</strong><small>${escapeHtml(err || "Session KDE Plasma 6 requise.")}</small></div></div>`;
    return;
  }

  for (const s of screens) {
    const isDriftely = s.wallpaper_plugin === "org.driftely.wallpaper";
    const ratio = simplifyRatio(s.width, s.height);
    const orientation = s.width >= s.height ? "Paysage" : "Portrait";
    const div = document.createElement("div");
    div.className = "info-card";
    div.innerHTML = `
      <div>
        <strong>Écran ${s.screen} — ${s.width}×${s.height} (${escapeHtml(ratio)} • ${orientation})</strong>
        <small>Plugin : ${escapeHtml(s.wallpaper_plugin)} • Source : ${escapeHtml(s.media_source || "aucune")}</small>
      </div>
      <span class="tag ${isDriftely ? "ok" : "bad"}">${isDriftely ? (s.paused ? "En pause" : "Actif") : "Autre plugin"}</span>
    `;
    els.screensList.appendChild(div);
  }
}

function renderSettingsAndDiagnostics() {
  const cfg = state.bootstrap?.config;
  if (cfg) {
    els.setPauseFullscreen.checked = cfg.pause_policy.pause_on_fullscreen;
    els.setPauseMaximized.checked = cfg.pause_policy.pause_on_maximized;
    els.setPauseBattery.checked = cfg.pause_policy.pause_on_battery;
    els.setPauseLock.checked = cfg.pause_policy.pause_on_screen_lock;
    els.setMinimizeTray.checked = cfg.minimize_to_tray;
    els.setAutostart.checked = cfg.autostart;
    els.setStartupRestore.checked = cfg.startup_restore;
    els.setYtdlpQuality.value = cfg.download_quality || "";
  }

  const tools = state.bootstrap?.tools || {};
  const checks = [
    ["Plugin KDE Plasma (org.driftely.wallpaper)", state.bootstrap?.plugin_installed],
    ["Script KWin 6 (driftely-fullscreen-watcher)", state.bootstrap?.kwin_installed],
    ["kpackagetool6", tools.kpackagetool6],
    ["ffmpeg / ffprobe (miniatures et adaptation format)", tools.ffmpeg && tools.ffprobe],
    ["yt-dlp (import YouTube / URL)", tools.yt_dlp],
    ["kdialog (sélecteur de fichiers natif KDE)", tools.kdialog],
  ];

  els.diagnosticsList.innerHTML = "";
  for (const [label, ok] of checks) {
    const row = document.createElement("div");
    row.className = "info-card";
    row.innerHTML = `
      <span>${escapeHtml(label)}</span>
      <span class="tag ${ok ? "ok" : "bad"}">${ok ? "OK" : "Absent"}</span>
    `;
    els.diagnosticsList.appendChild(row);
  }
}

function renderAll() {
  renderStatus();
  renderScreensDropdown();
  renderLibrary();
  renderControlsAndScreens();
  renderSettingsAndDiagnostics();
}

async function refreshBootstrap() {
  try {
    state.bootstrap = await invoke("get_bootstrap_state");
    renderAll();
  } catch (err) {
    showToast(`Erreur d'initialisation : ${err}`);
  }
}

async function applyItem(item) {
  try {
    const cfg = await invoke("apply_wallpaper", {
      itemId: item.id,
      screenTarget: state.selectedScreen,
      fillMode: els.ctrlFill.value,
      muted: els.ctrlMuted.checked,
      volume: Number(els.ctrlVolume.value) / 100,
      playbackRate: Number(els.ctrlSpeed.value),
      loopEnabled: true,
      webInteractive: els.ctrlWebInteractive.checked,
    });
    if (state.bootstrap) {
      state.bootstrap.config = cfg;
    }
    await refreshBootstrap();
    showToast(`Fond d'écran appliqué : ${item.title}`);
  } catch (err) {
    showToast(`Impossible d'appliquer : ${err}`);
  }
}

async function removeItem(item) {
  try {
    state.bootstrap.library = await invoke("remove_wallpaper", { itemId: item.id });
    renderLibrary();
    showToast(`Supprimé : ${item.title}`);
  } catch (err) {
    showToast(`Erreur de suppression : ${err}`);
  }
}

async function importViaPicker(mode = "files") {
  try {
    const res = await invoke("pick_media_files", { mode, copyIntoLibrary: true });
    if (res?.library) {
      state.bootstrap.library = res.library;
      renderLibrary();
      showToast(`${res.imported.length} média(s) ajouté(s) à la bibliothèque`);
    }
  } catch (err) {
    showToast(`Erreur d'import : ${err}`);
  }
}

async function installPlugins() {
  try {
    await invoke("install_kde_plugins");
    await refreshBootstrap();
    showToast("Plugins Plasma 6 et KWin installés");
  } catch (err) {
    showToast(`Échec installation KDE : ${err}`);
  }
}

function openLocalModal() {
  const screenFmt = getTargetScreenFormat();
  els.localScreenFormatLabel.textContent = `${screenFmt.width}×${screenFmt.height} (${screenFmt.ratioLabel})`;
  els.localPathsInput.value = "";
  els.localProgressBox.classList.add("hidden");
  els.localProgressFill.style.width = "0%";
  els.btnSubmitLocal.disabled = false;
  els.localModal.classList.remove("hidden");
  els.localPathsInput.focus();
}

function closeLocalModal() {
  els.localModal.classList.add("hidden");
}

function openAdaptModal(item) {
  state.adaptingItemId = item.id;
  const screenFmt = getTargetScreenFormat();
  const vRatio = item.width && item.height ? simplifyRatio(item.width, item.height) : "inconnu";
  const vSize = item.width && item.height ? `${item.width}×${item.height} (${vRatio})` : "Dimensions inconnues";

  els.adaptItemTitle.textContent = item.title;
  els.adaptFormatComparison.textContent = `Vidéo : ${vSize} → PC : ${screenFmt.label}`;
  els.adaptStrategy.value = "auto";
  els.adaptProgressBox.classList.add("hidden");
  els.adaptProgressFill.style.width = "0%";
  els.btnSubmitAdapt.disabled = false;
  els.adaptModal.classList.remove("hidden");
}

function closeAdaptModal() {
  els.adaptModal.classList.add("hidden");
  state.adaptingItemId = null;
}

function openUrlModal() {
  els.urlInput.value = "";
  els.urlProgressBox.classList.add("hidden");
  els.urlProgressFill.style.width = "0%";
  els.btnSubmitUrl.disabled = false;
  els.urlModal.classList.remove("hidden");
  els.urlInput.focus();
}

function closeUrlModal() {
  els.urlModal.classList.add("hidden");
}

async function browseForLocalInput(mode) {
  try {
    const selected = await invoke("browse_local_paths", { mode });
    if (selected && selected.length > 0) {
      const existing = els.localPathsInput.value
        .split("\n")
        .map((s) => s.trim())
        .filter(Boolean);
      const merged = Array.from(new Set([...existing, ...selected]));
      els.localPathsInput.value = merged.join("\n");
    }
  } catch (err) {
    showToast(`${err}`);
  }
}

function wireEvents() {
  els.navButtons.forEach((btn) => {
    btn.addEventListener("click", () => switchView(btn.dataset.view));
  });

  els.filterPills.forEach((pill) => {
    pill.addEventListener("click", () => {
      els.filterPills.forEach((p) => p.classList.remove("active"));
      pill.classList.add("active");
      state.filter = pill.dataset.filter;
      renderLibrary();
    });
  });

  els.searchInput.addEventListener("input", (e) => {
    state.search = e.target.value;
    renderLibrary();
  });

  els.screenSelect.addEventListener("change", (e) => {
    state.selectedScreen = e.target.value;
    els.controlsTargetLabel.textContent =
      state.selectedScreen === "all" ? "Tous les écrans" : `Écran ${state.selectedScreen}`;
    renderControlsAndScreens();
    renderLibrary();
    renderStatus();
  });

  els.ctrlVolume.addEventListener("input", () => {
    els.ctrlVolumeVal.textContent = `${els.ctrlVolume.value}%`;
  });

  els.ctrlSpeed.addEventListener("input", () => {
    els.ctrlSpeedVal.textContent = `${Number(els.ctrlSpeed.value).toFixed(2)}x`;
  });

  document.getElementById("btn-refresh-screens").addEventListener("click", refreshBootstrap);
  document.getElementById("btn-import-files").addEventListener("click", openLocalModal);
  document.getElementById("btn-empty-file").addEventListener("click", openLocalModal);
  document.getElementById("btn-empty-folder").addEventListener("click", () => importViaPicker("folder"));
  document.getElementById("btn-import-folder-settings").addEventListener("click", () => importViaPicker("folder"));

  document.getElementById("btn-browse-local-files").addEventListener("click", () => browseForLocalInput("files"));
  document.getElementById("btn-browse-local-folder").addEventListener("click", () => browseForLocalInput("folder"));
  document.getElementById("btn-close-local-modal").addEventListener("click", closeLocalModal);
  document.getElementById("btn-cancel-local-modal").addEventListener("click", closeLocalModal);

  document.getElementById("btn-close-adapt-modal").addEventListener("click", closeAdaptModal);
  document.getElementById("btn-cancel-adapt-modal").addEventListener("click", closeAdaptModal);

  document.getElementById("btn-open-url-modal").addEventListener("click", openUrlModal);
  document.getElementById("btn-empty-url").addEventListener("click", openUrlModal);
  document.getElementById("btn-close-url-modal").addEventListener("click", closeUrlModal);
  document.getElementById("btn-cancel-url-modal").addEventListener("click", closeUrlModal);

  document.getElementById("btn-install-plugins").addEventListener("click", installPlugins);
  document.getElementById("btn-install-plugins-banner").addEventListener("click", installPlugins);
  els.btnAutoPauseAction.addEventListener("click", async () => {
    const cfg = state.bootstrap?.config;
    if (!cfg) return;
    try {
      state.bootstrap.config = await invoke("update_settings", {
        pausePolicy: {
          ...cfg.pause_policy,
          pause_on_battery: false,
        },
        minimizeToTray: cfg.minimize_to_tray,
        autostart: cfg.autostart,
        startupRestore: cfg.startup_restore,
        downloadQuality: cfg.download_quality,
      });
      await refreshBootstrap();
      showToast("Lecture sur batterie autorisée — reprise en direct");
    } catch (err) {
      showToast(`Erreur mise à jour : ${err}`);
    }
  });
  document.getElementById("btn-restore-now").addEventListener("click", async () => {
    try {
      const count = await invoke("restore_wallpapers_now");
      await refreshBootstrap();
      showToast(`Restauration terminée (${count} écran(s) mis à jour)`);
    } catch (err) {
      showToast(`Erreur restauration : ${err}`);
    }
  });

  els.btnPauseToggle.addEventListener("click", async () => {
    try {
      const nextPaused = !isTargetPaused();
      state.bootstrap.config = await invoke("set_manual_pause", {
        screenTarget: state.selectedScreen,
        paused: nextPaused,
      });
      await refreshBootstrap();
      showToast(nextPaused ? "Fond d'écran mis en pause" : "Lecture reprise");
    } catch (err) {
      showToast(`Erreur lecture/pause : ${err}`);
    }
  });

  document.getElementById("btn-apply-controls").addEventListener("click", async () => {
    try {
      state.bootstrap.config = await invoke("update_live_controls", {
        screenTarget: state.selectedScreen,
        muted: els.ctrlMuted.checked,
        volume: Number(els.ctrlVolume.value) / 100,
        playbackRate: Number(els.ctrlSpeed.value),
        fillMode: els.ctrlFill.value,
        webInteractive: els.ctrlWebInteractive.checked,
      });
      showToast("Réglages de lecture appliqués");
    } catch (err) {
      showToast(`Erreur d'application : ${err}`);
    }
  });

  document.getElementById("btn-save-settings").addEventListener("click", async () => {
    try {
      state.bootstrap.config = await invoke("update_settings", {
        pausePolicy: {
          pause_on_fullscreen: els.setPauseFullscreen.checked,
          pause_on_maximized: els.setPauseMaximized.checked,
          pause_on_battery: els.setPauseBattery.checked,
          pause_on_screen_lock: els.setPauseLock.checked,
        },
        minimizeToTray: els.setMinimizeTray.checked,
        autostart: els.setAutostart.checked,
        startupRestore: els.setStartupRestore.checked,
        downloadQuality: els.setYtdlpQuality.value,
      });
      showToast("Paramètres enregistrés");
    } catch (err) {
      showToast(`Erreur sauvegarde : ${err}`);
    }
  });

  document.getElementById("local-import-form").addEventListener("submit", async (e) => {
    e.preventDefault();
    const rawPaths = els.localPathsInput.value
      .split("\n")
      .map((s) => s.trim())
      .filter(Boolean);
    if (rawPaths.length === 0) return;

    els.localProgressBox.classList.remove("hidden");
    els.localProgressFill.style.width = "15%";
    els.localProgressLabel.textContent = "Importation et analyse des métadonnées...";
    els.btnSubmitLocal.disabled = true;

    try {
      const res = await invoke("import_local_files", {
        paths: rawPaths,
        copyIntoLibrary: els.localCopyLibrary.checked,
      });
      state.bootstrap.library = res.library;

      const adaptMode = els.localAdaptMode.value;
      let finalItems = res.imported;
      if (adaptMode !== "none") {
        const adaptedList = [];
        const onlyIfNeeded = adaptMode === "auto_if_needed";
        const strategy =
          adaptMode === "blur_fill"
            ? "blur_fill"
            : adaptMode === "crop_fill"
              ? "crop_fill"
              : "auto";
        for (const item of res.imported) {
          if (item.kind === "video") {
            const adaptedRes = await invoke("adapt_wallpaper_to_screen", {
              itemId: item.id,
              screenTarget: state.selectedScreen,
              strategy,
              onlyIfNeeded,
              replaceOriginal: false,
            });
            state.bootstrap.library = adaptedRes.library;
            adaptedList.push(adaptedRes.item);
          } else {
            adaptedList.push(item);
          }
        }
        finalItems = adaptedList;
      }

      closeLocalModal();
      renderLibrary();

      if (els.localAutoApply.checked && finalItems.length > 0) {
        await applyItem(finalItems[finalItems.length - 1]);
      } else {
        showToast(`${finalItems.length} média(s) importé(s)`);
      }
    } catch (err) {
      els.localProgressLabel.textContent = `Erreur : ${err}`;
      els.btnSubmitLocal.disabled = false;
    }
  });

  document.getElementById("adapt-form").addEventListener("submit", async (e) => {
    e.preventDefault();
    if (!state.adaptingItemId) return;

    els.adaptProgressBox.classList.remove("hidden");
    els.adaptProgressFill.style.width = "8%";
    els.adaptProgressLabel.textContent = "Démarrage de l'adaptation ffmpeg...";
    els.btnSubmitAdapt.disabled = true;

    try {
      const res = await invoke("adapt_wallpaper_to_screen", {
        itemId: state.adaptingItemId,
        screenTarget: state.selectedScreen,
        strategy: els.adaptStrategy.value,
        onlyIfNeeded: false,
        replaceOriginal: els.adaptReplaceOriginal.checked,
      });
      state.bootstrap.library = res.library;
      const shouldApply = els.adaptApplyAfter.checked;
      closeAdaptModal();
      renderLibrary();
      if (shouldApply) {
        await applyItem(res.item);
      } else {
        showToast(`Vidéo adaptée : ${res.item.title}`);
      }
    } catch (err) {
      els.adaptProgressLabel.textContent = `Erreur : ${err}`;
      els.btnSubmitAdapt.disabled = false;
    }
  });

  document.getElementById("url-import-form").addEventListener("submit", async (e) => {
    e.preventDefault();
    const url = els.urlInput.value.trim();
    const mode = els.urlMode.value;
    if (!url) return;

    els.urlProgressBox.classList.remove("hidden");
    els.urlProgressFill.style.width = "10%";
    els.urlProgressLabel.textContent = "Démarrage de l'import...";
    els.btnSubmitUrl.disabled = true;

    try {
      const item = await invoke("import_url_media", { url, mode });
      closeUrlModal();
      await refreshBootstrap();
      showToast(`Importé : ${item.title}`);
    } catch (err) {
      els.urlProgressLabel.textContent = `Erreur : ${err}`;
      els.btnSubmitUrl.disabled = false;
    }
  });

  if (tauriEvent?.listen) {
    tauriEvent.listen("driftely://import-progress", (event) => {
      const payload = event.payload;
      if (!payload) return;
      if (typeof payload.percent === "number") {
        els.urlProgressFill.style.width = `${payload.percent}%`;
      }
      els.urlProgressLabel.textContent = payload.stage || "";
    });

    tauriEvent.listen("driftely://adapt-progress", (event) => {
      const payload = event.payload;
      if (!payload) return;
      if (typeof payload.percent === "number") {
        els.adaptProgressFill.style.width = `${payload.percent}%`;
        els.localProgressFill.style.width = `${payload.percent}%`;
      }
      els.adaptProgressLabel.textContent = payload.stage || "";
      els.localProgressLabel.textContent = payload.stage || "";
    });

    tauriEvent.listen("driftely://tray-pause", () => {
      refreshBootstrap();
    });
  }

  if (tauriWebview?.getCurrentWebview) {
    tauriWebview.getCurrentWebview().onDragDropEvent(async (event) => {
      const type = event.payload?.type;
      if (type === "enter" || type === "over") {
        els.dropOverlay.classList.remove("hidden");
      } else if (type === "leave") {
        els.dropOverlay.classList.add("hidden");
      } else if (type === "drop") {
        els.dropOverlay.classList.add("hidden");
        const droppedPaths = event.payload?.paths || [];
        if (droppedPaths.length > 0) {
          try {
            const res = await invoke("import_local_files", {
              paths: droppedPaths,
              copyIntoLibrary: true,
            });
            state.bootstrap.library = res.library;
            renderLibrary();
            showToast(`${res.imported.length} élément(s) importé(s)`);
          } catch (err) {
            showToast(`Erreur glisser-déposer : ${err}`);
          }
        }
      }
    });
  }
}

wireEvents();
refreshBootstrap();
setTimeout(refreshBootstrap, 500);
document.addEventListener("visibilitychange", () => {
  if (!document.hidden) {
    refreshBootstrap();
  }
});
