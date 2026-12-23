import QtQuick
import "."

/**
 * Vertical scroll bar (Kante, shared by KanteScrollArea and KanteListView): a track the full
 * height and a handle sized by the share of the content in view. It does not scroll anything
 * itself; the owner binds the three measures and answers the signals.
 *   viewHeight     height of the visible part
 *   contentHeight  height of the whole content
 *   position       the scroll position (contentY)
 *   dragTo(y)     the handle was dragged to this position
 *   page(dir)     the track was clicked; -1 up, 1 down
 *   grabbed()     the handle was pressed
 * Anchor it at the right edge and set `visible` and `width` from outside.
 */
Item {
    id: bar
    objectName: "kanteScrollBar"

    property real viewHeight: 0
    property real contentHeight: 0
    property real position: 0

    signal dragTo(real y)
    signal page(int direction)
    signal grabbed()

    readonly property real maxY: Math.max(0, contentHeight - viewHeight)
    readonly property real minHandle: KanteStyle.unit(28)
    readonly property real handleHeight: Math.min(height, Math.max(minHandle, height * viewHeight / Math.max(1, contentHeight)))
    readonly property real room: Math.max(1, height - handleHeight)
    readonly property real handleY: maxY > 0 ? Math.max(0, Math.min(maxY, position)) / maxY * room : 0

    Rectangle {
        id: track
        anchors.fill: parent
        color: KanteStyle.sunkenColor
        radius: KanteStyle.edgeRadius
        border.width: KanteStyle.borderWidth
        border.color: KanteStyle.ruleColor
    }

    Rectangle {
        id: handle
        objectName: "kanteScrollHandle"
        x: KanteStyle.borderWidth
        y: bar.handleY
        width: parent.width - 2 * KanteStyle.borderWidth
        height: bar.handleHeight
        radius: KanteStyle.edgeRadius
        color: mouse.dragging ? KanteStyle.focusColor : (mouse.containsMouse ? KanteStyle.accentColor : KanteStyle.mutedTextColor)
        Behavior on color {
            ColorAnimation { duration: KanteStyle.durationFast }
        }
    }

    MouseArea {
        id: mouse
        anchors.fill: parent
        hoverEnabled: true
        // Inside a ListView the list would take a drag over after the drag threshold.
        preventStealing: true
        property bool dragging: false
        property real grabY: 0

        onPressed: function (e) {
            const onHandle = e.y >= bar.handleY && e.y <= bar.handleY + bar.handleHeight
            if (!onHandle) {
                // Click on the track: one page towards the click.
                bar.page(e.y < bar.handleY ? -1 : 1)
                return
            }
            dragging = true
            grabY = e.y - bar.handleY
            bar.grabbed()
        }
        onPositionChanged: function (e) {
            if (!dragging) {
                return
            }
            bar.dragTo((e.y - grabY) / bar.room * bar.maxY)
        }
        onReleased: dragging = false
        onCanceled: dragging = false
    }
}
