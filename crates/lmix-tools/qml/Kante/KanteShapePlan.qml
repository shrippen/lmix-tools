import QtQuick
import QtQuick.Shapes
import "."

/**
 * What KanteShapeCanvas draws, without input or captions (Kante 1.86): the ground, the grid and
 * the shapes, in Qt's scene graph. Shapes take the same entries as KanteShapeCanvas.shapes; the
 * canvas hands on its view (`zoom`, `panX`, `panY`) and the plan's size and grid.
 *
 * Every shape is a fill, a selection frame and a line (ShapePath) in model units, inside one
 * layer that a pan only moves and a zoom only scales: the graphics card transforms the plan,
 * nothing is drawn again. A path is written only when its shape object is new, or a zoom changes
 * what is set in pixels (widths below a pixel, dashes, frames). A changed shape must be a new
 * object; an app that keeps the unchanged ones pays for the changed ones only.
 *
 *   plan (x: panX, y: panY, scale: zoom) ─ edge (Shape)
 *                                        ─ runs: a Shape per 25 shapes between images, an Image per image
 *   grid: one pixel Rectangles in view pixels, sharp as the canvas drew them
 */
Item {
    id: root

    property var shapes: []
    property real zoom: 1
    property real panX: 0
    property real panY: 0
    property real contentWidth: 0
    property real contentHeight: 0
    property real gridStep: 0

    clip: true

    readonly property real _minGridGap: KanteStyle.unit(6)
    readonly property real _tintAlpha: 0.2
    readonly property real _gridAlpha: 0.3

    // The theme and the font give the paths new colours.
    readonly property var _look: [KanteStyle.backgroundColor, KanteStyle.textColor, KanteStyle.mutedTextColor,
        KanteStyle.accentColor, KanteStyle.focusColor, KanteStyle.warningColor, KanteStyle.ruleColor,
        KanteStyle.smallFont]
    on_LookChanged: {
        for (let i = 0; i < runRepeater.count; i++) {
            runRepeater.itemAt(i).drawn = []
        }
        _syncAll()
    }

    // The shapes in runs between images, so an image lies between the shapes as drawn in order:
    // [{ from, to }, { image: n }, …]. The repeater's model only counts them and grows or shrinks
    // at the end, so a run keeps its items and paths when its shapes or the number of runs change. A run holds at most `_runSize` shapes: a Shape measures all
    // its paths on every change of one, so its cost grows with the square of their number.
    readonly property int _runSize: 25
    property var _runs: []
    function _splitRuns() {
        const runs = []
        let from = 0
        for (let n = 0; n <= shapes.length; n++) {
            const image = n < shapes.length && shapes[n].kind === "image"
            if (n - from === _runSize || (image || n === shapes.length) && n > from) {
                runs.push({ from: from, to: n })
                from = n
            }
            if (image) {
                runs.push({ image: n })
                from = n + 1
            }
        }
        _runs = runs
        while (runCount.count < runs.length) {
            runCount.append({})
        }
        if (runCount.count > runs.length) {
            runCount.remove(runs.length, runCount.count - runs.length)
        }
    }
    ListModel { id: runCount }

    // The frame of a selected shape in pixels, and dashes in stroke widths.
    readonly property real _frame: KanteStyle.unit(2)
    readonly property var _dashes: ({ dashed: [KanteStyle.unit(8), KanteStyle.unit(5)], dotted: [KanteStyle.unit(2), KanteStyle.unit(4)] })

    // The SVG path of a shape in model units; "" for one that draws nothing.
    function _svg(s) {
        const pts = s.points || []
        if (s.kind === "circle") {
            if (pts.length < 2) {
                return ""
            }
            const r = s.radius || 0
            return "M" + (pts[0] + r) + " " + pts[1] + "A" + r + " " + r + " 0 1 0 " + (pts[0] - r) + " " + pts[1]
                 + "A" + r + " " + r + " 0 1 0 " + (pts[0] + r) + " " + pts[1] + "Z"
        }
        if (pts.length < 4) {
            return ""
        }
        let d = "M" + pts[0] + " " + pts[1]
        for (let i = 2; i + 1 < pts.length; i += 2) {
            d += "L" + pts[i] + " " + pts[i + 1]
        }
        return s.kind === "polygon" ? d + "Z" : d
    }

    // How a stroke is set: below one pixel on screen, or a frame `extraPx` wider, it is cosmetic
    // (that many pixels at any zoom). Dashes are counted in stroke widths, as the canvas drew them;
    // only the curve renderer scales a cosmetic one with the plan, so `unit` takes that back.
    function _stroke(widthModel, extraPx, curve) {
        const cosmetic = widthModel * zoom < 1 || extraPx > 0
        const width = cosmetic ? Math.max(1, widthModel * zoom) + extraPx : widthModel
        return { cosmetic: cosmetic, width: width, unit: cosmetic && curve ? zoom : 1 }
    }

    // Writes shape `s` into its three paths, in the canvas' order: the fill, the focus frame of a
    // selected shape, the line. A path a shape does not need stays empty.
    function _write(paths, s, curve) {
        const [area, frame, path] = paths
        const svg = _svg(s)
        const alpha = Number.isFinite(s.opacity) ? Math.max(0, Math.min(1, s.opacity)) : 1
        const color = KanteStyle.namedColor(s.label)
        const filled = s.fill === "solid" || s.fill === "tint"

        area.svg = filled ? svg : ""
        if (filled) {
            area.fillColor = Qt.alpha(color, color.a * alpha * (s.fill === "tint" ? _tintAlpha : 1))
        }

        const selected = s.selected === true && svg !== ""
        frame.svg = selected ? svg : ""
        if (selected) {
            frame.strokeColor = Qt.alpha(KanteStyle.focusColor, KanteStyle.focusColor.a * alpha)
            frame.strokeWidth = _stroke(s.width || 0, 2 * _frame, curve).width
        }

        const line = _stroke(s.width || 0, 0, curve)
        const dash = _dashes[s.stroke]
        path.svg = svg
        path.strokeColor = Qt.alpha(color, color.a * alpha)
        path.cosmeticStroke = line.cosmetic
        path.strokeWidth = line.width
        path.strokeStyle = dash ? ShapePath.DashLine : ShapePath.SolidLine
        if (dash) {
            path.dashPattern = dash.map(v => v / line.unit)
        }
    }

    // Writes a run's shapes into its pool of paths, three per shape, skipping a shape object written
    // there before. The pool only grows; new paths are written before they join the Shape, which
    // then measures them once (setting its whole path list took 116 ms for 610 shapes). Paths left
    // over draw nothing.
    function _syncRun(run) {
        if (!run) {
            return
        }
        // An image run misses the zooms: its shapes are written anew when they come back.
        if (run.from < 0) {
            run.drawn = []
            return
        }
        const n = run.to - run.from
        const pool = run.pool
        const old = pool.length
        while (pool.length < 3 * n) {
            pool.push(fillComponent.createObject(run.shape), pathComponent.createObject(run.shape),
                      pathComponent.createObject(run.shape))
        }
        const curve = run.shape.rendererType === Shape.CurveRenderer
        const drawn = run.drawn
        for (let i = 0; i < n; i++) {
            const s = shapes[run.from + i]
            if (drawn[i] !== s) {
                _write(pool.slice(3 * i, 3 * i + 3), s, curve)
                drawn[i] = s
            }
        }
        for (let i = 3 * n; i < pool.length; i++) {
            pool[i].svg = ""
        }
        drawn.length = n
        for (let i = old; i < pool.length; i++) {
            run.shape.data.push(pool[i])
        }
    }
    function _syncAll() {
        _splitRuns()
        for (let i = 0; i < runRepeater.count; i++) {
            _syncRun(runRepeater.itemAt(i))
        }
    }
    // A zoom rewrites only what is set in pixels: shapes with a width, dashes, selection frames.
    function _syncZoom() {
        for (let i = 0; i < runRepeater.count; i++) {
            const run = runRepeater.itemAt(i)
            if (!run || run.from < 0) {
                continue
            }
            const curve = run.shape.rendererType === Shape.CurveRenderer
            for (let k = run.from; k < run.to; k++) {
                const s = shapes[k]
                if (s.width > 0 || _dashes[s.stroke] || s.selected === true) {
                    _write(run.pool.slice(3 * (k - run.from), 3 * (k - run.from) + 3), s, curve)
                }
            }
        }
    }

    // The grid lines in view, each a one pixel wide rectangle on the pixel grid, as the canvas drew
    // them (sharp; a crossing is darker): { x0, x1, y0, y1 } of the plan's part of the view in
    // pixels and the first and last column and row; null when there is no grid to draw.
    readonly property var _gridSpan: {
        const step = gridStep * zoom
        if (gridStep <= 0 || step < _minGridGap) {
            return null
        }
        const x0 = Math.max(0, panX)
        const x1 = Math.min(width, panX + contentWidth * zoom)
        const y0 = Math.max(0, panY)
        const y1 = Math.min(height, panY + contentHeight * zoom)
        if (x0 > x1 || y0 > y1) {
            return null
        }
        const nx = Math.floor(contentWidth / gridStep + 1e-9)
        const ny = Math.floor(contentHeight / gridStep + 1e-9)
        return { x0: x0, x1: x1, y0: y0, y1: y1,
                 ix0: Math.max(0, Math.floor((x0 - panX) / step) - 1), ix1: Math.min(nx, Math.ceil((x1 - panX) / step) + 1),
                 iy0: Math.max(0, Math.floor((y0 - panY) / step) - 1), iy1: Math.min(ny, Math.ceil((y1 - panY) / step) + 1) }
    }
    readonly property color _gridColor: Qt.alpha(KanteStyle.ruleColor, _gridAlpha)

    component Line: ShapePath {
        property alias svg: svgPath.path
        cosmeticStroke: true
        strokeWidth: 1
        fillColor: "transparent"
        joinStyle: ShapePath.RoundJoin
        capStyle: ShapePath.RoundCap
        PathSvg { id: svgPath }
    }
    Component { id: pathComponent; Line {} }
    Component {
        id: fillComponent
        ShapePath {
            property alias svg: fillPath.path
            strokeWidth: -1
            PathSvg { id: fillPath }
        }
    }

    Rectangle {
        anchors.fill: parent
        color: KanteStyle.backgroundColor
    }

    Repeater {
        model: root._gridSpan ? root._gridSpan.ix1 - root._gridSpan.ix0 + 1 : 0
        Rectangle {
            required property int index
            x: Math.round(root.panX + (root._gridSpan.ix0 + index) * root.gridStep * root.zoom)
            y: root._gridSpan.y0
            width: 1
            height: root._gridSpan.y1 - root._gridSpan.y0
            color: root._gridColor
        }
    }
    Repeater {
        model: root._gridSpan ? root._gridSpan.iy1 - root._gridSpan.iy0 + 1 : 0
        Rectangle {
            required property int index
            x: root._gridSpan.x0
            y: Math.round(root.panY + (root._gridSpan.iy0 + index) * root.gridStep * root.zoom)
            width: root._gridSpan.x1 - root._gridSpan.x0
            height: 1
            color: root._gridColor
        }
    }

    Item {
        id: plan
        objectName: "plan"
        x: root.panX
        y: root.panY
        scale: root.zoom
        transformOrigin: Item.TopLeft

        Shape {
            preferredRendererType: Shape.CurveRenderer
            Line {
                svg: "M0 0H" + root.contentWidth + "V" + root.contentHeight + "H0Z"
                strokeColor: KanteStyle.ruleColor
                joinStyle: ShapePath.MiterJoin
            }
        }

        Repeater {
            id: runRepeater
            model: runCount

            Item {
                id: run
                objectName: "run"

                required property int index
                readonly property var modelData: root._runs[index] ?? ({ image: -1 })
                readonly property int from: modelData.image === undefined ? modelData.from : -1
                readonly property int to: modelData.image === undefined ? modelData.to : -1
                property var pool: []
                // The shape objects last written, per slot: an unchanged one is skipped.
                property var drawn: []
                readonly property alias shape: runShape

                Shape {
                    id: runShape
                    visible: run.modelData.image === undefined
                    preferredRendererType: Shape.CurveRenderer
                    onRendererTypeChanged: {
                        run.drawn = []
                        root._syncRun(run)
                    }
                }

                // An image: top left corner and size in model units, turned about the corner.
                Image {
                    readonly property var s: run.modelData.image !== undefined ? root.shapes[run.modelData.image] ?? ({}) : ({})
                    // Its own flag, not `visible`, which a hidden page clears: the image stays loaded.
                    readonly property bool shown: run.modelData.image !== undefined && !!s.source && (s.points || []).length >= 2
                    visible: shown
                    source: shown ? s.source : ""
                    x: shown ? s.points[0] : 0
                    y: shown ? s.points[1] : 0
                    width: s.width || 0
                    height: s.height || 0
                    rotation: s.rotation || 0
                    transformOrigin: Item.TopLeft
                    opacity: Number.isFinite(s.opacity) ? Math.max(0, Math.min(1, s.opacity)) : 1
                    smooth: true
                    mipmap: true
                    asynchronous: true
                }

                Component.onCompleted: {
                    if (from >= 0) {
                        root._syncRun(run)
                    }
                }
            }
        }
    }

    onShapesChanged: _syncAll()
    onZoomChanged: _syncZoom()
}
