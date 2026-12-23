import QtQuick
import QtQuick.Templates as T
import "."

/**
 * The round button that takes a picture, over a live one: a ring and a filled disc, read as
 * "capture" without a word. Pressed, the disc shrinks into its ring.
 *
 *   text      what it does, for a screen reader ("Festhalten")
 *   diameter  default max(64, unit(64))
 *   tone      the disc (default the stage's text colour; green while a greenscreen is measured)
 */
T.AbstractButton {
    id: control

    property real diameter: Math.max(64, KanteStyle.unit(64))
    property color tone: KanteStyle.stageTextColor

    implicitWidth: diameter
    implicitHeight: diameter
    focusPolicy: Qt.StrongFocus
    opacity: enabled ? 1 : 0.45

    Keys.onReturnPressed: function (event) { KanteStyle.pressByKey(control, event) }
    Keys.onEnterPressed: function (event) { KanteStyle.pressByKey(control, event) }

    background: Rectangle {
        radius: width / 2
        color: Qt.alpha(KanteStyle.stageColor, 0.55)
        border.width: KanteStyle.unit(3)
        border.color: control.visualFocus ? KanteStyle.focusColor : control.tone
    }
    contentItem: Item {
        Rectangle {
            objectName: "kanteShutterDisc"
            anchors.centerIn: parent
            width: control.width - 2 * KanteStyle.unit(7)
            height: width
            radius: width / 2
            color: control.tone
            scale: control.down ? 0.82 : 1

            Behavior on scale { NumberAnimation { duration: KanteStyle.durationFast; easing.type: Easing.OutCubic } }
        }
    }

    Accessible.role: Accessible.Button
    Accessible.name: control.text
    Accessible.onPressAction: control.clicked()
}
