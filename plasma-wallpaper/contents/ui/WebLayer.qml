/*
    SPDX-FileCopyrightText: 2026 Driftely Contributors
    SPDX-License-Identifier: GPL-3.0-or-later
*/

import QtQuick

Item {
    id: root

    property string source: ""
    property bool paused: false
    property bool muted: true
    property bool interactive: false
    property var webViewInstance: null
    property string loadError: ""

    function resolvedUrl(raw) {
        if (!raw || raw.length === 0) {
            return "";
        }
        if (raw.startsWith("file://") || raw.startsWith("http://") || raw.startsWith("https://")) {
            return raw;
        }
        return "file://" + raw;
    }

    function ensureWebView() {
        const target = resolvedUrl(root.source);
        if (target.length === 0) {
            return;
        }
        if (webViewInstance) {
            if (webViewInstance.url.toString() !== target) {
                webViewInstance.url = target;
            }
            syncState();
            return;
        }

        try {
            const qmlCode = `
                import QtQuick
                import QtWebEngine
                WebEngineView {
                    anchors.fill: parent
                    backgroundColor: "transparent"
                    settings.playbackRequiresUserGesture: false
                    settings.localContentCanAccessFileUrls: true
                    settings.localContentCanAccessRemoteUrls: true
                }
            `;
            webViewInstance = Qt.createQmlObject(qmlCode, webHost, "DriftelyWebEngineView");
            webViewInstance.url = target;
            loadError = "";
            syncState();
        } catch (err) {
            loadError = "QtWebEngine indisponible dans plasmashell (" + err + "). Vérifiez l'installation de qml6-module-qtwebengine.";
            webViewInstance = null;
        }
    }

    function syncState() {
        if (!webViewInstance) {
            return;
        }
        if (webViewInstance.audioMuted !== undefined) {
            webViewInstance.audioMuted = root.muted;
        }
        if (webViewInstance.lifecycleState !== undefined && typeof WebEngineView !== "undefined") {
            webViewInstance.lifecycleState = root.paused
                ? WebEngineView.LifecycleState.Frozen
                : WebEngineView.LifecycleState.Active;
        }
    }

    onSourceChanged: ensureWebView()
    onPausedChanged: syncState()
    onMutedChanged: syncState()

    Component.onCompleted: ensureWebView()

    Component.onDestruction: {
        if (webViewInstance) {
            webViewInstance.destroy();
            webViewInstance = null;
        }
    }

    Item {
        id: webHost
        anchors.fill: parent
        enabled: root.interactive
    }

    MouseArea {
        anchors.fill: parent
        visible: !root.interactive
        acceptedButtons: Qt.NoButton
        hoverEnabled: false
    }

    Rectangle {
        visible: root.loadError.length > 0
        anchors.centerIn: parent
        width: Math.min(parent.width * 0.72, 560)
        height: webErrText.implicitHeight + 36
        radius: 10
        color: "#d9111827"
        border.color: "#f59e0b"
        border.width: 1

        Text {
            id: webErrText
            anchors.centerIn: parent
            width: parent.width - 32
            wrapMode: Text.WordWrap
            horizontalAlignment: Text.AlignHCenter
            color: "#f9fafb"
            font.pixelSize: 14
            text: root.loadError
        }
    }
}
