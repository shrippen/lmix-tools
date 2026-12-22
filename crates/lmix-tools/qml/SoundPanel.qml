import QtQuick
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import Kante

/** Where the sound comes out, and how loud. */
Panel {
    id: panel

    required property var now

    /** The chosen one stays in the list while it is unplugged. */
    readonly property var outputs: {
        const chosen = options.output
        const known = now.outputs.includes(chosen) || chosen === "" ? [] : [chosen]
        return ["", ...known, ...now.outputs]
    }

    title: qsTr("Sound")

    ColumnLayout {
        spacing: KanteStyle.unit(12)

        KanteSwitch {
            objectName: "muted"
            text: qsTr("Muted")
            checked: panel.options.muted
            onToggled: panel.change(o => o.muted = checked)
        }

        Text {
            visible: panel.now.sound !== null && panel.now.sound.channels > 2
            text: qsTr("Channels 1 and 2 are heard.")
            color: KanteStyle.textColor
            font: KanteStyle.smallFont
        }

        KanteSectionLabel { text: qsTr("Output") }
        KanteComboBox {
            objectName: "output"
            Layout.preferredWidth: KanteStyle.unit(320)
            model: panel.outputs.map(name => name === "" ? qsTr("The system's choice") : name)
            currentIndex: panel.outputs.indexOf(panel.options.output)
            onActivated: index => panel.change(o => o.output = panel.outputs[index])
        }

        KanteSectionLabel { text: qsTr("Volume: %L1 dB").arg(volume.value) }
        QQC2.Slider {
            id: volume
            objectName: "volume"
            Layout.fillWidth: true
            from: -40
            to: 12
            stepSize: 1
            value: panel.options.volumeDb
            onMoved: panel.change(o => o.volumeDb = value)
            Accessible.name: qsTr("Volume in decibels")
            KanteSliderSkin { control: volume }
        }
    }
}
