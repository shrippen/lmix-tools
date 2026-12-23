import QtQuick
import Kante
import org.freedesktop.gstreamer.Qt6GLVideoItem
import org.lmix.tools

/** The picture with what lies over it: guides, tally, levels, values. */
Item {
    id: view

    required property MonitorCore core
    required property var options
    required property var now

    readonly property var helps: options.view
    readonly property bool present: now.signal === "present"
    readonly property real aspect: now.picture ? now.picture.width / now.picture.height : 16 / 9
    /** EBU R 95: action safe and graphics safe. */
    readonly property var safeShares: [0.93, 0.90]
    readonly property var maskRatios: ({ "4:3": 4 / 3, "1:1": 1 })
    readonly property real meterFloor: -60

    /** 1080p50, 1080i25, 720p59.94 */
    function formatName(picture) {
        const fps = Number(picture.fps.toFixed(2))
        return picture.height + (picture.interlaced ? "i" : "p") + fps
    }

    function valueText() {
        const parts = []
        if (now.picture) {
            parts.push(now.picture.width + "×" + now.picture.height, formatName(now.picture))
            parts.push(qsTr("%L1 fps received").arg(now.picturesPerSecond.toFixed(1)))
        }
        if (now.megabits !== null) {
            parts.push(qsTr("%L1 Mbit/s").arg(now.megabits.toFixed(0)))
        }
        if (now.sound) {
            parts.push(qsTr("%L1 kHz, %2 ch").arg(now.sound.rate / 1000).arg(now.sound.channels))
        }
        parts.push(qsTr("%L1 lost").arg(now.lost))
        if (now.outages > 0) {
            parts.push(qsTr("outages: %L1").arg(now.outages))
        }
        return parts.join("  ·  ")
    }

    GstGLQt6VideoItem {
        id: video
        anchors.fill: parent
        forceAspectRatio: true
        visible: view.present

        property bool added: false
        onItemInitializedChanged: if (itemInitialized && !added) {
            added = true
            view.core.addScreen(video)
        }
        Component.onDestruction: if (added) {
            view.core.removeScreen(video)
        }
    }

    // Where the picture is within the window.
    Item {
        id: picture
        anchors.centerIn: parent
        width: Math.min(parent.width, parent.height * view.aspect)
        height: width / view.aspect
        visible: view.present
        clip: true

        KanteFrameGuide {
            objectName: "mask"
            anchors.fill: parent
            sourceRatio: view.aspect
            ratio: view.maskRatios[view.helps.mask] ?? 0
            label: view.helps.mask
        }
        // Its centre mark alone: the frame lies just outside the picture.
        KanteFrameGuide {
            objectName: "cross"
            anchors.fill: parent
            anchors.margins: -2 * KanteStyle.lineWidth
            sourceRatio: view.aspect
            ratio: view.helps.cross ? view.aspect : 0
        }
        Repeater {
            model: view.helps.safe ? view.safeShares : []

            KanteFrameGuide {
                required property real modelData
                objectName: "safe"
                anchors.centerIn: parent
                width: parent.width * modelData
                height: parent.height * modelData
                sourceRatio: view.aspect
                ratio: view.aspect
            }
        }

        // Not by colour alone: the pill says it in a word.
        Rectangle {
            id: tally
            readonly property bool program: view.now.tally === "program"
            objectName: "tally"
            anchors.fill: parent
            visible: view.helps.tally && (program || view.now.tally === "preview")
            color: "transparent"
            border.width: KanteStyle.unit(4)
            border.color: program ? KanteStyle.negativeTextColor : KanteStyle.positiveTextColor

            KantePill {
                anchors {
                    left: parent.left
                    top: parent.top
                    margins: KanteStyle.unit(12)
                }
                status: tally.program ? KantePill.State.Failed : KantePill.State.Done
                text: tally.program ? qsTr("Program") : qsTr("Preview")
            }
        }

        Row {
            id: meters
            objectName: "meters"
            visible: view.helps.meters
            anchors {
                right: parent.right
                top: parent.top
                margins: KanteStyle.unit(12)
            }
            height: parent.height / 2
            spacing: KanteStyle.unit(4)

            Repeater {
                model: view.now.sound ? view.now.sound.channels : 0

                KanteAudioMeter {
                    required property int index
                    vertical: true
                    height: meters.height
                    floor: view.meterFloor
                    // Silence has no number.
                    level: view.now.peaks[index] ?? view.meterFloor
                }
            }
        }
    }

    KanteCard {
        objectName: "values"
        visible: view.helps.values && view.present
        anchors {
            left: parent.left
            top: parent.top
            margins: KanteStyle.unit(12)
            topMargin: tally.visible ? KanteStyle.unit(48) : KanteStyle.unit(12)
        }
        width: values.implicitWidth + KanteStyle.unit(24)
        height: values.implicitHeight + KanteStyle.unit(12)
        color: Qt.alpha(KanteStyle.stageColor, 0.8)

        Text {
            id: values
            anchors.centerIn: parent
            text: view.valueText()
            color: KanteStyle.stageTextColor
            font: KanteStyle.monoFont(KanteStyle.smallFont.pointSize)
        }
    }

    KanteEmptyState {
        objectName: "message"
        // A card: its text would be dark on the dark stage.
        barColor: KanteStyle.primaryColor
        visible: !view.present
        anchors.centerIn: parent
        width: Math.min(implicitWidth, parent.width - KanteStyle.unit(48))
        title: {
            switch (view.now.signal) {
            case "none": return qsTr("No source chosen")
            case "lost": return qsTr("No signal")
            default: return qsTr("Waiting for the source")
            }
        }
        text: {
            if (view.now.trouble !== "") {
                return view.now.trouble
            }
            if (view.now.signal === "none") {
                return qsTr("Choose an NDI or OMT source below.")
            }
            return qsTr("%1 is shown as soon as it sends.").arg(view.options.source)
        }
    }
}
