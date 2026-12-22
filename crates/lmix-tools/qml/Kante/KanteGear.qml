import QtQuick
import QtQuick.Shapes
import "."

/**
 * A gear: "settings live here". Drawn, so it needs no icon theme (Android has none).
 *   color  default the text colour
 */
Item {
    id: gear

    property color color: KanteStyle.textColor
    // The path is drawn on a square this wide.
    readonly property real grid: 24

    implicitWidth: KanteStyle.unit(24)
    implicitHeight: implicitWidth

    Shape {
        width: gear.grid
        height: gear.grid
        scale: Math.min(gear.width, gear.height) / gear.grid
        transformOrigin: Item.TopLeft
        preferredRendererType: Shape.CurveRenderer

        ShapePath {
            fillColor: gear.color
            strokeWidth: -1
            fillRule: ShapePath.OddEvenFill

            PathSvg { path: "M10.10 4.85 L10.24 1.75 L13.76 1.75 L13.90 4.85 L15.71 5.60 L18.00 3.51 L20.49 6.00 L18.40 8.29 L19.15 10.10 L22.25 10.24 L22.25 13.76 L19.15 13.90 L18.40 15.71 L20.49 18.00 L18.00 20.49 L15.71 18.40 L13.90 19.15 L13.76 22.25 L10.24 22.25 L10.10 19.15 L8.29 18.40 L6.00 20.49 L3.51 18.00 L5.60 15.71 L4.85 13.90 L1.75 13.76 L1.75 10.24 L4.85 10.10 L5.60 8.29 L3.51 6.00 L6.00 3.51 L8.29 5.60 Z M15.2 12 A3.2 3.2 0 1 0 8.8 12 A3.2 3.2 0 1 0 15.2 12 Z" }
        }
    }
}
