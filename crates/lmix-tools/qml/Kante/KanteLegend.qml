import QtQuick
import "."

/**
 * The legend of a chart (Kante 1.61, for Mitori): a key and a word per item, wrapping onto more
 * lines when narrow. Every visualisation without axes needs one, such as
 * the shares by level in a KanteProgressBar or the steps of a KanteHeatmap.
 *
 *   model   [{color, text}, …], drawn in this order; an item may carry `value` ("3"), shown
 *           before the word; `frame: false` (1.63) draws its key without the frame, a blank key
 *           for a blank place (as the gaps of a KanteHeatGrid)
 *   keySize the key, KanteStyle.swatchSize; square in the Kante style, round elsewhere (as
 *           markerRadius)
 *   marker  the shape of every key (1.87, from klang): "fill" (default, a filled key), "ring" (an
 *           outline in the item's colour, for a range or a hollow point on a chart) or "line"
 *           (a short line, for a line series); an item overrides it with its own `marker`, so
 *           one legend can tell a ring from a filled point; "hatch" draws the key as a small
 *           KanteHatch in the item's colour, for the rest or the unknown share
 * A word longer than the legend is wide wraps under its key. Wrapped lines are balanced: the legend
 * takes the narrowest width that needs no more lines, so the last line does not hold one item
 * alone (five keys: 3 + 2, not 4 + 1).
 *
 * Screen readers hear each item as "value text".
 */
Flow {
    id: legend

    property var model: []
    property real keySize: KanteStyle.swatchSize
    property string marker: "fill"

    // A line key is this many key sizes long.
    readonly property real lineKeyScale: 1.5

    // The items' widths, kept by _measure(); the free width goes to the end of the lines.
    property var _itemWidths: []
    readonly property real _slack: width > 0 ? width - _balancedWidth() : 0

    spacing: KanteStyle.unit(12)
    leftPadding: effectiveLayoutDirection === Qt.RightToLeft ? _slack : 0
    rightPadding: effectiveLayoutDirection === Qt.RightToLeft ? 0 : _slack

    // The lines a Flow `room` wide fills with the items, as Flow wraps them.
    function _lineCount(room) {
        let lines = 1
        let x = 0
        for (const w of _itemWidths) {
            if (x > 0 && x + w > room) {
                lines++
                x = 0
            }
            x += w + spacing
        }
        return lines
    }

    // The narrowest width of a run of items that needs no more lines than the whole width.
    function _balancedWidth() {
        const lines = _lineCount(width)
        if (lines <= 1) {
            return width
        }
        let best = width
        for (let i = 0; i < _itemWidths.length; i++) {
            let run = -spacing
            for (let j = i; j < _itemWidths.length; j++) {
                run += _itemWidths[j] + spacing
                if (run >= best) {
                    break
                }
                // Half a pixel more, so rounding does not wrap an item that fits.
                if (_lineCount(run + 0.5) === lines) {
                    best = run + 0.5
                }
            }
        }
        return best
    }

    function _measure() {
        const widths = []
        for (let i = 0; i < items.count; i++) {
            const item = items.itemAt(i)
            if (!item) {
                return
            }
            widths.push(item.implicitWidth)
        }
        _itemWidths = widths
    }

    Repeater {
        id: items

        model: legend.model
        onItemAdded: legend._measure()
        onItemRemoved: legend._measure()

        delegate: Row {
            id: item
            required property var modelData
            onImplicitWidthChanged: legend._measure()
            readonly property string mark: modelData.marker || legend.marker
            readonly property color tone: modelData.color || (mark === "hatch" ? KanteStyle.frameColor : KanteStyle.sunkenColor)
            readonly property string words: (modelData.value !== undefined ? modelData.value + " " : "") + (modelData.text || "")
            spacing: KanteStyle.unit(6)
            Accessible.role: Accessible.StaticText
            Accessible.name: words

            Rectangle {
                id: key
                objectName: "kanteLegendKey"
                anchors.verticalCenter: parent.verticalCenter
                readonly property bool isLine: item.mark === "line"
                readonly property bool isRing: item.mark === "ring"
                width: isLine ? legend.keySize * legend.lineKeyScale : legend.keySize
                height: isLine ? KanteStyle.lineWidth : legend.keySize
                radius: isLine ? 0 : KanteStyle.markerRadius > 0 ? width / 2 : 0
                readonly property bool isHatch: item.mark === "hatch"
                color: isRing || isHatch ? "transparent" : item.tone
                border.width: isRing ? KanteStyle.lineWidth : item.modelData.frame === false || isLine || isHatch ? 0 : KanteStyle.borderWidth
                border.color: isRing ? item.tone : KanteStyle.frameColor

                KanteHatch {
                    visible: key.isHatch
                    anchors.fill: parent
                    step: KanteStyle.hatchStep / 2
                    color: item.tone
                    framed: true
                }
            }
            Text {
                anchors.verticalCenter: parent.verticalCenter
                width: legend.width > 0 ? Math.min(implicitWidth, legend.width - key.width - item.spacing) : implicitWidth
                wrapMode: Text.Wrap
                text: item.words
                font: KanteStyle.smallFont
                color: KanteStyle.mutedTextColor
            }
        }
    }
}
