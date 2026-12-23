pragma ComponentBehavior: Bound
import QtQuick
import "."

/**
 * False colour over a camera picture (for Klappe Companion's greenscreen meter): a coarse grid of
 * cells, each coloured by how far it is from the reference, in stops. Lay it over the picture at
 * the picture's size and put a KanteFalseColorScale beside it; without one the colours say nothing.
 *
 *   level  0      1        2      3        4
 *          under  a little on     a little over
 *        ──────┼────────┼──────┼────────┼──────▶ stops
 *           -limit  -tolerance +tolerance +limit
 *
 *   values      one entry per cell, row by row: stops from the reference; null: not measured, the
 *               picture shows through
 *   columns     cells per row
 *   tolerance   up to this far is "on" (default a third of a stop)
 *   limit       further than this is "under" or "over" (default one stop)
 *   strength    opacity of the cells, 0 to 1
 *   current     the cell a tap marked, -1 for none; a second tap takes the mark away. While the
 *               mouse is over the picture, the cell under it is marked instead
 *   shown       the cell whose value shows in the picture and is read out: the hovered or `current`
 *   formatter   function (value) -> string for that value; default to a tenth
 *   accessibleName   what a screen reader calls the picture; the value follows as its description
 *
 * The colours are the same in every theme: the ground is a picture, not a page.
 */
Item {
    id: field

    property var values: []
    property int columns: 1
    property real tolerance: 1 / 3
    property real limit: 1
    property real strength: 0.85
    property int current: -1
    property var formatter: value => {
        // The sign of what is shown: −0.04 is "±0.0".
        const tenth = Math.round(value * 10)
        return (tenth > 0 ? "+" : tenth < 0 ? "−" : "±") + (Math.abs(tenth) / 10).toFixed(1)
    }
    property string accessibleName: ""

    readonly property var _cells: values ?? []
    // Apart from `current`: Qt sends a hover for a finger too, while the picture under it runs.
    property int _hovered: -1
    readonly property int shown: _hovered >= 0 ? _hovered : current
    readonly property int rows: columns > 0 ? Math.ceil(_cells.length / columns) : 0
    readonly property real cellWidth: columns > 0 ? width / columns : 0
    readonly property real cellHeight: rows > 0 ? height / rows : 0

    /** The level of a value, 0 to 4; -1 for a cell without one. */
    function levelOf(value) {
        if (value === null || value === undefined || isNaN(value)) {
            return -1
        }
        // A value that shows as the bound is the bound: 0.1 + 0.2 is not "over 0.3".
        const far = Math.abs(value) - 1e-6
        if (far <= field.tolerance) {
            return 2
        }
        if (value < 0) {
            return far <= field.limit ? 1 : 0
        }
        return far <= field.limit ? 3 : 4
    }

    /** The cell at a point of the item, -1 outside. */
    function cellAt(x, y) {
        const column = Math.floor(x / field.cellWidth)
        const row = Math.floor(y / field.cellHeight)
        if (column < 0 || column >= field.columns || row < 0 || row >= field.rows) {
            return -1
        }
        const index = row * field.columns + column
        return index < field._cells.length ? index : -1
    }

    Accessible.role: Accessible.Graphic
    Accessible.name: field.accessibleName
    Accessible.description: mark.visible ? label.text : ""

    // Flat rectangles of one colour: the scene graph draws them in one go, several times a second.
    Item {
        anchors.fill: parent
        opacity: field.strength

        Repeater {
            model: field.columns * field.rows

            Rectangle {
                required property int index
                readonly property int column: index % field.columns
                readonly property int row: Math.floor(index / field.columns)
                readonly property int level: field.levelOf(field._cells[index])

                // Whole pixels, so no line shows between two cells.
                x: Math.round(column * field.cellWidth)
                y: Math.round(row * field.cellHeight)
                width: Math.round((column + 1) * field.cellWidth) - x
                height: Math.round((row + 1) * field.cellHeight) - y
                visible: level >= 0
                color: level >= 0 ? KanteStyle.falseColor(level) : "transparent"
            }
        }
    }

    Rectangle {
        id: mark

        objectName: "kanteFalseColorMark"
        readonly property var value: field.shown >= 0 ? field._cells[field.shown] : null

        visible: field.levelOf(value) >= 0
        x: (field.shown % Math.max(1, field.columns)) * field.cellWidth
        y: Math.floor(field.shown / Math.max(1, field.columns)) * field.cellHeight
        width: field.cellWidth
        height: field.cellHeight
        color: "transparent"
        border.width: KanteStyle.lineWidth
        border.color: KanteStyle.stageColor

        // The value above the cell, below it at the top edge, and never outside the picture.
        Rectangle {
            readonly property real wanted: (parent.width - width) / 2

            x: Math.max(-mark.x, Math.min(wanted, field.width - mark.x - width))
            y: mark.y >= height + KanteStyle.unit(4) ? -height - KanteStyle.unit(4) : parent.height + KanteStyle.unit(4)
            width: label.implicitWidth + 2 * KanteStyle.unit(8)
            height: label.implicitHeight + 2 * KanteStyle.unit(4)
            color: KanteStyle.stageColor

            Text {
                id: label

                objectName: "kanteFalseColorValue"
                anchors.centerIn: parent
                text: mark.visible ? field.formatter(mark.value) : ""
                color: KanteStyle.stageTextColor
                font: KanteStyle.monoFont(KanteStyle.defaultFont.pointSize, true)
            }
        }
    }

    HoverHandler {
        acceptedDevices: PointerDevice.Mouse | PointerDevice.TouchPad
        onPointChanged: field._hovered = hovered ? field.cellAt(point.position.x, point.position.y) : -1
        onHoveredChanged: {
            if (!hovered) {
                field._hovered = -1
            }
        }
    }
    TapHandler {
        acceptedDevices: PointerDevice.TouchScreen | PointerDevice.Stylus
        onTapped: point => {
            const cell = field.cellAt(point.position.x, point.position.y)
            field.current = cell === field.current ? -1 : cell
        }
    }
}
