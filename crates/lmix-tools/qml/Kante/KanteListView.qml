import QtQuick
import "."

/**
 * List view (Kante): a ListView with Kante's vertical bar at its right edge instead of the
 * style's, which the desktop style draws over the rows. Sections, currentIndex, keyNavigation,
 * delegates and positionViewAtIndex work as in ListView. An existing list swaps the type, drops
 * its attached `ScrollBar.vertical` and sizes its delegates by `rowWidth`.
 *   rowWidth    the width for delegates, section delegates, headers and footers: the view's
 *               width less the bar's gutter while the bar shows, else the full width.
 *               Use `width: ListView.view.rowWidth`
 *   scrollable  content is higher than the view; only then the bar shows and takes its gutter
 *   barWidth    width of the bar (the gutter adds a 4 unit gap)
 * Bar: see KanteScrollBar (drag the handle, click the track to page). The wheel is the
 * ListView's own. No touch, no horizontal bar.
 */
ListView {
    id: view

    property real barWidth: KanteStyle.unit(10)
    readonly property bool scrollable: shown
    readonly property real rowWidth: width - (shown ? barWidth + KanteStyle.unit(4) : 0)

    // Set by refresh(), not bound: the gutter narrows the rows, which can change the content
    // height, which is what decides the gutter. Rows that wrap only grow when narrower, so the
    // bar stays once shown. Rows that shrink when narrower (a page scaled to rowWidth) hide the
    // bar again and loop: size them from `width - barWidth`, which does not follow the bar.
    property bool shown: false

    function refresh() {
        Qt.callLater(function () {
            view.shown = view.contentHeight > view.height + 0.5
        })
    }

    clip: true
    boundsBehavior: Flickable.StopAtBounds

    onContentHeightChanged: refresh()
    onHeightChanged: refresh()
    Component.onCompleted: refresh()

    KanteScrollBar {
        parent: view
        z: 1
        visible: view.scrollable
        anchors.right: parent.right
        anchors.top: parent.top
        anchors.bottom: parent.bottom
        width: view.barWidth
        viewHeight: view.height
        contentHeight: view.contentHeight
        position: view.contentY - view.originY

        onDragTo: function (y) {
            view.contentY = view.originY + Math.max(0, Math.min(maxY, y))
        }
        onPage: function (direction) {
            const y = view.contentY - view.originY + direction * view.height * 0.9
            view.contentY = view.originY + Math.max(0, Math.min(maxY, y))
        }
    }
}
