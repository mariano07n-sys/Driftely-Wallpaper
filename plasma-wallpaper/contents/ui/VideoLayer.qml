/*
    SPDX-FileCopyrightText: 2026 Driftely Contributors
    SPDX-License-Identifier: GPL-3.0-or-later
*/

import QtQuick
import QtMultimedia

Item {
    id: root

    property string source: ""
    property bool paused: false
    property bool muted: true
    property real volume: 0.0
    property real playbackRate: 1.0
    property bool loopEnabled: true
    property int fillMode: 4
    property string errorMessage: ""
    property bool needsPreviewFrame: false

    readonly property real nativeWidth: videoOut.sourceRect.width
    readonly property real nativeHeight: videoOut.sourceRect.height
    readonly property bool hasDimensions: nativeWidth > 0 && nativeHeight > 0 && root.width > 0 && root.height > 0

    readonly property int effectiveFillMode: {
        if (root.fillMode !== 4) {
            return root.fillMode;
        }
        if (!root.hasDimensions) {
            return 2;
        }
        const videoRatio = root.nativeWidth / root.nativeHeight;
        const screenRatio = root.width / root.height;
        const ratioMismatch = Math.max(videoRatio / screenRatio, screenRatio / videoRatio);
        return ratioMismatch <= 1.25 ? 2 : 3;
    }

    readonly property bool showBlurBackdrop: root.effectiveFillMode === 3
        && videoOut.contentRect.width > 1
        && videoOut.contentRect.height > 1
        && root.width > 1
        && root.height > 1

    function resolvedSourceUrl(raw) {
        if (!raw || raw.length === 0) {
            return "";
        }
        if (raw.startsWith("file://") || raw.startsWith("http://") || raw.startsWith("https://") || raw.startsWith("qrc:/")) {
            return raw;
        }
        return "file://" + raw;
    }

    function syncPlayback() {
        const targetUrl = resolvedSourceUrl(root.source);
        if (targetUrl.length === 0) {
            player.stop();
            return;
        }
        if (root.paused && !root.needsPreviewFrame) {
            if (player.playbackState === MediaPlayer.PlayingState) {
                player.pause();
            }
        } else {
            if (player.playbackState !== MediaPlayer.PlayingState) {
                player.play();
            }
        }
    }

    onSourceChanged: {
        errorMessage = "";
        const targetUrl = resolvedSourceUrl(source);
        player.stop();
        if (targetUrl.length === 0) {
            needsPreviewFrame = false;
            player.source = "";
        } else {
            needsPreviewFrame = root.paused;
            player.source = targetUrl;
            syncPlayback();
        }
    }

    onPausedChanged: {
        if (!root.paused) {
            needsPreviewFrame = false;
        }
        syncPlayback();
    }

    Component.onCompleted: {
        const targetUrl = resolvedSourceUrl(root.source);
        if (targetUrl.length > 0) {
            needsPreviewFrame = root.paused;
            player.source = targetUrl;
            syncPlayback();
        }
    }

    Component.onDestruction: {
        player.stop();
    }

    AudioOutput {
        id: audioOut
        muted: root.muted || (root.paused && root.needsPreviewFrame)
        volume: Math.max(0.0, Math.min(1.0, root.volume))
    }

    MediaPlayer {
        id: player
        audioOutput: audioOut
        videoOutput: videoOut
        autoPlay: !root.paused || root.needsPreviewFrame
        loops: root.loopEnabled ? MediaPlayer.Infinite : 1
        playbackRate: Math.max(0.25, Math.min(4.0, root.playbackRate))

        onErrorOccurred: (error, errorString) => {
            root.needsPreviewFrame = false;
            root.errorMessage = errorString || "Erreur de lecture vidéo";
        }

        onMediaStatusChanged: {
            if (mediaStatus === MediaPlayer.LoadedMedia || mediaStatus === MediaPlayer.BufferedMedia) {
                root.errorMessage = "";
                root.syncPlayback();
            } else if (mediaStatus === MediaPlayer.EndOfMedia && root.loopEnabled && !root.paused) {
                player.position = 0;
                player.play();
            }
        }

        onPositionChanged: {
            if (root.paused && root.needsPreviewFrame && player.position > 0) {
                root.needsPreviewFrame = false;
                player.pause();
            }
        }
    }

    Connections {
        target: videoOut
        function onSourceRectChanged() {
            if (root.paused && root.needsPreviewFrame && videoOut.sourceRect.width > 0) {
                root.needsPreviewFrame = false;
                player.pause();
            }
        }
    }

    Item {
        id: backdropContainer
        anchors.fill: parent
        clip: true
        visible: root.showBlurBackdrop
        z: 0

        ShaderEffectSource {
            id: backdropSource
            anchors.centerIn: parent
            live: root.showBlurBackdrop
            hideSource: false
            sourceItem: root.showBlurBackdrop ? videoOut : null
            sourceRect: videoOut.contentRect

            readonly property real cw: Math.max(1, videoOut.contentRect.width)
            readonly property real ch: Math.max(1, videoOut.contentRect.height)
            readonly property real coverScale: Math.max(backdropContainer.width / cw, backdropContainer.height / ch) * 1.06

            width: cw * coverScale
            height: ch * coverScale
        }

        Item {
            id: backdropEffectHost
            anchors.fill: backdropSource
            property var effectItem: null
            property bool effectAvailable: false

            Component.onCompleted: {
                try {
                    const qmlCode = `
                        import QtQuick
                        import QtQuick.Effects
                        MultiEffect {
                            anchors.fill: parent
                            autoPaddingEnabled: false
                            blurEnabled: true
                            blur: 1.0
                            blurMax: 48
                            brightness: -0.22
                            saturation: 1.15
                        }
                    `;
                    effectItem = Qt.createQmlObject(qmlCode, backdropEffectHost, "DriftelyVideoBlurBackdrop");
                    effectItem.source = backdropSource;
                    effectAvailable = true;
                } catch (_err) {
                    effectItem = null;
                    effectAvailable = false;
                }
            }

            Component.onDestruction: {
                if (effectItem) {
                    effectItem.destroy();
                    effectItem = null;
                }
            }
        }

        Rectangle {
            anchors.fill: parent
            color: backdropEffectHost.effectAvailable ? "#440b0f17" : "#a60b0f17"
        }
    }

    VideoOutput {
        id: videoOut
        anchors.fill: parent
        z: 1
        fillMode: {
            if (root.effectiveFillMode === 0) return VideoOutput.Stretch;
            if (root.effectiveFillMode === 1 || root.effectiveFillMode === 3) return VideoOutput.PreserveAspectFit;
            return VideoOutput.PreserveAspectCrop;
        }
    }

    Rectangle {
        visible: root.errorMessage.length > 0
        anchors.centerIn: parent
        z: 2
        width: Math.min(parent.width * 0.7, 520)
        height: errText.implicitHeight + 32
        radius: 10
        color: "#cc111827"
        border.color: "#ef4444"
        border.width: 1

        Text {
            id: errText
            anchors.centerIn: parent
            width: parent.width - 32
            wrapMode: Text.WordWrap
            horizontalAlignment: Text.AlignHCenter
            color: "#f9fafb"
            font.pixelSize: 14
            text: "Driftely — Impossible de lire la vidéo :\n" + root.errorMessage
        }
    }
}
