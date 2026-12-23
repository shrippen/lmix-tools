import QtQuick
import "."

/**
 * The look of a lifted tile (drag and drop): cyan frame, tint and a square handle bottom right.
 * Fill the tile with it and show it while the tile is picked (`KanteTile.picked`, `KanteBento`).
 */
Rectangle {
    color: KanteStyle.tint(KanteStyle.focusColor, 0.14)
    border.width: 2
    border.color: KanteStyle.focusColor

    Rectangle {
        width: KanteStyle.unit(10)
        height: width
        anchors.right: parent.right
        anchors.bottom: parent.bottom
        anchors.margins: 2
        color: KanteStyle.focusColor
    }
}
