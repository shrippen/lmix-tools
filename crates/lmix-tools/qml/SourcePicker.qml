import QtQuick
import QtQuick.Layouts
import Kante

/** The sources of the network, one given by its address, and how to receive. */
Panel {
    id: picker

    required property var now

    readonly property var nets: ["omt", "ndi"]
    readonly property int rowsShown: 6

    function choose(protocol, source, byAddress) {
        change(o => Object.assign(o, { protocol: protocol, source: source, byAddress: byAddress }))
        close()
    }

    title: qsTr("Sources")

    ColumnLayout {
        spacing: KanteStyle.unit(12)

        KanteListView {
            id: list
            objectName: "sourceList"
            Layout.preferredWidth: KanteStyle.unit(380)
            Layout.preferredHeight: Math.min(contentHeight, KanteStyle.unit(48) * picker.rowsShown)
            visible: count > 0
            clip: true
            model: picker.now.sources

            delegate: KanteListRow {
                required property var modelData
                width: ListView.view.rowWidth
                text: modelData.channel
                subtitle: modelData.machine
                meta: modelData.protocol.toUpperCase()
                selected: modelData.name === picker.options.source && modelData.protocol === picker.options.protocol
                onClicked: picker.choose(modelData.protocol, modelData.name, false)
            }
        }
        Text {
            visible: list.count === 0
            Layout.preferredWidth: KanteStyle.unit(380)
            wrapMode: Text.Wrap
            text: qsTr("No source found yet. One behind a router is reached by its address.")
            color: KanteStyle.textColor
            font: KanteStyle.smallFont
        }
        Repeater {
            model: picker.now.missing

            Text {
                required property var modelData
                Layout.preferredWidth: KanteStyle.unit(380)
                wrapMode: Text.Wrap
                text: qsTr("%1: %2").arg(modelData.protocol.toUpperCase()).arg(modelData.text)
                color: KanteStyle.warningColor
                font: KanteStyle.smallFont
            }
        }

        KanteSectionLabel {
            text: qsTr("By address")
        }
        RowLayout {
            spacing: KanteStyle.unit(8)

            KanteSegmented {
                id: net
                model: picker.nets.map(name => name.toUpperCase())
                onActivated: index => currentIndex = index
            }
            KanteTextField {
                id: address
                objectName: "address"
                Layout.fillWidth: true
                placeholderText: qsTr("host:port")
                onAccepted: if (text.trim() !== "") {
                    picker.choose(picker.nets[net.currentIndex], text.trim(), true)
                }
            }
            KanteButton {
                text: qsTr("Connect")
                enabled: address.text.trim() !== ""
                onClicked: address.accepted()
            }
        }

        KanteSwitch {
            objectName: "proxy"
            text: qsTr("Small picture (saves network)")
            checked: picker.options.proxy
            onToggled: picker.change(o => o.proxy = checked)
        }
        KanteSwitch {
            objectName: "immediate"
            text: qsTr("Lowest latency (sound may be off)")
            checked: picker.options.immediate
            onToggled: picker.change(o => o.immediate = checked)
        }
    }
}
