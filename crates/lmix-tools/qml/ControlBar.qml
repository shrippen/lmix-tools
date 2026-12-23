import QtQuick
import Kante

/** The controls over the picture; they go when the pointer rests. */
Item {
    id: bar

    required property var options
    required property var now
    property bool shown: true
    readonly property bool panelOpen: sources.opened || looks.opened || sound.opened
    /** A panel is open or the keyboard is in the bar; a click leaves the focus there too. */
    readonly property bool busy: panelOpen || sourceButton.visualFocus || viewButton.visualFocus
                                 || soundButton.visualFocus || fullscreenButton.visualFocus

    function closePanels() {
        sources.close()
        looks.close()
        sound.close()
    }

    signal change(var edit)
    signal toggleFullscreen()
    signal findOutputs()

    implicitHeight: buttons.implicitHeight
    visible: shown

    Flow {
        id: buttons
        anchors.fill: parent
        spacing: KanteStyle.unit(8)

        KanteOverlayButton {
            id: sourceButton
            objectName: "sourceButton"
            text: bar.options.source === "" ? qsTr("Choose source") : bar.options.source
            onClicked: sources.openAt(sourceButton)
        }
        KanteOverlayButton {
            id: viewButton
            objectName: "viewButton"
            text: qsTr("View")
            onClicked: looks.openAt(viewButton)
        }
        KanteOverlayButton {
            id: soundButton
            objectName: "soundButton"
            text: bar.options.muted ? qsTr("Sound off") : qsTr("Sound")
            onClicked: {
                bar.findOutputs()
                sound.openAt(soundButton)
            }
        }
        KanteOverlayButton {
            id: fullscreenButton
            objectName: "fullscreenButton"
            text: bar.options.view.fullscreen === "off" ? qsTr("Full screen") : qsTr("Leave full screen")
            onClicked: bar.toggleFullscreen()
        }
    }

    SourcePicker {
        id: sources
        options: bar.options
        now: bar.now
        onChange: edit => bar.change(edit)
    }
    ViewPanel {
        id: looks
        options: bar.options
        onChange: edit => bar.change(edit)
    }
    SoundPanel {
        id: sound
        options: bar.options
        now: bar.now
        onChange: edit => bar.change(edit)
    }
}
