import QtQuick
import QtQuick.Controls as QQC2
import "."

/**
 * Scale bar (Kante 1.86, for Klappe): a bar with end ticks and the length it stands for, such
 * as "1 m" at the corner of a floor plan. The app gives the scale; the bar picks the longest
 * round length from `lengths` that is not wider than `targetWidth` and draws it that wide.
 *
 *   pixelsPerUnit   pixels in one unit of length (one metre), at the current zoom; <= 0: nothing
 *   lengths         the round lengths to pick from, ascending, in units (default 0.1 to 50)
 *   targetWidth     the widest the bar may get, in px (default `KanteStyle.unit(120)`)
 *   unit            the unit's sign (default "m")
 *   formatter       function (length, unit) giving the label; default: the length in the
 *                   locale's decimal separator and the unit ("0,5 m")
 *   locale          the locale of the default label (default `Qt.locale()`)
 *   length          the length picked, in units (0: none fits)
 *
 * Shorter than every entry of `lengths` at the target width: the smallest one is drawn, even
 * if it is wider than `targetWidth`, so a bar always shows. The ink is `mutedTextColor`, the label in the mono face.
 */
Item {
    id: bar

    property real pixelsPerUnit: 0
    property var lengths: [0.1, 0.2, 0.5, 1, 2, 5, 10, 20, 50]
    property real targetWidth: KanteStyle.unit(120)
    property string unit: "m"
    property var formatter: null
    property var locale: Qt.locale()

    readonly property real length: {
        if (pixelsPerUnit <= 0 || lengths.length === 0) {
            return 0
        }
        let best = lengths[0]
        for (const l of lengths) {
            if (l * pixelsPerUnit <= targetWidth) {
                best = l
            }
        }
        return best
    }
    readonly property int maxDecimals: 6
    readonly property real barWidth: length * pixelsPerUnit
    readonly property string label: {
        if (length <= 0) {
            return ""
        }
        if (formatter) {
            return formatter(length, unit)
        }
        // As many decimals as the length needs, so no trailing zeros appear in any locale:
        // 0.5 -> "0,5", 1 -> "1", 0.125 -> "0,125".
        let decimals = 0
        while (decimals < maxDecimals && Math.abs(Number(length.toFixed(decimals)) - length) > 1e-9) {
            decimals++
        }
        const n = Number(length).toLocaleString(locale, "f", decimals)
        return n + " " + unit
    }

    visible: length > 0
    Accessible.role: Accessible.StaticText
    Accessible.name: label
    implicitWidth: Math.max(barWidth, text.implicitWidth)
    implicitHeight: text.implicitHeight + KanteStyle.unit(4) + tickHeight

    readonly property real tickHeight: KanteStyle.unit(6)

    // Figures in the mono face, not in capitals: "1 m" must not read "1 M".
    QQC2.Label {
        id: text
        x: 0
        y: 0
        text: bar.label
        font: KanteStyle.monoFont(KanteStyle.labelFont().pointSize, false)
        color: KanteStyle.mutedTextColor
    }

    // The bar with a tick at each end.
    Rectangle {
        x: 0
        y: bar.height - 1
        width: bar.barWidth
        height: 1
        color: KanteStyle.mutedTextColor
    }
    Rectangle {
        x: 0
        y: bar.height - bar.tickHeight
        width: 1
        height: bar.tickHeight
        color: KanteStyle.mutedTextColor
    }
    Rectangle {
        x: bar.barWidth - 1
        y: bar.height - bar.tickHeight
        width: 1
        height: bar.tickHeight
        color: KanteStyle.mutedTextColor
    }
}
