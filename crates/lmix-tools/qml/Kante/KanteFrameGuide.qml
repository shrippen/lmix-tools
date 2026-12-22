import QtQuick
import "."

/**
 * Frame lines for an aspect ratio over a picture (Klappe Companion's camera monitor): the area
 * outside the target frame is dimmed, the frame's border is drawn in the accent colour with a
 * label in its top right corner and a small mark at its centre. Lay it over the picture.
 *
 *   ratio 2.39 on a 4:3 picture          ratio 1 on a 4:3 picture
 *   ┌────────────────────────┐          ┌──────┬────────┬──────┐
 *   │░░░░░░░░░░░░░░░░░░░░░░░░│          │░░░░░░│        │░░░░░░│
 *   ├──────────────── 2,39:1─┤          │░░░░░░│ 1 : 1  │░░░░░░│
 *   │          +             │          │░░░░░░│   +    │░░░░░░│
 *   ├────────────────────────┤          │░░░░░░│        │░░░░░░│
 *   │░░░░░░░░░░░░░░░░░░░░░░░░│          └──────┴────────┴──────┘
 *   └────────────────────────┘
 *
 *   ratio         width / height of the target frame (2.39); 0 or less: nothing is drawn
 *   sourceRatio   width / height of the picture underneath (default 4/3): the picture is the
 *                 largest rectangle of that ratio, centred in the item
 *   label         the text in the corner, such as "2,39 : 1"
 *   picture, frame   the two rectangles, in the item's coordinates
 *
 * Only draws: no input reaches it.
 */
Item {
    id: guide

    property real ratio: 0
    property real sourceRatio: 4 / 3
    property string label: ""

    readonly property rect picture: fit(sourceRatio, Qt.rect(0, 0, width, height))
    readonly property rect frame: ratio > 0 ? fit(ratio, picture) : Qt.rect(0, 0, 0, 0)
    readonly property bool _shown: ratio > 0 && frame.width > 0 && frame.height > 0
    readonly property color _dim: Qt.alpha(KanteStyle.stageColor, 0.6)
    readonly property real _markSize: KanteStyle.unit(8)

    /** The largest rectangle of `r` (width / height) centred in `box`. */
    function fit(r, box) {
        if (!(r > 0) || box.width <= 0 || box.height <= 0) {
            return Qt.rect(0, 0, 0, 0)
        }
        const w = Math.min(box.width, box.height * r)
        const h = w / r
        return Qt.rect(box.x + (box.width - w) / 2, box.y + (box.height - h) / 2, w, h)
    }

    Accessible.role: Accessible.Graphic
    Accessible.name: guide.label

    // The dimmed area: four rectangles around the frame, over the whole item.
    Rectangle {
        visible: guide._shown
        width: guide.width
        height: guide.frame.y
        color: guide._dim
    }
    Rectangle {
        visible: guide._shown
        y: guide.frame.y + guide.frame.height
        width: guide.width
        height: guide.height - y
        color: guide._dim
    }
    Rectangle {
        visible: guide._shown
        y: guide.frame.y
        width: guide.frame.x
        height: guide.frame.height
        color: guide._dim
    }
    Rectangle {
        visible: guide._shown
        x: guide.frame.x + guide.frame.width
        y: guide.frame.y
        width: guide.width - x
        height: guide.frame.height
        color: guide._dim
    }

    Rectangle {
        objectName: "kanteFrameGuideBorder"
        visible: guide._shown
        x: guide.frame.x
        y: guide.frame.y
        width: guide.frame.width
        height: guide.frame.height
        color: "transparent"
        border.width: KanteStyle.lineWidth
        border.color: KanteStyle.accentColor
    }
    Text {
        objectName: "kanteFrameGuideLabel"
        visible: guide._shown && text !== ""
        x: guide.frame.x + guide.frame.width - width - KanteStyle.unit(6)
        y: guide.frame.y + KanteStyle.unit(4)
        text: guide.label
        color: KanteStyle.accentColor
        font: KanteStyle.monoFont(KanteStyle.smallFont.pointSize, true)
    }

    // The centre mark: a small cross.
    Rectangle {
        visible: guide._shown
        x: guide.frame.x + (guide.frame.width - guide._markSize * 2) / 2
        y: guide.frame.y + (guide.frame.height - height) / 2
        width: guide._markSize * 2
        height: KanteStyle.borderWidth
        color: KanteStyle.accentColor
    }
    Rectangle {
        visible: guide._shown
        x: guide.frame.x + (guide.frame.width - width) / 2
        y: guide.frame.y + (guide.frame.height - guide._markSize * 2) / 2
        width: KanteStyle.borderWidth
        height: guide._markSize * 2
        color: KanteStyle.accentColor
    }
}
