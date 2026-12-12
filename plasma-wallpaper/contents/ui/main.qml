/*
    SPDX-FileCopyrightText: 2026 Driftely Contributors
    SPDX-License-Identifier: GPL-3.0-or-later
*/

import QtQuick
import org.kde.plasma.core as PlasmaCore
import org.kde.plasma.plasmoid

WallpaperItem {
    id: root

    readonly property string mediaType: root.configuration.WallpaperType || "video"
    readonly property string mediaSource: root.configuration.MediaSource || ""
    readonly property bool hasMedia: mediaSource.length > 0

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
        root.configuration.WallpaperType = detectTypeFromUrl(strUrl);
        root.configuration.MediaSource = strUrl;
        root.configuration.Paused = false;
        root.configuration.writeConfig();
    }

    contextualActions: [
        PlasmaCore.Action {
            text: root.configuration.Paused ? "Reprendre le fond d'écran" : "Mettre en pause le fond d'écran"
            icon.name: root.configuration.Paused ? "media-playback-start" : "media-playback-pause"
            visible: root.hasMedia
            onTriggered: {
                root.configuration.Paused = !root.configuration.Paused;
                root.configuration.writeConfig();
            }
        },
        PlasmaCore.Action {
            text: root.configuration.Muted ? "Activer le son du fond d'écran" : "Couper le son du fond d'écran"
            icon.name: root.configuration.Muted ? "audio-volume-high" : "audio-volume-muted"
            visible: root.hasMedia
            onTriggered: {
                root.configuration.Muted = !root.configuration.Muted;
                root.configuration.writeConfig();
            }
        }
    ]

    Component.onCompleted: {
        root.loading = false;
    }

    Rectangle {
        anchors.fill: parent
        color: root.configuration.BackgroundColor || "#0b0f17"
    }

    Loader {
        id: mediaLoader
        anchors.fill: parent
        active: root.hasMedia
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
            item.paused = Boolean(root.configuration.Paused);
            item.muted = Boolean(root.configuration.Muted);

            if (root.mediaType === "video") {
                item.volume = Number(root.configuration.Volume);
                item.playbackRate = Number(root.configuration.PlaybackRate);
                item.loopEnabled = Boolean(root.configuration.Loop);
                item.fillMode = Number(root.configuration.FillMode);
            } else if (root.mediaType === "web") {
                item.interactive = Boolean(root.configuration.WebInteractive);
            }
        }
    }

    Connections {
        target: root.configuration
        function onWallpaperTypeChanged() { mediaLoader.syncLayerProperties(); }
        function onMediaSourceChanged() { mediaLoader.syncLayerProperties(); }
        function onPausedChanged() { mediaLoader.syncLayerProperties(); }
        function onMutedChanged() { mediaLoader.syncLayerProperties(); }
        function onVolumeChanged() { mediaLoader.syncLayerProperties(); }
        function onPlaybackRateChanged() { mediaLoader.syncLayerProperties(); }
        function onLoopChanged() { mediaLoader.syncLayerProperties(); }
        function onFillModeChanged() { mediaLoader.syncLayerProperties(); }
        function onWebInteractiveChanged() { mediaLoader.syncLayerProperties(); }
    }

    Item {
        id: imageLayer
        anchors.fill: parent
        visible: root.hasMedia && root.mediaType === "image"

        readonly property int configuredFillMode: Number(root.configuration.FillMode)
        readonly property int effectiveImageFillMode: {
            if (configuredFillMode !== 4) {
                return configuredFillMode;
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
