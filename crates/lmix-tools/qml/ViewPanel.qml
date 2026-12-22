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

    title: qsTr("View")

    ColumnLayout {
        spacing: KanteStyle.unit(8)

        Help { key: "cross"; text: qsTr("Centre cross") }
        Help { key: "safe"; text: qsTr("Safe areas (EBU R 95)") }
        Help { key: "meters"; text: qsTr("Levels") }
        Help { key: "tally"; text: qsTr("Tally frame") }
        Help { key: "values"; text: qsTr("Values of the source") }

        KanteSectionLabel { text: qsTr("Mask") }
        KanteSegmented {
            objectName: "mask"
            model: [qsTr("None"), "4:3", "1:1"]
            currentIndex: panel.masks.indexOf(panel.options.view.mask)
            onActivated: index => panel.change(o => o.view.mask = panel.masks[index])
        }

        KanteSectionLabel { text: qsTr("Full screen") }
        KanteSegmented {
            objectName: "fullscreen"
            model: [qsTr("Window"), qsTr("One screen"), qsTr("All screens")]
            currentIndex: panel.fullscreens.indexOf(panel.options.view.fullscreen)
            onActivated: index => panel.change(o => o.view.fullscreen = panel.fullscreens[index])
        }
        Help { key: "onTop"; text: qsTr("Always on top") }
        Help { key: "frameless"; text: qsTr("Without a frame") }

        KanteSectionLabel { text: qsTr("Style") }
        KanteSegmented {
            objectName: "style"
            model: ["Kante", "Kante Light", qsTr("System")]
            currentIndex: panel.styles.indexOf(panel.options.view.style)
            onActivated: index => panel.change(o => o.view.style = panel.styles[index])
        }
    }
}
