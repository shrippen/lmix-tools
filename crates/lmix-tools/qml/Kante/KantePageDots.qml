pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami
import "."

/**
 * Page indicator for swiping between views: one square per page, the current one wide and in
 * the primary colour, the others small. A tap on a dot, or Left and Right while the row has the
 * focus, sends `activated(index)`; the app sets `currentIndex` (it stays the app's binding).
 *
 *   ▬▬▬  ▪  ▪  ▪        count 4, currentIndex 0
 *
 *   count          number of pages
 *   currentIndex   the page shown
 *   names          the name of each page: its tooltip and what a screen reader says
 *   touchSize      the side of each dot's tap area (default max(44, unit(44)); for a 48 dp rule max(48, unit(48)))
 *
 * Each dot has a tap area of `touchSize`, which the row's height and the dots' width include.
 */
Item {
    id: dots

    property int count: 0
    property int currentIndex: 0
    property var names: []

    signal activated(int index)

    property real touchSize: Math.max(44, KanteStyle.unit(44))
    readonly property real dotSize: KanteStyle.unit(8)
    readonly property real currentWidth: KanteStyle.unit(24)

    /** The text of page `i`: its name, else "3 / 5". */
    function nameOf(i) {
        const given = (dots.names ?? [])[i]
        return given !== undefined && given !== "" ? given : (i + 1) + " / " + dots.count
    }

    implicitWidth: row.implicitWidth
    implicitHeight: touchSize
    activeFocusOnTab: dots.count > 1
    Accessible.role: Accessible.PageTabList
    Accessible.name: dots.nameOf(dots.currentIndex)

    Keys.onLeftPressed: {
        if (dots.currentIndex > 0) {
            dots.activated(dots.currentIndex - 1)
        }
    }
    Keys.onRightPressed: {
        if (dots.currentIndex < dots.count - 1) {
            dots.activated(dots.currentIndex + 1)
        }
    }

    Row {
        id: row

        anchors.centerIn: parent

        Repeater {
            model: dots.count

            Item {
                id: slot

                required property int index
                readonly property bool current: index === dots.currentIndex

                objectName: "kantePageDot"
                width: Math.max(dots.touchSize, dot.width)
                height: dots.touchSize
                Accessible.role: Accessible.PageTab
                Accessible.name: dots.nameOf(index)
                Accessible.selected: current
                Accessible.onPressAction: dots.activated(index)

                Rectangle {
                    id: dot

                    objectName: "kantePageDotMark"
                    anchors.centerIn: parent
                    width: slot.current ? dots.currentWidth : dots.dotSize
                    height: dots.dotSize
                    color: slot.current ? KanteStyle.primaryColor : KanteStyle.mutedTextColor

                    Behavior on width { NumberAnimation { duration: KanteStyle.durationFast; easing.type: Easing.OutCubic } }
                }
                HoverHandler { id: hover }
                TapHandler { onTapped: dots.activated(slot.index) }
                QQC2.ToolTip.visible: hover.hovered && (dots.names ?? []).length > slot.index
                QQC2.ToolTip.text: dots.nameOf(slot.index)
                QQC2.ToolTip.delay: Kirigami.Units.toolTipDelay
            }
        }
    }

    Rectangle {
        anchors.fill: parent
        visible: dots.activeFocus
        color: "transparent"
        border.width: KanteStyle.lineWidth
        border.color: KanteStyle.focusColor
    }
}
