import QtQuick
import "."

/**
 * A hatched area (Kante 1.87, from klang): diagonal lines on a plain ground, for a share that is
 * not data but a remainder or a gap: the open rest of a sum, "unknown", "not available", the part
 * of a layer nothing fills. The web twin is `i.rest` in `.sumbar` and `.legend` (1.48).
 *   color       the lines; KanteStyle.frameColor (the web's --bg2) by default
 *   background  the ground between them, transparent by default
 *   step        width of a line and of the gap between two, KanteStyle.hatchStep (the web's
 *               --line-hatch, 6 px); half of it for a small area such as a legend key
 *   framed      a one pixel frame in `color` (as the web legend key); default false
 * The lines rise to the right ("/"), as the web's -45deg gradient. Set the size like any item;
 * the lines are drawn in a KanteCanvas and follow the style. A pattern, never the only sign: name
 * the share beside it (a legend, a label). Kante, Kante Light and System draw the same.
 */
Item {
    id: hatch

    property color color: KanteStyle.frameColor
    property color background: "transparent"
    property real step: KanteStyle.hatchStep
    property bool framed: false

    implicitWidth: KanteStyle.unit(64)
    implicitHeight: KanteStyle.unit(12)

    Rectangle {
        anchors.fill: parent
        color: hatch.background
    }

    KanteCanvas {
        id: canvas
        anchors.fill: parent
        repaintOn: [hatch.color, hatch.step, hatch.framed, width, height]

        onPaint: {
            const ctx = getContext("2d")
            ctx.reset()
            if (hatch.step <= 0) {
                return
            }
            ctx.strokeStyle = hatch.color
            ctx.lineWidth = hatch.step

            // A line of width `step` every 2 * step across: along x that is step * 2 * sqrt(2).
            const run = height
            const period = hatch.step * 2 * Math.SQRT2
            ctx.beginPath()
            for (let x = -run; x < width + run; x += period) {
                ctx.moveTo(x, height + hatch.step)
                ctx.lineTo(x + run + 2 * hatch.step, -hatch.step)
            }
            ctx.stroke()

            if (hatch.framed) {
                const w = KanteStyle.borderWidth
                ctx.lineWidth = w
                ctx.strokeRect(w / 2, w / 2, width - w, height - w)
            }
        }
    }
}
