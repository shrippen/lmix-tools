import QtQuick
import QtQuick.Templates as T
import "."

/**
 * A button for floating over a live camera picture (a tool of Klappe Companion's monitor): a
 * translucent dark stage ground, so the picture shows a little through, in every theme. Cut
 * corner and fonts as KanteButton. `checkable` and `checked` make it a toggle: checked, it is
 * filled with the primary colour and its text is dark. `minHeight` high (default max(44, unit(44))).
 *
 *   text   the label
 *   sign   a Component drawn in its place (KanteGear), in `color` if it has one; `text` stays the
 *          name for a screen reader
 *
 * KanteToolButton and KanteChip stay as they are: they take their ground from the theme, not
 * the stage, and a chip is 24 px high.
 */
T.AbstractButton {
    id: control

    property real minHeight: Math.max(44, KanteStyle.unit(44))
    property Component sign: null
    readonly property color ink: checked ? KanteStyle.primaryTextColor : KanteStyle.stageTextColor

    implicitWidth: sign ? minHeight : Math.max(minHeight, label.implicitWidth + 2 * KanteStyle.unit(12))
    implicitHeight: minHeight
    hoverEnabled: true
    focusPolicy: Qt.StrongFocus
    font: KanteStyle.headingFont(KanteStyle.defaultFont.pointSize)
    opacity: enabled ? 1 : 0.45

    Keys.onReturnPressed: function (event) { KanteStyle.pressByKey(control, event) }
    Keys.onEnterPressed: function (event) { KanteStyle.pressByKey(control, event) }

    background: KantePolygon {
        fillColor: control.checked ? (control.down ? KanteStyle.primaryPressedColor : (control.hovered ? KanteStyle.primaryHoverColor : KanteStyle.primaryColor))
                                   : Qt.alpha(KanteStyle.stageColor, control.down || control.hovered ? 0.8 : 0.55)
        strokeColor: control.visualFocus ? KanteStyle.focusColor : (control.checked ? "transparent" : Qt.alpha(KanteStyle.stageTextColor, 0.4))
        strokeWidth: control.visualFocus ? 2 : (control.checked ? 0 : KanteStyle.borderWidth)
        cutTopRight: KanteStyle.cutSmall
    }
    contentItem: Item {
        Text {
            id: label

            anchors.centerIn: parent
            visible: !control.sign
            text: KanteStyle.caps(control.text, font)
            font: control.font
            color: control.ink
            elide: Text.ElideRight
            width: Math.min(implicitWidth, parent.width)
        }
        Loader {
            id: drawn

            anchors.centerIn: parent
            sourceComponent: control.sign

            Binding {
                target: drawn.item
                property: "color"
                value: control.ink
                when: drawn.item !== null && drawn.item.color !== undefined
            }
        }
    }

    Accessible.role: control.checkable ? Accessible.CheckBox : Accessible.Button
    Accessible.name: control.text
    Accessible.checked: control.checked
    Accessible.onPressAction: control.clicked()
}
