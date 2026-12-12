/*
    SPDX-FileCopyrightText: 2026 Driftely Contributors
    SPDX-License-Identifier: GPL-3.0-or-later
*/

function currentDesktopMatches(window) {
    if (!window.desktops || window.desktops.length === 0) {
        return true;
    }
    return window.desktops.indexOf(workspace.currentDesktop) !== -1;
}

function isRelevantWindow(window) {
    if (!window) {
        return false;
    }
    if (window.minimized || window.desktopWindow || window.dock || window.skipTaskbar) {
        return false;
    }
    if (!window.normalWindow) {
        return false;
    }
    return currentDesktopMatches(window);
}

function collectOutputKeys(output, targetMap) {
    if (!output) {
        targetMap["default"] = true;
        return;
    }
    if (output.name) {
        targetMap[String(output.name)] = true;
    }
    if (output.geometry) {
        const g = output.geometry;
        targetMap[Math.round(g.x) + "," + Math.round(g.y) + "," + Math.round(g.width) + "x" + Math.round(g.height)] = true;
    }
}

function computeScreenStates() {
    const fullscreenScreens = {};
    const maximizedScreens = {};
    const windows = workspace.windowList();

    for (let i = 0; i < windows.length; ++i) {
        const w = windows[i];
        if (!isRelevantWindow(w)) {
            continue;
        }
        if (w.fullScreen) {
            collectOutputKeys(w.output, fullscreenScreens);
        }
        if (w.maximizeMode === 3) {
            collectOutputKeys(w.output, maximizedScreens);
        }
    }

    const payload = JSON.stringify({
        fullscreenScreens: Object.keys(fullscreenScreens),
        maximizedScreens: Object.keys(maximizedScreens)
    });

    try {
        callDBus(
            "org.driftely.Daemon",
            "/Daemon",
            "org.driftely.Daemon",
            "ReportWindowState",
            payload
        );
    } catch (_err) {
        // Daemon may not be running yet; ignore silently.
    }
}

function attachWindow(window) {
    if (!window) {
        return;
    }
    if (window.fullScreenChanged) {
        window.fullScreenChanged.connect(computeScreenStates);
    }
    if (window.maximizedChanged) {
        window.maximizedChanged.connect(computeScreenStates);
    }
    if (window.minimizedChanged) {
        window.minimizedChanged.connect(computeScreenStates);
    }
    if (window.outputChanged) {
        window.outputChanged.connect(computeScreenStates);
    }
    if (window.desktopsChanged) {
        window.desktopsChanged.connect(computeScreenStates);
    }
}

workspace.windowAdded.connect((window) => {
    attachWindow(window);
    computeScreenStates();
});
workspace.windowRemoved.connect(computeScreenStates);
workspace.currentDesktopChanged.connect(computeScreenStates);
workspace.windowActivated.connect(computeScreenStates);

workspace.windowList().forEach(attachWindow);
computeScreenStates();
