import QtQuick
import "."

/**
 * A pannable, zoomable vector view (Kante 1.81, for Klappe): plans drawn from data, such as a
 * floor plan in metres. Presentational: the app owns `shapes` and answers the signals.
 *
 *   contentWidth, contentHeight   size of the plan in model units (x right, y down)
 *   gridStep                      grid in model units, 0 = none; left out while the lines would
 *                                 be closer than a few pixels
 *   shapes     [{ kind, points, radius, width, label, stroke, fill, text, key, selected, opacity }]
 *     kind     "line" (2 points), "polyline", "polygon" (closed), "circle" (points [cx, cy], radius)
 *     points   [x0, y0, x1, y1, …] in model units
 *     width    stroke width in model units, 0 = hairline (always at least one pixel)
 *     label    a colour of KanteStyle.labels, or "text", "muted", "accent", "focus", "warning",
 *              "ground" (the app's background: a sign on a filled shape, such as a dot in a
 *              filled circle, reads in every label colour)
 *     stroke   "solid" (default), "dashed", "dotted": a dash is a mark, not only a colour
 *     fill     "none" (default), "solid", "tint" (the colour at a fifth of its strength)
 *     text     small caption beside the shape, always at the same size on screen. A "\n" starts
 *              a new line (spaced 1.25 font sizes); the canvas does not wrap, the app does.
 *     captionSize  font size of the caption in model units: the caption then scales with the
 *              zoom, like the shape, and is left out below 4 px. Default: the small font, fixed.
 *     textAnchor  "center" (default) or "topLeft": a polygon's caption starts at its top left
 *              corner, with a small margin, instead of at its centre
 *     textRotation  degrees, clockwise like an image's rotation (default 0): all lines of the caption
 *              are drawn rotated about the anchor. With textAnchor "topLeft" the anchor is the
 *              polygon's first point, its top left corner when the app lists the corners from there
 *              clockwise, so a card turned by an angle carries its caption turned by the same angle.
 *     opacity  0..1 (default 1): fades fill, stroke, selection frame and caption; not the hit test
 *     key      id given back by the signals; selected: framed wider in the focus colour
 *     Drawn in order, so the last shape is on top (and wins the hit test).
 *   Image     { kind: "image", source, points: [x, y], width, height, rotation, opacity, key }
 *             a background such as a scanned plan. source is an absolute url or path:
 *             loadImage resolves a relative one against Kante, so pass Qt.resolvedUrl(...);
 *             points is the top left corner and width, height the size, both in model units;
 *             rotation in degrees, clockwise, about the top left corner; opacity 0..1 (default 1).
 *             Drawn in order like any shape. Loaded on first use and shown when it arrives;
 *             a missing image draws nothing and is no error. It is background: the hit
 *             test never finds it (keyAt gives "" over it, shapeClicked and shapeDragged report
 *             what lies beneath, or empty ground), and it takes no label, fill, stroke or text.
 *   captionHalo  true outlines every caption in the theme's ground, so it reads over shapes (default false)
 *   zoom       pixels per model unit; writing it zooms about the middle of the view
 *   fitOnLoad  fit() when the view gets its size, until the view is panned or zoomed
 *   fit()      the whole plan in view, centred
 *   mapToModel(px, py), mapFromModel(x, y)    {x, y} between view pixels and model units
 *   keyAt(px, py)             key of the topmost shape under a pixel, "" for none
 *   shapeClicked(key, x, y)   click without drag; key "" on empty ground; x, y in model units
 *   shapeDoubleClicked(key, x, y)   double click, as shapeClicked (a click comes first)
 *   shapeHovered(key, x, y)   the pointer moved; key "" when it is over nothing
 *   editing    the left button edits instead of panning: a drag on a shape or on empty ground
 *              reports shapeDragged; pan stays on the middle button and with space held
 *   shapeDragged(key, fromX, fromY, x, y, done)   in editing, a left drag: key of the shape
 *              it began on ("" on empty ground), where it began and where it is now (model
 *              units); done on release. The app moves or draws; the canvas changes nothing.
 *
 * Hit test: inside a polygon or circle that has a fill, or within a few pixels of an outline,
 * line or polyline (an unfilled polygon is only hit at its edge, so a room does not hide what
 * lies in it). Pan: middle button, space held, or left button on empty ground. Zoom: wheel or
 * pinch about the pointer. Keyboard (the item takes Tab): plus and minus zoom, 0 fits, arrows pan.
 *
 * The shapes, grid and ground are drawn by KanteShapePlan in Qt's scene graph (since Kante 1.86,
 * needs Qt 6.11): a pan moves one layer, a zoom scales it, and only a new shape object writes its
 * paths, so a changed shape must be a new object. The captions are Text items over it (one per
 * caption, from a pool; hidden outside the view and one view's size around it, checked only when
 * the view leaves that box). Frames of 610 shapes and 272 captions, offscreen, before -> after:
 * pan 19.5 -> 1.5 ms, zoom 17 -> 10, the same shapes again 21 -> 5, one more shape 16 -> 5, a new
 * plan 99 -> 78 (qml/perf/tst_shapecanvas_perf.qml). A caption sized in model units is a whole
 * pixel size scaled to the exact one.
 */
FocusScope {
    id: root

    property real contentWidth: 100
    property real contentHeight: 100
    property real gridStep: 0
    property var shapes: []
    property real zoom: 1
    property bool fitOnLoad: true
    property bool captionHalo: false
    /** Name for screen readers. */
    property string accessibleName: "Plan"

    signal shapeClicked(string key, real x, real y)
    signal shapeDoubleClicked(string key, real x, real y)
    signal shapeHovered(string key, real x, real y)
    signal shapeDragged(string key, real fromX, real fromY, real x, real y, bool done)

    property bool editing: false

    // Where the model origin lies in the view.
    property real panX: 0
    property real panY: 0

    readonly property real _minZoom: 0.001
    readonly property real _maxZoom: 100000
    readonly property real _wheelStep: 1.0015
    readonly property real _keyZoom: 1.25
    readonly property real _dragSlop: KanteStyle.unit(4)
    readonly property real _reach: KanteStyle.unit(6)
    readonly property real _margin: KanteStyle.unit(24)
    // Distance between caption lines, in font sizes.
    readonly property real _lineSpacing: 1.25
    // A caption sized in model units is not drawn below this many pixels (unreadable).
    readonly property real _minCaptionPx: 4
    // The margin of a caption sized in model units, in its font sizes.
    readonly property real _captionGapEm: 0.3
    // A Text line sits this many font sizes lower than a canvas line set on its middle baseline; found
    // by laying both pictures over each other (Noto Sans).
    readonly property real _baselineEm: 0.15
    // Reach of a character for culling: wide glyphs (CJK) take up to about 1.1 em, so two em each.
    readonly property real _emsPerChar: 2

    // fit() while no one has moved the view: a layout settles the size after the first one.
    property bool _touched: false
    property bool _fitting: false
    property bool _ready: false
    property real _lastZoom: zoom
    property real _anchorX: width / 2
    property bool _anchored: false
    property real _anchorY: height / 2
    property bool _spaceDown: false
    property string _hoverKey: ""

    implicitWidth: KanteStyle.unit(480)
    implicitHeight: KanteStyle.unit(360)
    activeFocusOnTab: true
    clip: true

    Accessible.role: Accessible.Graphic
    Accessible.name: accessibleName

    /** View pixels to model units. */
    function mapToModel(px, py) {
        return { x: (px - panX) / zoom, y: (py - panY) / zoom }
    }

    /** Model units to view pixels. */
    function mapFromModel(x, y) {
        return { x: panX + x * zoom, y: panY + y * zoom }
    }

    /** The whole plan in view, centred. */
    function fit() {
        if (width <= 0 || height <= 0 || contentWidth <= 0 || contentHeight <= 0) {
            return
        }

        const room = Math.max(1, Math.min(_margin, width / 4, height / 4))
        const z = Math.min((width - 2 * room) / contentWidth, (height - 2 * room) / contentHeight)
        _fitting = true
        _lastZoom = z
        zoom = z
        panX = (width - contentWidth * z) / 2
        panY = (height - contentHeight * z) / 2
        _fitting = false
        _touched = false
    }

    // Zooms by `factor`, the model point under (px, py) stays under it.
    function _zoomAt(px, py, factor) {
        _anchorX = px
        _anchorY = py
        _anchored = true
        zoom = Math.max(_minZoom, Math.min(_maxZoom, zoom * factor))
        _anchored = false
    }

    // Any change of `zoom`, also an app's own: about the anchor, else about the middle.
    onZoomChanged: {
        if (_ready && !_fitting) {
            _touched = true
        }
        if (_lastZoom > 0 && zoom !== _lastZoom) {
            const ax = _anchored ? _anchorX : width / 2
            const ay = _anchored ? _anchorY : height / 2
            const k = zoom / _lastZoom
            panX = ax - (ax - panX) * k
            panY = ay - (ay - panY) * k
        }
        _lastZoom = zoom
        _cull()
    }

    // Space held while the focus leaves never sends its release.
    onActiveFocusChanged: {
        if (!activeFocus) {
            _spaceDown = false
        }
    }

    onWidthChanged: {
        _maybeFit()
        _cull()
    }
    onHeightChanged: {
        _maybeFit()
        _cull()
    }
    Component.onCompleted: {
        _ready = true
        _fitCaptionRows()
        _maybeFit()
    }

    // A drag or a key moved the view.
    function _pan(dx, dy) {
        _touched = true
        panX += dx
        panY += dy
    }

    function _maybeFit() {
        if (fitOnLoad && !_touched) {
            fit()
        }
    }

    // Distance from (px, py) to the segment (ax, ay)-(bx, by).
    function _segDist(px, py, ax, ay, bx, by) {
        const dx = bx - ax
        const dy = by - ay
        const len2 = dx * dx + dy * dy
        const t = len2 > 0 ? Math.max(0, Math.min(1, ((px - ax) * dx + (py - ay) * dy) / len2)) : 0
        return Math.hypot(px - (ax + t * dx), py - (ay + t * dy))
    }

    // Distance to the outline of a point list, closed or not.
    function _outlineDist(pts, mx, my, closed) {
        const n = Math.floor(pts.length / 2)
        let best = Infinity
        for (let i = 0; i + 1 < n; i++) {
            best = Math.min(best, _segDist(mx, my, pts[2 * i], pts[2 * i + 1], pts[2 * i + 2], pts[2 * i + 3]))
        }
        if (closed && n > 2) {
            best = Math.min(best, _segDist(mx, my, pts[2 * n - 2], pts[2 * n - 1], pts[0], pts[1]))
        }
        return best
    }

    // Even-odd test: is the model point inside the polygon.
    function _inPolygon(pts, mx, my) {
        const n = Math.floor(pts.length / 2)
        let inside = false
        for (let i = 0, j = n - 1; i < n; j = i++) {
            const xi = pts[2 * i]
            const yi = pts[2 * i + 1]
            const xj = pts[2 * j]
            const yj = pts[2 * j + 1]
            if ((yi > my) !== (yj > my) && mx < (xj - xi) * (my - yi) / (yj - yi) + xi) {
                inside = !inside
            }
        }
        return inside
    }

    // Is the model point (mx, my) on shape s; `reach` is the hit distance in model units.
    function _hits(s, mx, my, reach) {
        const pts = s.points || []
        const filled = s.fill === "solid" || s.fill === "tint"
        const half = (s.width || 0) / 2
        switch (s.kind) {
        case "image":
            // Background: never hit.
            return false
        case "circle":
            if (pts.length < 2) {
                return false
            }

            const d = Math.hypot(mx - pts[0], my - pts[1])
            const r = s.radius || 0
            return filled ? d <= r + reach : Math.abs(d - r) <= reach + half
        case "polygon":
            if (filled && _inPolygon(pts, mx, my)) {
                return true
            }
            return _outlineDist(pts, mx, my, true) <= reach + half
        case "line":
        case "polyline":
            return _outlineDist(pts, mx, my, false) <= reach + half
        }
        return false
    }

    /** The index of the topmost shape under a pixel, -1 for none. */
    function shapeAt(px, py) {
        const m = mapToModel(px, py)
        const reach = _reach / zoom
        for (let i = shapes.length - 1; i >= 0; i--) {
            if (_hits(shapes[i], m.x, m.y, reach)) {
                return i
            }
        }
        return -1
    }

    /** The key of the topmost shape under a pixel, "" for none. */
    function keyAt(px, py) {
        const i = shapeAt(px, py)
        if (i < 0) {
            return ""
        }

        // A key of 0 is a key.
        const key = shapes[i].key
        return key === undefined || key === null ? "" : String(key)
    }

    Keys.onPressed: function (event) {
        const step = KanteStyle.unit(40)
        event.accepted = true
        switch (event.key) {
        case Qt.Key_Plus:
        case Qt.Key_Equal:
            _zoomAt(width / 2, height / 2, _keyZoom)
            break
        case Qt.Key_Minus:
            _zoomAt(width / 2, height / 2, 1 / _keyZoom)
            break
        case Qt.Key_0:
            fit()
            break
        case Qt.Key_Left:
            _pan(step, 0)
            break
        case Qt.Key_Right:
            _pan(-step, 0)
            break
        case Qt.Key_Up:
            _pan(0, step)
            break
        case Qt.Key_Down:
            _pan(0, -step)
            break
        case Qt.Key_Space:
            _spaceDown = true
            break
        default:
            event.accepted = false
        }
    }
    Keys.onReleased: function (event) {
        if (event.key === Qt.Key_Space && !event.isAutoRepeat) {
            _spaceDown = false
        }
    }

    // The captions as plain data, worked out when the shapes change. `mx`, `my` is the anchor in
    // model units; the anchor moves by `r` model units and `gx`, `gy` gaps (a circle's caption
    // stands right of its edge, a line's right of and above its middle); `topLeft` hangs the
    // lines from the anchor, else they centre on it ("center" aligns each line as well).
    function _spots(list) {
        const out = []
        for (const s of list) {
            if (s.text && s.kind !== "image" && (s.points || []).length >= 2) {
                out.push(_spot(s, s.points))
            }
        }
        return out
    }

    function _spot(s, pts) {
        const c = { text: String(s.text), label: String(s.label), size: s.captionSize > 0 ? s.captionSize : 0,
                    rot: s.textRotation || 0, alpha: Number.isFinite(s.opacity) ? Math.max(0, Math.min(1, s.opacity)) : 1,
                    mx: pts[0], my: pts[1], r: 0, gx: 0, gy: 0, topLeft: false, center: false }
        if (s.kind === "circle") {
            c.r = s.radius || 0
            c.gx = 1
            return c
        }
        if (s.kind !== "polygon") {
            const n = pts.length
            c.mx = (pts[0] + pts[n - 2]) / 2
            c.my = (pts[1] + pts[n - 1]) / 2
            c.gx = 1
            c.gy = -1
            return c
        }

        // The corners' extent, in one pass.
        let x0 = Infinity, x1 = -Infinity, y0 = Infinity, y1 = -Infinity
        for (let i = 0; i < pts.length; i++) {
            if (i % 2 === 0) {
                x0 = Math.min(x0, pts[i])
                x1 = Math.max(x1, pts[i])
            } else {
                y0 = Math.min(y0, pts[i])
                y1 = Math.max(y1, pts[i])
            }
        }
        c.topLeft = s.textAnchor === "topLeft"
        c.center = !c.topLeft
        if (c.center) {
            c.mx = (x0 + x1) / 2
            c.my = (y0 + y1) / 2
            return c
        }

        // A rotated caption turns about the corner the card's own turn leaves in place.
        c.mx = c.rot ? pts[0] : x0
        c.my = c.rot ? pts[1] : y0
        return c
    }
    readonly property var _captions: _spots(shapes)
    on_CaptionsChanged: _fitCaptionRows()

    // One row per caption, kept as a pool: a row is added when none is free and never removed, so a
    // new plan reuses the Text items instead of building them again. A row past the last caption
    // is `used: false` and hidden. Only the values that changed are written, so a delegate
    // reworks the bindings of what moved, not all of its own.
    ListModel { id: captionRows }
    readonly property var _rowKeys: ["text", "label", "size", "rot", "alpha", "mx", "my", "r", "gx", "gy", "topLeft", "center"]
    // What each row holds (the caption it was last given, also while it is not used).
    property var _rowState: []
    property int _usedRows: 0

    // The values of caption `to` that differ from `from`, null for none.
    function _delta(from, to) {
        let changes = null
        for (const k of _rowKeys) {
            if (from[k] === to[k]) {
                continue
            }

            changes = changes ?? {}
            changes[k] = to[k]
        }
        return changes
    }

    function _fitCaptionRows() {
        const n = _captions.length
        for (let i = 0; i < n; i++) {
            const c = _captions[i]
            if (i >= _rowState.length) {
                captionRows.append(Object.assign({ used: true }, c))
                _rowState.push(c)
                continue
            }

            let changes = _delta(_rowState[i], c)
            if (i >= _usedRows) {
                changes = Object.assign(changes ?? {}, { used: true })
            }
            if (changes) {
                captionRows.set(i, changes)
            }
            _rowState[i] = c
        }
        for (let i = n; i < _usedRows; i++) {
            captionRows.setProperty(i, "used", false)
        }
        _usedRows = n
    }
    // The caption colour of every label name, made readable on the ground: worked out once per
    // look here, not by each of the 270 captions. A name that is none of these reads as "text".
    readonly property var _inks: {
        const out = {}
        for (const name of [...KanteStyle.labels, "text", "muted", "accent", "focus", "warning", "ground"]) {
            out[name] = KanteStyle.readable(KanteStyle.namedColor(name), KanteStyle.backgroundColor)
        }
        return out
    }
    readonly property real _fontPx: KanteStyle.fontPixels(KanteStyle.smallFont)

    // Captions are hidden outside this part of the plan (model units): the view and one view's size
    // around it. It moves only when the view leaves it or the zoom changes, so a pan re-checks no
    // caption until then (272 captions, each three bindings a frame before).
    property rect _cullBox: Qt.rect(0, 0, 0, 0)
    function _cull() {
        const w = width / zoom
        const h = height / zoom
        const x = -panX / zoom
        const y = -panY / zoom
        const b = _cullBox
        const inside = x >= b.x && y >= b.y && x + w <= b.x + b.width && y + h <= b.y + b.height
        if (inside && Math.abs(b.width - 3 * w) < 1e-9 * w && Math.abs(b.height - 3 * h) < 1e-9 * h) {
            return
        }
        _cullBox = Qt.rect(x - w, y - h, 3 * w, 3 * h)
    }
    onPanXChanged: _cull()
    onPanYChanged: _cull()

    KanteShapePlan {
        anchors.fill: parent
        shapes: root.shapes
        zoom: root.zoom
        panX: root.panX
        panY: root.panY
        contentWidth: root.contentWidth
        contentHeight: root.contentHeight
        gridStep: root.gridStep
    }

    // Captions are Text items over the canvas, so a pan moves one container and a caption costs the
    // canvas nothing. Each sits in an item at its anchor (turned and scaled about it); fractional
    // font sizes are a whole pixel size scaled by `k`. Out of view ones are hidden, as they were
    // left out of the drawing. No mouse input: the MouseArea below takes it all.
    Item {
        id: captionLayer
        x: root.panX
        y: root.panY
        Accessible.ignored: true

        Repeater {
            model: captionRows

            Item {
                id: spot

                // The caption's row; `used` is false for a pooled row without a caption.
                required property bool used
                required property string text
                required property string label
                required property real size
                required property real rot
                required property real alpha
                required property real mx
                required property real my
                required property real r
                required property real gx
                required property real gy
                required property bool topLeft
                required property bool center
                readonly property bool sized: size > 0
                // Font size on screen; 0 when too small to read. A row not `used` reads no view property.
                readonly property real px: !used ? 0 : !sized ? root._fontPx : (size * root.zoom < root._minCaptionPx ? 0 : size * root.zoom)
                readonly property real dp: sized ? Math.max(1, Math.round(px)) : px
                readonly property real k: dp > 0 ? px / dp : 1
                readonly property real gap: sized ? px * root._captionGapEm : KanteStyle.unit(4)
                readonly property real lineH: dp * root._lineSpacing
                readonly property int rows: text.split("\n").length - 1
                // How far the caption may reach from its anchor, in model units, whichever way it
                // turns; out when that misses the cull box (no view property: a pan costs nothing).
                readonly property real reach: !used ? 0 : (text.length * root._emsPerChar * px + rows * px * root._lineSpacing + gap + 2 * px) / root.zoom
                readonly property bool out: !used ? false
                    : mx + r + reach < root._cullBox.x || mx + r - reach > root._cullBox.x + root._cullBox.width
                      || my + reach < root._cullBox.y || my - reach > root._cullBox.y + root._cullBox.height

                visible: used && px > 0 && !out
                x: !used ? 0 : root.zoom * (mx + r) + gx * gap
                y: !used ? 0 : root.zoom * my + gy * gap
                rotation: rot
                scale: k
                transformOrigin: Item.TopLeft
                opacity: alpha

                Text {
                    x: (spot.topLeft ? spot.gap / spot.k : 0) - (spot.center ? implicitWidth / 2 : 0)
                    y: (spot.topLeft ? spot.gap / spot.k + spot.dp / 2 : -spot.rows * spot.lineH / 2) - spot.lineH / 2 - spot.dp * root._baselineEm
                    text: spot.text
                    textFormat: Text.PlainText
                    style: root.captionHalo ? Text.Outline : Text.Normal
                    styleColor: KanteStyle.backgroundColor
                    color: root._inks[spot.label] ?? root._inks.text
                    font: spot.sized ? Qt.font({ family: KanteStyle.smallFont.family, pixelSize: spot.dp }) : KanteStyle.smallFont
                    lineHeight: spot.lineH
                    lineHeightMode: Text.FixedHeight
                    horizontalAlignment: spot.center ? Text.AlignHCenter : Text.AlignLeft
                    Accessible.ignored: true
                }
            }
        }
    }

    MouseArea {
        id: area
        anchors.fill: parent
        hoverEnabled: true
        acceptedButtons: Qt.LeftButton | Qt.MiddleButton
        cursorShape: panning ? Qt.ClosedHandCursor : (root._spaceDown ? Qt.OpenHandCursor : Qt.ArrowCursor)

        property bool panning: false
        property bool moved: false
        // In editing: a left drag the app gets, and the shape it began on.
        property bool dragging: false
        property string dragKey: ""
        // Where the drag began, in model units: fixed at the press, whatever the view does.
        property real dragFromX: 0
        property real dragFromY: 0
        property real lastModelX: 0
        property real lastModelY: 0
        property real lastX: 0
        property real lastY: 0
        property real startX: 0
        property real startY: 0

        function _model(mx, my) {
            return root.mapToModel(mx, my)
        }

        onPressed: function (mouse) {
            root.forceActiveFocus()
            lastX = startX = mouse.x
            lastY = startY = mouse.y
            moved = false
            // Middle button and space always pan; the left button pans from empty ground,
            // unless the app edits: then it gets the drag.
            const forced = mouse.button === Qt.MiddleButton || root._spaceDown
            panning = forced || (!root.editing && root.shapeAt(mouse.x, mouse.y) < 0)
            dragging = root.editing && !forced
            dragKey = dragging ? root.keyAt(mouse.x, mouse.y) : ""
            const from = _model(startX, startY)
            dragFromX = lastModelX = from.x
            dragFromY = lastModelY = from.y
        }
        function _drag(mx, my, done) {
            const m = _model(mx, my)
            lastModelX = m.x
            lastModelY = m.y
            root.shapeDragged(dragKey, dragFromX, dragFromY, m.x, m.y, done)
        }
        onPositionChanged: function (mouse) {
            if (!pressed) {
                const k = root.keyAt(mouse.x, mouse.y)
                const m = _model(mouse.x, mouse.y)
                // Over a shape the position goes on; over nothing only the change is reported.
                if (k !== "" || root._hoverKey !== "") {
                    root.shapeHovered(k, m.x, m.y)
                }
                root._hoverKey = k
                return
            }
            if (Math.hypot(mouse.x - startX, mouse.y - startY) > root._dragSlop) {
                moved = true
            }
            if (dragging && moved) {
                _drag(mouse.x, mouse.y, false)
                return
            }
            if (!panning || !moved) {
                return
            }

            root._pan(mouse.x - lastX, mouse.y - lastY)
            lastX = mouse.x
            lastY = mouse.y
        }
        onReleased: function (mouse) {
            if (dragging && moved) {
                _drag(mouse.x, mouse.y, true)
            }
            panning = false
            dragging = false
        }
        // A pinch or the window took the press over: end the drag where it was last seen.
        onCanceled: {
            if (dragging && moved) {
                root.shapeDragged(dragKey, dragFromX, dragFromY, lastModelX, lastModelY, true)
            }
            panning = false
            dragging = false
        }
        onExited: {
            if (root._hoverKey !== "") {
                root.shapeHovered("", 0, 0)
                root._hoverKey = ""
            }
        }
        onClicked: function (mouse) {
            if (moved || mouse.button !== Qt.LeftButton) {
                return
            }

            const m = _model(mouse.x, mouse.y)
            root.shapeClicked(root.keyAt(mouse.x, mouse.y), m.x, m.y)
        }
        onDoubleClicked: function (mouse) {
            if (mouse.button !== Qt.LeftButton) {
                return
            }

            // The second click is reported as before; the double click follows it.
            const m = _model(mouse.x, mouse.y)
            const key = root.keyAt(mouse.x, mouse.y)
            root.shapeClicked(key, m.x, m.y)
            root.shapeDoubleClicked(key, m.x, m.y)
        }
        onWheel: function (wheel) {
            root._zoomAt(wheel.x, wheel.y, Math.pow(root._wheelStep, wheel.angleDelta.y))
        }
    }

    PinchHandler {
        id: pinch
        target: null
        property real last: 1
        onActiveChanged: last = 1
        onActiveScaleChanged: {
            if (!active) {
                return
            }

            root._zoomAt(centroid.position.x, centroid.position.y, activeScale / last)
            last = activeScale
        }
    }

    // Focus frame.
    Rectangle {
        anchors.fill: parent
        color: "transparent"
        border.width: root.activeFocus ? KanteStyle.unit(2) : 0
        border.color: KanteStyle.focusColor
    }
}
