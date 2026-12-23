import QtQuick
import QtQuick.Layouts
import Kante

/** Helps over the picture, and how the window behaves. */
Panel {
    id: panel

    readonly property var masks: ["", "4:3", "1:1"]
    readonly property var fullscreens: ["off", "one", "all"]
    readonly property var styles: ["kante", "kanteLight", "system"]

    component Help: KanteSwitch {
        required property string key
        objectName: key
        checked: panel.options.view[key]
        onToggled: panel.change(o => o.view[key] = checked)
    }

    component Choice: KanteSegmented {
        required property string key
        required property var values
        objectName: key

        function follow() {
            currentIndex = Qt.binding(() => values.indexOf(panel.options.view[key]))
        }
        Component.onCompleted: follow()
        onActivated: index => {
            panel.change(o => o.view[key] = values[index])
            // The choice set the index by itself; full screen changes elsewhere too.
            follow()
        }
    }

    title: qsTr("View")

    ColumnLayout {
        spacing: KanteStyle.unit(8)

        Help { key: "cross"; text: qsTr("Centre cross") }
        Help { key: "safe"; text: qsTr("Safe areas (EBU R 95)") }
        Help { key: "meters"; text: qsTr("Levels") }
        Help { key: "tally"; text: qsTr("Tally frame") }
        Help { key: "values"; text: qsTr("Values of the source") }

        KanteSectionLabel { text: qsTr("Mask") }
        Choice {
            key: "mask"
            values: panel.masks
            model: [qsTr("None"), "4:3", "1:1"]
        }

        KanteSectionLabel { text: qsTr("Full screen") }
        Choice {
            key: "fullscreen"
            values: panel.fullscreens
            model: [qsTr("Window"), qsTr("One screen"), qsTr("All screens")]
        }
        Help { key: "onTop"; text: qsTr("Always on top") }
        Help { key: "frameless"; text: qsTr("Without a frame") }

        KanteSectionLabel { text: qsTr("Style") }
        Choice {
            key: "style"
            values: panel.styles
            model: ["Kante", "Kante Light", qsTr("System")]
        }
    }
}
