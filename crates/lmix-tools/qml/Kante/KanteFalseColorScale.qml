pragma ComponentBehavior: Bound
import QtQuick
import "."

/**
 * The scale of a KanteFalseColor: five patches with their stops, the brightest on top, as beside a
 * monitor. The words are the app's.
 *
 *   labels    five texts from under to over. The default names the ranges of KanteFalseColor's own
 *             `tolerance` and `limit`: an app that sets those sets the labels too
 *   title     what the numbers are, e.g. "Blenden"; always set one
 *   entries   a scale of the app's own, such as a camera template's legend: [{ color, text }], the
 *             first on top. Empty (default): the five patches and `labels` above. Each text takes
 *             the dark or the light ink, whichever reads on its colour
 *   orientation   Qt.Vertical (default), or Qt.Horizontal for a line under a picture: side by side
 *             in equal widths, the five patches from under (left) to over, `entries` from the first
 */
Item {
    id: scale

    property var labels: ["< −1", "−1 … −⅓", "±⅓", "+⅓ … +1", "> +1"]
    property string title: ""
    property var entries: []
    property int orientation: Qt.Vertical

    readonly property bool _own: (entries ?? []).length > 0
    readonly property int _count: _own ? entries.length : 5
    readonly property bool _flat: orientation === Qt.Horizontal

    readonly property font _font: KanteStyle.monoFont(KanteStyle.defaultFont.pointSize, true)
    readonly property real _widest: {
        let w = 0
        for (const label of _own ? entries.map(e => e.text) : labels) {
            w = Math.max(w, metrics.advanceWidth(String(label)))
        }
        return Math.ceil(w) + 2 * KanteStyle.unit(6)
    }

    // Where a patch on its side begins: whole pixels, never past the right edge.
    function _edge(index) {
        return Math.floor(index * stack.width / _count)
    }

    implicitWidth: Math.max(_flat ? _count * _widest : KanteStyle.unit(72), _widest, heading.visible ? heading.implicitWidth : 0)
    implicitHeight: stack.implicitHeight
    Accessible.role: Accessible.Grouping
    Accessible.name: scale.title

    FontMetrics {
        id: metrics

        font: scale._font
    }

    // The heading and, upright, each patch take a line of their own.
    Flow {
        id: stack

        width: parent.width

        KanteSectionLabel {
            id: heading

            visible: scale.title !== ""
            width: parent.width
            bottomPadding: KanteStyle.unit(4)
            text: scale.title
        }
        Repeater {
            model: scale._count

            Rectangle {
                required property int index
                readonly property int level: scale._flat ? index : 4 - index
                readonly property var entry: scale._own ? scale.entries[index] : null

                objectName: "kanteFalseColorPatch"
                width: scale._flat ? scale._edge(index + 1) - scale._edge(index) : stack.width
                height: text.implicitHeight + 2 * KanteStyle.unit(3)
                color: entry ? entry.color : KanteStyle.falseColor(level)

                Text {
                    id: text

                    anchors.centerIn: parent
                    // Squeezed by the app: smaller before it is cut.
                    width: parent.width - 2 * KanteStyle.unit(4)
                    horizontalAlignment: Text.AlignHCenter
                    fontSizeMode: Text.HorizontalFit
                    minimumPointSize: KanteStyle.smallFont.pointSize * 0.75
                    elide: Text.ElideRight
                    text: parent.entry ? String(parent.entry.text ?? "") : (scale.labels[parent.level] ?? "")
                    color: parent.entry ? KanteStyle.pictureInk(parent.entry.color) : KanteStyle.falseColorInk
                    font: scale._font
                }
            }
        }
    }
}
