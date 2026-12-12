/*
    SPDX-FileCopyrightText: 2026 Driftely Contributors
    SPDX-License-Identifier: GPL-3.0-or-later
*/

import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Dialogs
import QtQuick.Layouts
import org.kde.kirigami as Kirigami

ColumnLayout {
    id: root

    property var configDialog
    property var wallpaperConfiguration: wallpaper.configuration
    property var parentLayout

    property string cfg_WallpaperType: "video"
    property string cfg_WallpaperTypeDefault: "video"
    property string cfg_MediaSource: ""
    property string cfg_MediaSourceDefault: ""
    property int cfg_FillMode: 4
    property int cfg_FillModeDefault: 4
    property real cfg_Volume: 0.0
    property real cfg_VolumeDefault: 0.0
    property bool cfg_Muted: true
    property bool cfg_MutedDefault: true
    property real cfg_PlaybackRate: 1.0
    property real cfg_PlaybackRateDefault: 1.0
    property bool cfg_Loop: true
    property bool cfg_LoopDefault: true
    property bool cfg_Paused: false
    property bool cfg_PausedDefault: false
    property color cfg_BackgroundColor: "#0b0f17"
    property color cfg_BackgroundColorDefault: "#0b0f17"
    property bool cfg_WebInteractive: false
    property bool cfg_WebInteractiveDefault: false

    signal configurationChanged()

    FileDialog {
        id: mediaPicker
        title: "Choisir une vidéo ou une page HTML"
        nameFilters: [
            "Fonds animés (*.mp4 *.webm *.mkv *.mov *.avi *.gif *.html *.htm)",
            "Vidéos (*.mp4 *.webm *.mkv *.mov *.avi)",
            "Pages Web (*.html *.htm)",
            "Images (*.png *.jpg *.jpeg *.webp)",
            "Tous les fichiers (*)"
        ]
        onAccepted: {
            const url = selectedFile.toString();
            sourceField.text = url;
            const lower = url.toLowerCase();
            if (lower.endsWith(".html") || lower.endsWith(".htm")) {
                typeCombo.currentIndex = 1;
            } else if (lower.endsWith(".png") || lower.endsWith(".jpg") || lower.endsWith(".jpeg") || lower.endsWith(".webp")) {
                typeCombo.currentIndex = 2;
            } else {
                typeCombo.currentIndex = 0;
            }
            cfg_WallpaperType = typeCombo.model[typeCombo.currentIndex].value;
            cfg_MediaSource = url;
            root.configurationChanged();
        }
    }

    Kirigami.FormLayout {
        id: formLayout
        twinFormLayouts: parentLayout || []
        Layout.fillWidth: true

        QQC2.ComboBox {
            id: typeCombo
            Kirigami.FormData.label: "Type de média :"
            textRole: "label"
            model: [
                { label: "Vidéo / Flux", value: "video" },
                { label: "Web / HTML", value: "web" },
                { label: "Image", value: "image" }
            ]
            Component.onCompleted: {
                for (let i = 0; i < model.length; ++i) {
                    if (model[i].value === cfg_WallpaperType) {
                        currentIndex = i;
                        break;
                    }
                }
            }
            onActivated: {
                cfg_WallpaperType = model[currentIndex].value;
                root.configurationChanged();
            }
        }

        RowLayout {
            Kirigami.FormData.label: "Source (fichier ou URL) :"
            Layout.fillWidth: true

            QQC2.TextField {
                id: sourceField
                Layout.fillWidth: true
                placeholderText: "/chemin/video.mp4 ou https://..."
                text: cfg_MediaSource
                onTextEdited: {
                    cfg_MediaSource = text;
                    root.configurationChanged();
                }
            }

            QQC2.Button {
                text: "Parcourir..."
                icon.name: "document-open"
                onClicked: mediaPicker.open()
            }
        }

        QQC2.ComboBox {
            id: fillCombo
            Kirigami.FormData.label: "Ajustement :"
            visible: cfg_WallpaperType !== "web"
            textRole: "label"
            model: [
                { label: "Étirer", value: 0 },
                { label: "Ajuster (bandes si nécessaire)", value: 1 },
                { label: "Remplir (recadrage proportionnel)", value: 2 },
                { label: "Ajuster + fond flouté (Blur Fill)", value: 3 },
                { label: "Adaptatif intelligent (selon l'écran)", value: 4 }
            ]
            Component.onCompleted: {
                for (let i = 0; i < model.length; ++i) {
                    if (model[i].value === cfg_FillMode) {
                        currentIndex = i;
                        break;
                    }
                }
            }
            onActivated: {
                cfg_FillMode = model[currentIndex].value;
                root.configurationChanged();
            }
        }

        QQC2.CheckBox {
            Kirigami.FormData.label: "Audio :"
            text: "Couper le son (muet)"
            checked: cfg_Muted
            onToggled: {
                cfg_Muted = checked;
                root.configurationChanged();
            }
        }

        RowLayout {
            Kirigami.FormData.label: "Volume :"
            enabled: !cfg_Muted
            Layout.fillWidth: true

            QQC2.Slider {
                Layout.fillWidth: true
                from: 0.0
                to: 1.0
                stepSize: 0.05
                value: cfg_Volume
                onMoved: {
                    cfg_Volume = value;
                    root.configurationChanged();
                }
            }

            QQC2.Label {
                text: Math.round(cfg_Volume * 100) + "%"
                Layout.minimumWidth: 42
            }
        }

        RowLayout {
            Kirigami.FormData.label: "Vitesse de lecture :"
            visible: cfg_WallpaperType === "video"
            Layout.fillWidth: true

            QQC2.Slider {
                Layout.fillWidth: true
                from: 0.25
                to: 2.0
                stepSize: 0.05
                value: cfg_PlaybackRate
                onMoved: {
                    cfg_PlaybackRate = value;
                    root.configurationChanged();
                }
            }

            QQC2.Label {
                text: cfg_PlaybackRate.toFixed(2) + "x"
                Layout.minimumWidth: 48
            }
        }

        QQC2.CheckBox {
            Kirigami.FormData.label: "Lecture :"
            text: "Lecture en boucle"
            visible: cfg_WallpaperType === "video"
            checked: cfg_Loop
            onToggled: {
                cfg_Loop = checked;
                root.configurationChanged();
            }
        }

        QQC2.CheckBox {
            text: "Mettre en pause"
            checked: cfg_Paused
            onToggled: {
                cfg_Paused = checked;
                root.configurationChanged();
            }
        }

        QQC2.CheckBox {
            text: "Autoriser les interactions souris (Web)"
            visible: cfg_WallpaperType === "web"
            checked: cfg_WebInteractive
            onToggled: {
                cfg_WebInteractive = checked;
                root.configurationChanged();
            }
        }
    }
}
