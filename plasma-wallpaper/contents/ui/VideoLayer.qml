/*
    SPDX-FileCopyrightText: 2026 Driftely Contributors
    SPDX-License-Identifier: GPL-3.0-or-later
*/

import QtQuick
import QtMultimedia

Item {
    id: root

    property string source: ""
    property bool muted: true
    property real volume: 0.0
    property real playbackRate: 1.0
    property bool loopEnabled: true
    property int fillMode: 4
    property string errorMessage: ""
    property var activePlayer: null
    property string activePlayerSource: ""
    property int debugPlaybackState: 0
    property int debugMediaStatus: 0
    property int debugPosition: 0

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

    function teardownPlayer() {
        if (!root.activePlayer) {
            return;
        }
        const prev = root.activePlayer;
        root.activePlayer = null;
        root.debugPlaybackState = 0;
        root.debugMediaStatus = 0;
        root.debugPosition = 0;
        try {
            prev.stop();
            prev.videoOutput = null;
            prev.audioOutput = null;
            prev.source = "";
        } catch (_e) {}
        prev.destroy();
    }

    // Qt 6.8's FFmpeg MediaPlayer often stays Stopped (0x0) when changing `source`
    // on an already-playing instance; recreate a fresh MediaPlayer per media URL.
    function loadCurrentSource(forceReload) {
        const targetUrl = resolvedSourceUrl(root.source);
        if (!forceReload && targetUrl === root.activePlayerSource && (targetUrl.length === 0 || root.activePlayer !== null)) {
            return;
        }
        errorMessage = "";
        teardownPlayer();
        root.activePlayerSource = targetUrl;
        if (targetUrl.length === 0) {
            return;
        }
        const nextPlayer = mediaPlayerComponent.createObject(root, {
            audioOutput: audioOut,
            videoOutput: videoOut,
            source: targetUrl
        });
        if (!nextPlayer) {
            root.errorMessage = "Impossible d'initialiser le lecteur vidéo QtMultimedia";
            return;
        }
        root.activePlayer = nextPlayer;
    }

    onSourceChanged: loadCurrentSource(false)

    Component.onCompleted: loadCurrentSource(false)

    Component.onDestruction: teardownPlayer()

    AudioOutput {
        id: audioOut
        muted: root.muted
        volume: Math.max(0.0, Math.min(1.0, root.volume))
    }

    Component {
        id: mediaPlayerComponent

        MediaPlayer {
            autoPlay: true
            loops: root.loopEnabled ? MediaPlayer.Infinite : 1
            playbackRate: Math.max(0.25, Math.min(4.0, root.playbackRate))

            onErrorOccurred: (error, errorString) => {
                if (root.activePlayer !== this) {
                    return;
                }
                root.errorMessage = errorString || "Erreur de lecture vidéo";
            }

            onPlaybackStateChanged: (state) => {
                if (root.activePlayer === this) {
                    root.debugPlaybackState = state;
                }
            }

            onPositionChanged: (pos) => {
                if (root.activePlayer === this) {
                    root.debugPosition = pos;
                }
            }

            onMediaStatusChanged: (status) => {
                if (root.activePlayer !== this) {
                    return;
                }
                root.debugMediaStatus = status;
                if (status === MediaPlayer.LoadedMedia || status === MediaPlayer.BufferedMedia) {
                    root.errorMessage = "";
                    if (playbackState !== MediaPlayer.PlayingState) {
                        play();
                    }
                } else if (status === MediaPlayer.EndOfMedia && root.loopEnabled) {
                    position = 0;
                    play();
                }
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
