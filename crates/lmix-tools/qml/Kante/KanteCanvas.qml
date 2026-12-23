import QtQuick
import "."

/**
 * A Canvas that repaints itself when the style changes (Kante 1.87, from klang): switching the
 * kind (System, Kante, Kante Light) or between light and dark changes every KanteStyle colour,
 * and a plain Canvas keeps the old picture until it is asked to paint again. Draw in `onPaint`
 * with KanteStyle roles as before; there is no `requestPaint()` to wire to the style.
 *   repaintOn   values the picture depends on besides the style, e.g. `[model, hovered]`; a change
 *               of any of them repaints too
 * What the style repaints for: the kind, light or dark, every role colour a drawing reads
 * (text, accent, focus, card, sunken, frame, rule, ground, stage, the data colours) and the marker
 * radius. A drawing that reads Kirigami.Theme directly is not followed in System; read KanteStyle.
 */
Canvas {
    id: canvas

    property var repaintOn: []

    // Everything a drawing reads from the style; a change of one repaints.
    readonly property var _look: [KanteStyle.kind, KanteStyle.light, KanteStyle.textColor,
        KanteStyle.strongTextColor, KanteStyle.mutedTextColor, KanteStyle.disabledTextColor,
        KanteStyle.backgroundColor, KanteStyle.accentColor, KanteStyle.accentTextColor, KanteStyle.focusColor,
        KanteStyle.infoColor, KanteStyle.tagColor, KanteStyle.warningColor, KanteStyle.positiveTextColor,
        KanteStyle.negativeTextColor, KanteStyle.cardColor, KanteStyle.sunkenColor, KanteStyle.frameColor,
        KanteStyle.ruleColor, KanteStyle.selectionColor, KanteStyle.stageColor, KanteStyle.stageTextColor,
        KanteStyle.markerRadius, KanteStyle.borderWidth]

    on_LookChanged: requestPaint()
    onRepaintOnChanged: requestPaint()
}
