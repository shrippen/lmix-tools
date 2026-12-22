pragma ComponentBehavior: Bound
import QtQuick
import "."

/**
 * Waveform of a picture (for Klappe Companion's greenscreen meter), as on a camera monitor: per
 * column of the picture how dark, how bright and how bright in the middle it is, over a target
 * band. It shows at a glance where along the wall light is missing.
 *
 *      +1 ┤          ▒▒▒
 *    +0,5 ┤▁▁▁▁▁▁▁▁▁▒▒━━▒▒▁▁▁  bandTo
 *       0 ┤▒▒━━━━━━━━▒▒  ▒━━▒
 *    −0,5 ┤━━▒▒▔▔▔▔▔▔▔▔▔▔▔▔▔━━  bandFrom
 *      −1 ┤▒▒
 *          left … right of the picture
 *
 *   model           per column {low, mid, high}, or null (nothing measured there)
 *   minValue, maxValue   ends of the axis (default −2 and 2); what lies outside shows at the edge
 *   bandFrom, bandTo     the target band; the same value twice: none
 *   ticks           values with a line and a label; one outside the axis is left out
 *   formatter       function (value) -> string for the labels
 *   yTitle, xTitle  what the axes are, always set both
 *   traceSource     url of an image drawn as the trace in place of `model` (the app draws it, e.g.
 *                   through an image provider); band, ticks and titles stay
 *   panes           names of the panes, e.g. ["R", "G", "B"] for an RGB parade: the plot is split
 *                   into equal columns with a thin rule between, each named in its colour (R, G, B
 *                   in theirs, any other name in the stage's text colour); [] is one pane
 *   groundOpacity   0 to 1, the ground behind the trace; below 1 what lies under the component
 *                   shows through (a waveform over the live picture)
 *
 * It lies on the dark stage in every theme, like the picture it belongs to.
 */
Rectangle {
    id: wave

    property var model: []
    property real minValue: -2
    property real maxValue: 2
    property real bandFrom: 0
    property real bandTo: 0
    property var ticks: [-1, 0, 1]
    property var formatter: value => (value > 0 ? "+" : value < 0 ? "−" : "") + Math.abs(value)
    property string yTitle: ""
    property string xTitle: ""
    property url traceSource: ""
    property var panes: []
    property real groundOpacity: 1

    readonly property font _font: KanteStyle.monoFont(KanteStyle.smallFont.pointSize, false)

    readonly property var _columns: model ?? []
    readonly property var _panes: panes ?? []
    readonly property var _ticks: (ticks ?? []).filter(t => t >= minValue && t <= maxValue)

    /** Height of a value in the plot, from its top; cut to the plot. */
    function yOf(value) {
        const part = (wave.maxValue - value) / (wave.maxValue - wave.minValue)
        return Math.max(0, Math.min(1, part)) * plot.height
    }

    /** The colour a pane's name is written in. */
    function paneColor(name) {
        return KanteStyle.scopeColor(name === "R" || name === "G" || name === "B" ? name : "")
    }

    implicitWidth: KanteStyle.unit(360)
    implicitHeight: KanteStyle.unit(200)
    color: Qt.alpha(KanteStyle.stageColor, Math.max(0, Math.min(1, groundOpacity)))
    Accessible.role: Accessible.Chart
    Accessible.name: [wave.yTitle, wave.xTitle].filter(t => t !== "").join(", ")

    TextMetrics {
        id: widest

        font: wave._font
        text: wave._ticks.map(t => wave.formatter(t)).reduce((a, b) => b.length > a.length ? b : a, "")
    }
    Text {
        id: yName

        x: KanteStyle.unit(8)
        y: KanteStyle.unit(6)
        visible: text !== ""
        text: wave.yTitle
        color: KanteStyle.stageTextColor
        font: wave._font
    }
    Text {
        id: xName

        anchors.horizontalCenter: plot.horizontalCenter
        anchors.bottom: parent.bottom
        anchors.bottomMargin: KanteStyle.unit(6)
        visible: text !== ""
        text: wave.xTitle
        color: KanteStyle.stageTextColor
        font: wave._font
    }

    Item {
        id: plot

        objectName: "kanteWaveformPlot"
        anchors.fill: parent
        anchors.leftMargin: KanteStyle.unit(16) + widest.advanceWidth
        anchors.rightMargin: KanteStyle.unit(8)
        anchors.topMargin: yName.visible ? yName.height + KanteStyle.unit(14) : KanteStyle.unit(10)
        anchors.bottomMargin: xName.visible ? xName.height + KanteStyle.unit(14) : KanteStyle.unit(10)

        Rectangle {
            objectName: "kanteWaveformBand"
            visible: wave.bandFrom !== wave.bandTo
            width: parent.width
            y: wave.yOf(Math.max(wave.bandFrom, wave.bandTo))
            height: wave.yOf(Math.min(wave.bandFrom, wave.bandTo)) - y
            color: Qt.alpha(KanteStyle.scopeColor("band"), 0.25)
        }
        Repeater {
            model: wave._ticks

            Item {
                required property real modelData

                y: wave.yOf(modelData)
                width: plot.width

                Rectangle {
                    width: parent.width
                    height: KanteStyle.borderWidth
                    color: KanteStyle.stageTextColor
                    opacity: 0.3
                }
                Text {
                    anchors.right: parent.left
                    anchors.rightMargin: KanteStyle.unit(6)
                    anchors.verticalCenter: parent.top
                    text: wave.formatter(parent.modelData)
                    color: KanteStyle.stageTextColor
                    font: wave._font
                }
            }
        }
        Image {
            objectName: "kanteWaveformTrace"
            anchors.fill: parent
            visible: wave.traceSource.toString() !== ""
            source: wave.traceSource
            fillMode: Image.Stretch
            cache: false
        }
        Repeater {
            model: wave.traceSource.toString() === "" ? wave._columns.length : 0

            Item {
                id: column

                required property int index
                readonly property var entry: wave._columns[index] ?? null

                objectName: "kanteWaveformColumn"
                visible: entry !== null
                x: Math.round(index * plot.width / wave._columns.length)
                width: Math.round((index + 1) * plot.width / wave._columns.length) - x
                height: plot.height

                Rectangle {
                    width: parent.width
                    y: column.entry ? Math.min(wave.yOf(column.entry.high), plot.height - KanteStyle.lineWidth) : 0
                    height: column.entry ? Math.max(KanteStyle.lineWidth, wave.yOf(column.entry.low) - y) : 0
                    color: KanteStyle.stageTextColor
                    opacity: 0.35
                }
                Rectangle {
                    width: parent.width
                    y: column.entry ? Math.max(0, Math.min(plot.height - height, wave.yOf(column.entry.mid) - height / 2)) : 0
                    height: KanteStyle.lineWidth
                    color: KanteStyle.stageTextColor
                }
            }
        }
        // Panes: a rule between two, the name of each in its colour.
        Repeater {
            model: wave._panes

            Item {
                id: pane

                required property int index
                required property string modelData

                objectName: "kanteWaveformPane"
                x: Math.round(index * plot.width / wave._panes.length)
                width: Math.round((index + 1) * plot.width / wave._panes.length) - x
                height: plot.height

                Rectangle {
                    visible: pane.index > 0
                    width: KanteStyle.borderWidth
                    height: parent.height
                    color: KanteStyle.stageTextColor
                    opacity: 0.5
                }
                Text {
                    x: KanteStyle.unit(6)
                    y: KanteStyle.unit(4)
                    text: pane.modelData
                    color: wave.paneColor(pane.modelData)
                    font: KanteStyle.monoFont(KanteStyle.smallFont.pointSize, true)
                }
            }
        }
    }
}
