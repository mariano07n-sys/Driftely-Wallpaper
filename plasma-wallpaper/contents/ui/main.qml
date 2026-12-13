/*
    SPDX-FileCopyrightText: 2026 Driftely Contributors
    SPDX-License-Identifier: GPL-3.0-or-later
*/

import QtQuick
import QtQuick.Window
import QtCore
import Qt.labs.folderlistmodel
import org.kde.plasma.core as PlasmaCore
import org.kde.plasma.plasmoid

WallpaperItem {
    id: root

    property var liveEntry: null
    property string lastLiveSeq: ""
    property string lastHandledSig: ""
    property real bootEpochMs: Date.now()
    property var execSourceInstance: null

    readonly property string dataBaseUrl: StandardPaths.writableLocation(StandardPaths.GenericDataLocation).toString().replace(/\/+$/, "")
    readonly property string liveDirUrl: dataBaseUrl + "/driftely/live"
    readonly property string liveDirFsPath: liveDirUrl.replace(/^file:\/\//, "")
    readonly property int containmentScreen: (typeof root.containment !== "undefined" && root.containment && root.containment.screen !== undefined) ? Number(root.containment.screen) : -1

    readonly property string mediaType: root.liveEntry
        ? String(root.liveEntry.wallpaper_type || "video")
        : String(root.configuration.WallpaperType || "video")
    readonly property string mediaSource: root.liveEntry
        ? String(root.liveEntry.media_source || "")
        : String(root.configuration.MediaSource || "")
    readonly property bool hasMedia: mediaSource.length > 0
    readonly property int fillModeValue: root.liveEntry
        ? Number(root.liveEntry.fill_mode !== undefined ? root.liveEntry.fill_mode : 4)
        : (root.configuration.FillMode !== undefined ? Number(root.configuration.FillMode) : 4)
    readonly property real volumeValue: root.liveEntry
        ? Number(root.liveEntry.volume !== undefined ? root.liveEntry.volume : 0.0)
        : (root.configuration.Volume !== undefined ? Number(root.configuration.Volume) : 0.0)
    readonly property bool mutedValue: root.liveEntry
        ? Boolean(root.liveEntry.muted)
        : (root.configuration.Muted !== undefined ? Boolean(root.configuration.Muted) : true)
    readonly property real playbackRateValue: root.liveEntry
        ? Number(root.liveEntry.playback_rate !== undefined ? root.liveEntry.playback_rate : 1.0)
        : (root.configuration.PlaybackRate !== undefined ? Number(root.configuration.PlaybackRate) : 1.0)
    readonly property bool loopValue: root.liveEntry
        ? Boolean(root.liveEntry.loop_enabled)
        : (root.configuration.Loop !== undefined ? Boolean(root.configuration.Loop) : true)
    readonly property bool pausedValue: root.liveEntry
        ? Boolean(root.liveEntry.paused)
        : Boolean(root.configuration.Paused)
    readonly property bool webInteractiveValue: root.liveEntry
        ? Boolean(root.liveEntry.web_interactive)
        : Boolean(root.configuration.WebInteractive)

    function shellQuote(raw) {
        return "'" + String(raw).replace(/'/g, "'\\''") + "'";
    }

    function currentGeometryKey() {
        try {
            if (typeof root.screenGeometry !== "undefined" && root.screenGeometry) {
                return Math.round(root.screenGeometry.x) + "," + Math.round(root.screenGeometry.y) + "," + Math.round(root.screenGeometry.width) + "x" + Math.round(root.screenGeometry.height);
            }
            if (root.Screen) {
                return Math.round(root.Screen.virtualX) + "," + Math.round(root.Screen.virtualY) + "," + Math.round(root.width) + "x" + Math.round(root.height);
            }
        } catch (_e) {}
        return "";
    }

    function pickLiveEntry(payload) {
        if (!payload || !payload.screens) return null;
        if (root.containmentScreen >= 0 && payload.screens[String(root.containmentScreen)]) {
            return payload.screens[String(root.containmentScreen)];
        }
        const geo = currentGeometryKey();
        if (geo && payload.geometry && payload.geometry[geo]) {
            return payload.geometry[geo];
        }
        const sizeKey = Math.round(root.width) + "x" + Math.round(root.height);
        if (payload.by_size && payload.by_size[sizeKey]) {
            return payload.by_size[sizeKey];
        }
        const keys = Object.keys(payload.screens);
        if (keys.length >= 1) {
            return payload.screens[keys[0]];
        }
        return null;
    }

    function applyLiveJsonText(rawText) {
        if (!rawText || rawText.trim().length === 0) {
            return;
        }
        try {
            const parsed = JSON.parse(rawText);
            const seq = String(parsed.seq || "");
            if (seq.length > 0 && seq === root.lastLiveSeq) {
                return;
            }
            const seqMs = Number(seq.split("-")[0]) || 0;
            root.lastLiveSeq = seq;
            if (seqMs > 0 && seqMs + 1500 < root.bootEpochMs) {
                return;
            }
            const entry = pickLiveEntry(parsed);
            if (entry) {
                root.liveEntry = entry;
                mediaLoader.syncLayerProperties();
            }
        } catch (_err) {
        }
    }

    function ensureExecSource() {
        if (execSourceInstance) return execSourceInstance;
        try {
            const code = `
                import QtQuick
                import org.kde.plasma.plasma5support as P5Support
                P5Support.DataSource {
                    engine: "executable"
                    connectedSources: []
                    property var handler: null
                    onNewData: (sourceName, data) => {
                        disconnectSource(sourceName);
                        if (handler) {
                            handler(sourceName, data["stdout"] || "");
                        }
                    }
                }
            `;
            execSourceInstance = Qt.createQmlObject(code, root, "DriftelyLiveExecSource");
            execSourceInstance.handler = (_sourceName, stdout) => {
                root.applyLiveJsonText(stdout);
            };
        } catch (_err) {
            execSourceInstance = null;
        }
        return execSourceInstance;
    }

    function readLiveState(tag) {
        const ds = ensureExecSource();
        if (ds) {
            const cmd = "cat " + shellQuote(root.liveDirFsPath + "/state.json") + " 2>/dev/null # " + tag;
            ds.connectSource(cmd);
            return;
        }

        try {
            const xhr = new XMLHttpRequest();
            xhr.open("GET", root.liveDirUrl + "/state.json", false);
            xhr.send();
            if (xhr.responseText && xhr.responseText.trim().length > 0) {
                root.applyLiveJsonText(xhr.responseText);
            }
        } catch (_err) {
        }
    }

    function handleLiveFolderChange() {
        if (liveFolderModel.count <= 0) {
            return;
        }
        let newestSig = "";
        for (let i = 0; i < liveFolderModel.count; ++i) {
            const candidate = String(liveFolderModel.get(i, "fileName") || "");
            if (candidate > newestSig) {
                newestSig = candidate;
            }
        }
        if (!newestSig || newestSig === root.lastHandledSig) {
            return;
        }
        root.lastHandledSig = newestSig;
        readLiveState(newestSig);
    }

    function detectTypeFromUrl(rawUrl) {
        const lower = rawUrl.toString().toLowerCase();
        if (lower.endsWith(".html") || lower.endsWith(".htm")) {
            return "web";
        }
        if (lower.endsWith(".png") || lower.endsWith(".jpg") || lower.endsWith(".jpeg") || lower.endsWith(".webp")) {
            return "image";
        }
        return "video";
    }

    onOpenUrlRequested: (url) => {
        const strUrl = url.toString();
        if (strUrl.length === 0) {
            return;
        }
        root.liveEntry = null;
        root.configuration.WallpaperType = detectTypeFromUrl(strUrl);
        root.configuration.MediaSource = strUrl;
        root.configuration.Paused = false;
        root.configuration.writeConfig();
    }

    contextualActions: [
        PlasmaCore.Action {
            text: root.pausedValue ? "Reprendre le fond d'écran" : "Mettre en pause le fond d'écran"
            icon.name: root.pausedValue ? "media-playback-start" : "media-playback-pause"
            visible: root.hasMedia
            onTriggered: {
                root.liveEntry = null;
                root.configuration.Paused = !root.pausedValue;
                root.configuration.writeConfig();
            }
        },
        PlasmaCore.Action {
            text: root.mutedValue ? "Activer le son du fond d'écran" : "Couper le son du fond d'écran"
            icon.name: root.mutedValue ? "audio-volume-high" : "audio-volume-muted"
            visible: root.hasMedia
            onTriggered: {
                root.liveEntry = null;
                root.configuration.Muted = !root.mutedValue;
                root.configuration.writeConfig();
            }
        }
    ]

    FolderListModel {
        id: liveFolderModel
        folder: root.liveDirUrl
        nameFilters: ["rev-*.sig"]
        showDirs: false
        showFiles: true
        sortField: FolderListModel.Time
        sortReversed: false
        onCountChanged: root.handleLiveFolderChange()
        onRowsInserted: root.handleLiveFolderChange()
        onStatusChanged: {
            if (status === FolderListModel.Ready) {
                root.handleLiveFolderChange();
            }
        }
    }

    Timer {
        id: liveWatcherInitTimer
        interval: 2000
        repeat: true
        running: liveFolderModel.status !== FolderListModel.Ready
        onTriggered: {
            liveFolderModel.folder = "";
            liveFolderModel.folder = root.liveDirUrl;
        }
    }

    Component.onCompleted: {
        root.loading = false;
        root.bootEpochMs = Date.now();
        readLiveState("boot");
    }

    Component.onDestruction: {
        if (execSourceInstance) {
            execSourceInstance.destroy();
            execSourceInstance = null;
        }
    }

    Rectangle {
        anchors.fill: parent
        color: root.configuration.BackgroundColor || "#0b0f17"
    }

    Loader {
        id: mediaLoader
        anchors.fill: parent
        active: root.hasMedia && root.mediaType !== "image"
        source: {
            if (!root.hasMedia) {
                return "";
            }
            if (root.mediaType === "web") {
                return "WebLayer.qml";
            }
            if (root.mediaType === "image") {
                return "";
            }
            return "VideoLayer.qml";
        }

        onLoaded: syncLayerProperties()
        onStatusChanged: {
            if (status === Loader.Ready) {
                syncLayerProperties();
            }
        }

        function syncLayerProperties() {
            if (!item) {
                return;
            }
            item.source = root.mediaSource;
            item.paused = root.pausedValue;
            item.muted = root.mutedValue;

            if (root.mediaType === "video") {
                item.volume = root.volumeValue;
                item.playbackRate = root.playbackRateValue;
                item.loopEnabled = root.loopValue;
                item.fillMode = root.fillModeValue;
            } else if (root.mediaType === "web") {
                item.interactive = root.webInteractiveValue;
            }
        }
    }

    Binding {
        target: mediaLoader.item
        property: "source"
        value: root.mediaSource
        when: mediaLoader.status === Loader.Ready && mediaLoader.item !== null
    }
    Binding {
        target: mediaLoader.item
        property: "paused"
        value: root.pausedValue
        when: mediaLoader.status === Loader.Ready && mediaLoader.item !== null
    }
    Binding {
        target: mediaLoader.item
        property: "muted"
        value: root.mutedValue
        when: mediaLoader.status === Loader.Ready && mediaLoader.item !== null
    }
    Binding {
        target: mediaLoader.item
        property: "volume"
        value: root.volumeValue
        when: mediaLoader.status === Loader.Ready && mediaLoader.item !== null && root.mediaType === "video"
    }
    Binding {
        target: mediaLoader.item
        property: "playbackRate"
        value: root.playbackRateValue
        when: mediaLoader.status === Loader.Ready && mediaLoader.item !== null && root.mediaType === "video"
    }
    Binding {
        target: mediaLoader.item
        property: "loopEnabled"
        value: root.loopValue
        when: mediaLoader.status === Loader.Ready && mediaLoader.item !== null && root.mediaType === "video"
    }
    Binding {
        target: mediaLoader.item
        property: "fillMode"
        value: root.fillModeValue
        when: mediaLoader.status === Loader.Ready && mediaLoader.item !== null && root.mediaType === "video"
    }
    Binding {
        target: mediaLoader.item
        property: "interactive"
        value: root.webInteractiveValue
        when: mediaLoader.status === Loader.Ready && mediaLoader.item !== null && root.mediaType === "web"
    }

    onMediaTypeChanged: mediaLoader.syncLayerProperties()
    onMediaSourceChanged: mediaLoader.syncLayerProperties()
    onPausedValueChanged: mediaLoader.syncLayerProperties()
    onMutedValueChanged: mediaLoader.syncLayerProperties()
    onVolumeValueChanged: mediaLoader.syncLayerProperties()
    onPlaybackRateValueChanged: mediaLoader.syncLayerProperties()
    onLoopValueChanged: mediaLoader.syncLayerProperties()
    onFillModeValueChanged: mediaLoader.syncLayerProperties()
    onWebInteractiveValueChanged: mediaLoader.syncLayerProperties()

    Connections {
        target: root.configuration
        function onValueChanged(key, value) {
            root.liveEntry = null;
            mediaLoader.syncLayerProperties();
        }
    }

    Item {
        id: imageLayer
        anchors.fill: parent
        visible: root.hasMedia && root.mediaType === "image"

        readonly property int effectiveImageFillMode: {
            if (root.fillModeValue !== 4) {
                return root.fillModeValue;
            }
            if (fgImage.implicitWidth <= 0 || fgImage.implicitHeight <= 0 || root.width <= 0 || root.height <= 0) {
                return 2;
            }
            const imgRatio = fgImage.implicitWidth / fgImage.implicitHeight;
            const screenRatio = root.width / root.height;
            const ratioMismatch = Math.max(imgRatio / screenRatio, screenRatio / imgRatio);
            return ratioMismatch <= 1.25 ? 2 : 3;
        }

        Image {
            id: bgImage
            anchors.fill: parent
            visible: imageLayer.effectiveImageFillMode === 3
            source: (imageLayer.visible && imageLayer.effectiveImageFillMode === 3) ? root.mediaSource : ""
            asynchronous: true
            fillMode: Image.PreserveAspectCrop

            Rectangle {
                anchors.fill: parent
                color: "#990b0f17"
            }
        }

        Image {
            id: fgImage
            anchors.fill: parent
            source: imageLayer.visible ? root.mediaSource : ""
            asynchronous: true
            fillMode: {
                if (imageLayer.effectiveImageFillMode === 0) return Image.Stretch;
                if (imageLayer.effectiveImageFillMode === 1 || imageLayer.effectiveImageFillMode === 3) return Image.PreserveAspectFit;
                return Image.PreserveAspectCrop;
            }
        }
    }

    Column {
        anchors.centerIn: parent
        spacing: 10
        visible: !root.hasMedia

        Text {
            anchors.horizontalCenter: parent.horizontalCenter
            text: "Driftely Wallpaper"
            color: "#e2e8f0"
            font.pixelSize: 28
            font.weight: Font.DemiBold
        }

        Text {
            anchors.horizontalCenter: parent.horizontalCenter
            text: "Sélectionnez une vidéo ou un fond animé depuis l'application Driftely\nou déposez un fichier directement sur le bureau."
            color: "#94a3b8"
            font.pixelSize: 14
            horizontalAlignment: Text.AlignHCenter
        }
    }
}
