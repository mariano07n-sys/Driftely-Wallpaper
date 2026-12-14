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
  nowPlayingDock: document.getElementById("now-playing-dock"),
  dockThumb: document.getElementById("dock-thumb"),
  dockThumbEmpty: document.getElementById("dock-thumb-empty"),
  dockActiveBadge: document.getElementById("dock-active-badge"),
  dockTitle: document.getElementById("dock-title"),
  dockMeta: document.getElementById("dock-meta"),
  grid: document.getElementById("wallpaper-grid"),
  libraryCount: document.getElementById("library-count"),
  libraryEmpty: document.getElementById("library-empty"),
  libraryNoResults: document.getElementById("library-no-results"),
  searchInput: document.getElementById("search-input"),
  filterPills: document.querySelectorAll(".pill"),
  ctrlFill: document.getElementById("ctrl-fill"),
  ctrlMuted: document.getElementById("ctrl-muted"),
  ctrlVolume: document.getElementById("ctrl-volume"),
  ctrlVolumeVal: document.getElementById("ctrl-volume-val"),
  ctrlSpeed: document.getElementById("ctrl-speed"),
  ctrlSpeedVal: document.getElementById("ctrl-speed-val"),
  ctrlWebInteractive: document.getElementById("ctrl-web-interactive"),
  screensList: document.getElementById("screens-list"),
  diagnosticsList: document.getElementById("diagnostics-list"),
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

function syncRangeProgress(input) {
  if (!input) return;
  const min = Number(input.min || 0);
  const max = Number(input.max || 100);
  const val = Number(input.value || 0);
  const pct = max > min ? ((val - min) / (max - min)) * 100 : 0;
  input.style.setProperty("--range-pct", `${Math.max(0, Math.min(100, pct))}%`);
}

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

function resolveItemThumb(item) {
  if (!item) return "";
  if (item.thumbnail_path) return toAssetSrc(item.thumbnail_path);
  if (item.kind === "image") return toAssetSrc(item.source);
  return "";
}

function switchView(viewName) {
  els.navButtons.forEach((btn) => {
    btn.classList.toggle("active", btn.dataset.view === viewName);
  });
  els.views.forEach((view) => {
    view.classList.toggle("active", view.id === `view-${viewName}`);
  });
}

function renderNowPlayingDock() {
  const items = state.bootstrap?.library?.items || [];
  const active = activeAssignmentForTarget();
  const activeItem = active?.wallpaper_id
    ? items.find((i) => i.id === active.wallpaper_id) || null
    : null;
  const targetLabel =
    state.selectedScreen === "all" ? "Tous les écrans" : `Écran ${state.selectedScreen}`;

  if (!active || !active.source) {
    els.dockThumb.classList.add("hidden");
    els.dockThumb.removeAttribute("src");
    els.dockThumbEmpty.classList.remove("hidden");
    els.dockActiveBadge.classList.add("hidden");
    els.dockTitle.textContent = "Aucun fond actif";
    els.dockMeta.textContent = `${targetLabel} • En attente`;
    return;
  }

  const thumbSrc = resolveItemThumb(activeItem);
  if (thumbSrc) {
    els.dockThumb.src = thumbSrc;
    els.dockThumb.classList.remove("hidden");
    els.dockThumbEmpty.classList.add("hidden");
  } else {
    els.dockThumb.classList.add("hidden");
    els.dockThumb.removeAttribute("src");
    els.dockThumbEmpty.classList.remove("hidden");
  }

  els.dockActiveBadge.classList.remove("hidden");
  els.dockTitle.textContent = activeItem?.title || active.source.split("/").pop() || "Fond actif";
  els.dockMeta.textContent = `${targetLabel} • Actif`;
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
  if (d?.startup_restored) {
    els.daemonStatusPill.textContent = "Lecture continue active";
    els.daemonStatusPill.className = "status-pill ok";
  } else {
    els.daemonStatusPill.textContent = "Initialisation Plasma...";
    els.daemonStatusPill.className = "status-pill muted";
  }

  renderNowPlayingDock();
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

  if (els.libraryCount) {
    els.libraryCount.textContent = `${items.length} ${items.length > 1 ? "fonds" : "fond"}`;
  }

  els.grid.innerHTML = "";
  els.libraryEmpty.classList.toggle("hidden", items.length > 0);
  els.libraryNoResults.classList.toggle("hidden", !(items.length > 0 && filtered.length === 0));

  for (const item of filtered) {
    const isActive = item.id === activeId;
    const card = document.createElement("article");
    card.className = `card glass-surface${isActive ? " active-card" : ""}`;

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
          ? "Interactif • Web"
          : "Média";
    const dur = formatDuration(item.duration_secs) || (item.kind === "web" ? "∞" : "");
    const compat = computeFormatCompatibility(item, screenFmt);
    const thumbSrc = resolveItemThumb(item);

    card.innerHTML = `
      <div class="card-thumb">
        ${
          thumbSrc
            ? `<img src="${escapeHtml(thumbSrc)}" alt="" loading="lazy" />`
            : `<div class="thumb-placeholder">${escapeHtml(kindLabel)}</div>`
        }
        <span class="badge">${escapeHtml(kindLabel)}</span>
        ${isActive ? `<span class="active-badge">Actif</span>` : ""}
        <div class="card-thumb-overlay" aria-hidden="true">
          <span class="thumb-play-pill">
            <svg width="16" height="16" viewBox="0 0 24 24" fill="currentColor">
              <polygon points="7 5 19 12 7 19 7 5" />
            </svg>
          </span>
        </div>
      </div>
      <div class="card-body">
        <div class="card-title" title="${escapeHtml(item.title)}">${escapeHtml(item.title)}</div>
        <div class="card-meta">
          <span>${escapeHtml(res)}</span>
          <span>${escapeHtml(dur)}</span>
        </div>
        <div class="format-pill ${compat.cls}">${escapeHtml(compat.text)}</div>
        <div class="card-actions">
          <button class="btn btn-primary btn-apply" type="button">Appliquer</button>
          ${
            item.kind === "video"
              ? `<button class="btn btn-glass btn-adapt" title="Adapter la vidéo au format de l'écran" type="button">Adapter</button>`
              : ""
          }
          <button class="btn btn-danger btn-icon-only btn-remove" title="Supprimer de la bibliothèque" aria-label="Supprimer" type="button">
            <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
              <polyline points="3 6 5 6 21 6" />
              <path d="M19 6l-1 14a2 2 0 0 1-2 2H8a2 2 0 0 1-2-2L5 6" />
              <path d="M10 11v6M14 11v6" />
              <path d="M9 6V4a1 1 0 0 1 1-1h4a1 1 0 0 1 1 1v2" />
            </svg>
          </button>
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
  syncRangeProgress(els.ctrlVolume);

  const spd = Number(a?.playback_rate ?? 1.0);
  els.ctrlSpeed.value = String(spd);
  els.ctrlSpeedVal.textContent = `${spd.toFixed(2)}x`;
  syncRangeProgress(els.ctrlSpeed);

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
      <span class="tag ${isDriftely ? "ok" : "bad"}">${isDriftely ? "Actif" : "Autre plugin"}</span>
    `;
    els.screensList.appendChild(div);
  }
}

function renderSettingsAndDiagnostics() {
  const cfg = state.bootstrap?.config;
  if (cfg) {
    els.setMinimizeTray.checked = cfg.minimize_to_tray;
    els.setAutostart.checked = cfg.autostart;
    els.setStartupRestore.checked = cfg.startup_restore;
    els.setYtdlpQuality.value = cfg.download_quality || "";
  }

  const tools = state.bootstrap?.tools || {};
  const checks = [
    ["Plugin KDE Plasma (org.driftely.wallpaper)", state.bootstrap?.plugin_installed],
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
    renderNowPlayingDock();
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
    showToast("Plugin Plasma 6 installé");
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

function closeAllModals() {
  closeLocalModal();
  closeAdaptModal();
  closeUrlModal();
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

  if (els.nowPlayingDock) {
    els.nowPlayingDock.addEventListener("click", () => switchView("screens"));
  }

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

  document.getElementById("btn-reset-filters").addEventListener("click", () => {
    state.filter = "all";
    state.search = "";
    els.searchInput.value = "";
    els.filterPills.forEach((p) => p.classList.toggle("active", p.dataset.filter === "all"));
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
    syncRangeProgress(els.ctrlVolume);
  });

  els.ctrlSpeed.addEventListener("input", () => {
    els.ctrlSpeedVal.textContent = `${Number(els.ctrlSpeed.value).toFixed(2)}x`;
    syncRangeProgress(els.ctrlSpeed);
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

  [els.localModal, els.adaptModal, els.urlModal].forEach((backdrop) => {
    backdrop.addEventListener("click", (e) => {
      if (e.target === backdrop) {
        closeAllModals();
      }
    });
  });

  document.addEventListener("keydown", (e) => {
    if (e.key === "Escape") {
      closeAllModals();
    }
  });

  document.getElementById("btn-install-plugins").addEventListener("click", installPlugins);
  document.getElementById("btn-install-plugins-banner").addEventListener("click", installPlugins);
  document.getElementById("btn-restore-now").addEventListener("click", async () => {
    try {
      const count = await invoke("restore_wallpapers_now");
      await refreshBootstrap();
      showToast(`Restauration terminée (${count} écran(s) mis à jour)`);
    } catch (err) {
      showToast(`Erreur restauration : ${err}`);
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
syncRangeProgress(els.ctrlVolume);
syncRangeProgress(els.ctrlSpeed);
refreshBootstrap();
setTimeout(refreshBootstrap, 500);
document.addEventListener("visibilitychange", () => {
  if (!document.hidden) {
    refreshBootstrap();
  }
});
