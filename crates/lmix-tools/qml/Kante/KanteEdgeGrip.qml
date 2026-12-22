import QtQuick
import QtQuick.Controls as QQC2
import "."

/**
 * Edge grip (Kante 1.86, for Klappe): a slim upright strip at the edge of a window or a view
 * that stands for a folded column, with a symbol and its name turned along the strip. A click,
 * Enter or Space asks to open the column (or to fold it again); the app owns the column and the
 * state. Place it at the edge, one per column, beside or over the content.
 *
 *   edge        Qt.LeftEdge or Qt.RightEdge: the edge it stands at. The name reads from bottom to
 *               top at the left edge and from top to bottom at the right edge, so both face the
 *               window
 *   iconSource  the symbol over the name, a theme name or a url (as `KanteIcon`); empty: none
 *   title       the name
 *   expanded    whether the column is open; the app owns it. Open, the grip is marked in the focus
 *               colour
 *   toggled()   the request: the app flips its state
 *   expandText, collapseText   the app's words for the tooltip and the screen reader's description
 *
 * Keyboard: Tab focuses it (a frame shows), Enter, Return and Space send `toggled`. The strip is
 * `KanteStyle.heightMedium` wide and, unless the app sets a height, as high as its symbol and name
 * need. A set height centres symbol and name as one group; the name is elided when it does not fit.
 */
Item {
    id: grip

    property int edge: Qt.LeftEdge
    property var iconSource: ""
    property string title: ""
    property bool expanded: false
    property string expandText: "Ausklappen"
    property string collapseText: "Einklappen"
    signal toggled()

    readonly property real pad: KanteStyle.unit(10)
    readonly property real iconSize: KanteStyle.unit(16)
    readonly property bool hasIcon: String(iconSource) !== ""
    readonly property color ink: expanded || hover.hovered || activeFocus ? KanteStyle.focusColor : KanteStyle.mutedTextColor

    // Symbol and name stand as one group, centred in the strip; the name gives way (is elided)
    // when the strip is shorter than the two need.
    readonly property real iconPart: hasIcon ? iconSize + KanteStyle.unit(8) : 0
    readonly property real nameRoom: Math.max(0, height - 2 * pad - iconPart)
    readonly property real nameLength: Math.min(label.implicitWidth, nameRoom)
    readonly property real groupTop: (height - iconPart - nameLength) / 2

    implicitWidth: KanteStyle.heightMedium
    implicitHeight: 2 * pad + (hasIcon ? iconSize + KanteStyle.unit(8) : 0) + label.implicitWidth
    activeFocusOnTab: true

    Accessible.role: Accessible.Button
    Accessible.name: title
    Accessible.description: expanded ? collapseText : expandText
    Accessible.focusable: true
    Accessible.onPressAction: grip.toggled()

    QQC2.ToolTip.text: expanded ? collapseText : expandText
    QQC2.ToolTip.visible: hover.hovered
    QQC2.ToolTip.delay: Qt.styleHints.mousePressAndHoldInterval

    Keys.onPressed: function (event) {
        if (event.key !== Qt.Key_Return && event.key !== Qt.Key_Enter && event.key !== Qt.Key_Space) {
            return
        }
        grip.toggled()
        event.accepted = true
    }

    KanteCard {
        anchors.fill: parent
        color: hover.hovered ? KanteStyle.sunkenColor : KanteStyle.cardColor
        borderColor: grip.expanded ? KanteStyle.focusColor : KanteStyle.frameColor
        chamfer: 0
    }

    KanteIcon {
        visible: grip.hasIcon
        anchors.horizontalCenter: parent.horizontalCenter
        y: grip.groupTop
        width: grip.iconSize
        height: grip.iconSize
        iconSource: grip.iconSource
        color: grip.ink
    }

    // The name, turned: a box as wide as the strip and as long as the text, the label inside it
    // turned about its middle (-90: bottom to top; 90: top to bottom).
    Item {
        id: turned
        anchors.horizontalCenter: parent.horizontalCenter
        y: grip.groupTop + grip.iconPart
        width: label.implicitHeight
        height: grip.nameLength

        KanteSectionLabel {
            id: label
            anchors.centerIn: parent
            width: grip.nameLength
            text: grip.title
            color: grip.ink
            elide: Text.ElideRight
            rotation: grip.edge === Qt.LeftEdge ? -90 : 90
        }
    }

    HoverHandler { id: hover }
    TapHandler {
        onTapped: {
            grip.forceActiveFocus()
            grip.toggled()
        }
    }

    // Keyboard focus: a frame inside the strip.
    Rectangle {
        visible: grip.activeFocus
        anchors.fill: parent
        anchors.margins: 1
        color: "transparent"
        border.width: 2
        border.color: KanteStyle.focusColor
    }
}
