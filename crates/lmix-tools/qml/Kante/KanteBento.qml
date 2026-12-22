pragma ComponentBehavior: Bound
import QtQuick
import "."

/**
 * Bento: a grid of tiles in different sizes, such as a start page. Two columns on a phone, four
 * where there is room; every cell is as high as the next. Each tile takes the first place it
 * fits, in order, so no hole stays that a later tile could fill.
 *
 *   ┌───────────────┐  ┌───────┬───┬───┐
 *   │ big (2 × 2)   │  │ big   │ wide  │
 *   │               │  │       ├───┬───┤
 *   ├───────────────┤  │       │ a │ b │
 *   │ wide (2 × 1)  │  ├───┬───┼───┴───┘
 *   ├───────┬───────┤  │ c │ d │
 *   │ a     │ b     │  └───┴───┘
 *   └───────┴───────┘
 *
 * The tiles are the children, `KanteBentoTile` or any item (a tile in another look) with
 *   key         its name in `order`; children without one are no tiles (a Repeater)
 *   columnSpan, rowSpan  (optional, 1) for the sizes 1 × 1, 2 × 1 and 2 × 2
 *   shown       false leaves it out; the tile binds its own `visible` to it. Not `visible`
 *               itself: that is also false while the whole page is hidden.
 * Height of a cell: what the fullest tile needs (`implicitHeight`), at least `minCellHeight`.
 * With `fillHeight` (the room on the page) the cells grow to fill it, up to `maxCellHeight`.
 *
 * Arranging (`arrangeable`, off by default): press and hold lifts a tile, dragging moves it
 * while the others make room, letting go drops it; Escape puts it back. By keyboard Ctrl and an
 * arrow moves the tile in focus. The app owns the order: `arranged(order)` asks for a new one,
 * the app stores it and writes it to `order` (else the tiles go back). Hidden tiles keep
 * their place in it. Lifting needs a tile with
 * the signal `pressAndHold` (every button). The page does not scroll during a drag; for a way
 * without dragging (a menu) call `moveTile(key, steps)`.
 * Arrows move the focus from tile to tile; Tab follows the order in which they are declared.
 */
Item {
    id: bento

    property int columns: width >= KanteStyle.unit(680) ? 4 : 2
    property real spacing: KanteStyle.unit(8)
    property real minCellHeight: KanteStyle.unit(120)
    property real maxCellHeight: KanteStyle.unit(240)
    /** Height to fill; 0: the cells are as high as they need. */
    property real fillHeight: 0
    /** Keys in the order of the tiles; tiles not named come after, as declared. */
    property var order: []
    property bool arrangeable: false
    /** The tile that is lifted now, "" for none. */
    readonly property string liftedKey: _held
    /** The keys of the tiles shown, in reading order. */
    readonly property var shownKeys: _plan.cells.map(c => c.key)
    readonly property int rows: _plan.rows
    readonly property real cellWidth: Math.max(0, (width - (_columns - 1) * spacing) / _columns)
    readonly property real cellHeight: {
        const need = _tiles.filter(t => t.shown !== false).reduce((most, t) => {
            const span = bento._rowSpan(t)
            return Math.max(most, (t.implicitHeight - (span - 1) * spacing) / span)
        }, minCellHeight)
        if (fillHeight <= 0 || rows === 0) {
            return need
        }
        return Math.max(need, Math.min(maxCellHeight, (fillHeight - (rows - 1) * spacing) / rows))
    }
    /** The person has moved a tile: the new order of all tiles, the hidden ones included. */
    signal arranged(var order)

    readonly property int _columns: Math.max(1, columns)
    readonly property var _tiles: Array.from(children).filter(c => typeof c.key === "string" && c.key !== "")
    // The order while a tile is lifted; null: the app's.
    property var _live: null
    // The lifted tile follows the pointer (`_held`), without a glide (`_direct`). Two properties: on
    // the drop the glide is on before the tile leaves the pointer.
    property string _held: ""
    property string _direct: ""
    property bool _gliding: false
    property point _grip
    // Where the pointer is; kept when the press ends, as the handler forgets it.
    property point _at
    readonly property var _plan: _packed(_live ?? order)

    implicitWidth: KanteStyle.unit(360)
    implicitHeight: Math.max(0, rows * (cellHeight + spacing) - spacing)

    onArrangeableChanged: if (!arrangeable) cancelArranging()
    onVisibleChanged: if (!visible) cancelArranging()
    // The lifted tile is gone or hidden. Later: the plan is being worked out right now.
    on_PlanChanged: if (_held !== "" && !_cellOf(_plan, _held)) Qt.callLater(cancelArranging)

    /**
     * Moves a tile by `steps` places in reading order (negative: towards the start), further where
     * the packing would put it back: a wide tile after one small one leaves a hole, which the next
     * small one fills. Without a place on the way nothing happens.
     */
    function moveTile(key, steps) {
        const next = shownKeys.includes(key) && steps !== 0 ? _moved(key, steps) : null
        if (next === null) {
            return
        }
        _startGlide()
        _tell(next)
    }

    /** Puts a lifted tile back where it was. */
    function cancelArranging() {
        if (_held === "") {
            return
        }
        _startGlide()
        _direct = ""
        _live = null
        _held = ""
    }

    function _columnSpan(tile) {
        return Math.max(1, Math.min(_columns, tile.columnSpan ?? 1))
    }

    function _rowSpan(tile) {
        return Math.max(1, tile.rowSpan ?? 1)
    }

    // The named tiles by `keys`, then the others as declared (the engine's sort is not stable).
    function _sorted(keys) {
        const named = keys.map(k => _tiles.find(t => t.key === k)).filter(t => t !== undefined)
        return [...named, ..._tiles.filter(t => !named.includes(t))]
    }

    function _packed(keys) {
        return _pack(_sorted(keys).filter(t => t.shown !== false))
    }

    // Each tile at the first place it fits, row by row: {cells [{key, column, row, columns, rows}], rows},
    // the cells in reading order. Packed again in that order they come out the same
    // (checked for lists of the three sizes; not so with 1 × 2).
    function _pack(list) {
        const taken = {}
        const cells = []
        let rowCount = 0
        for (const tile of list) {
            const cell = _firstFree(taken, _columnSpan(tile), _rowSpan(tile))
            cell.key = tile.key
            cells.push(cell)
            rowCount = Math.max(rowCount, cell.row + cell.rows)
        }
        cells.sort((a, b) => a.row - b.row || a.column - b.column)
        return { cells: cells, rows: rowCount }
    }

    function _firstFree(taken, wide, high) {
        for (let row = 0; ; row++) {
            for (let column = 0; column + wide <= _columns; column++) {
                const spots = _spots(column, row, wide, high)
                if (spots.some(s => taken[s])) {
                    continue
                }
                spots.forEach(s => taken[s] = true)
                return { column: column, row: row, columns: wide, rows: high }
            }
        }
    }

    function _spots(column, row, wide, high) {
        const spots = []
        for (let i = 0; i < wide * high; i++) {
            spots.push((row + Math.floor(i / wide)) * _columns + column + i % wide)
        }
        return spots
    }

    function _cellOf(plan, key) {
        return plan.cells.find(c => c.key === key) ?? null
    }

    function _rectOf(cell) {
        return Qt.rect(cell.column * (cellWidth + spacing), cell.row * (cellHeight + spacing),
                       cell.columns * (cellWidth + spacing) - spacing, cell.rows * (cellHeight + spacing) - spacing)
    }

    function _insert(keys, key, at) {
        return [...keys.slice(0, at), key, ...keys.slice(at)]
    }

    // The shown tiles with `key` moved by `steps` places, or further until it has moved at all; more
    // steps than places go to the end. Null when there is no way on.
    function _moved(key, steps) {
        const others = shownKeys.filter(k => k !== key)
        const from = shownKeys.indexOf(key)
        const way = Math.sign(steps)
        for (let to = Math.max(0, Math.min(others.length, from + steps)); to >= 0 && to <= others.length; to += way) {
            const next = _packed(_insert(others, key, to)).cells.map(c => c.key)
            if ((next.indexOf(key) - from) * way > 0) {
                return next
            }
        }
        return null
    }

    // Asks the app for a new order of the shown tiles; the hidden ones keep their places.
    function _tell(keys) {
        const shown = keys.slice()
        arranged(_sorted(order).map(t => t.shown === false ? t.key : shown.shift()))
    }

    function _startGlide() {
        _gliding = true
        glideEnd.restart()
    }

    function _lift(tile) {
        if (_held !== "" || !pointer.active) {
            return
        }
        _at = pointer.point.position
        _grip = Qt.point(_at.x - tile.x, _at.y - tile.y)
        _live = shownKeys
        _direct = tile.key
        _held = tile.key
        glideEnd.stop()
        _gliding = true
    }

    // The lifted tile goes to the place whose middle is nearest to its own.
    function _follow() {
        const tile = _tiles.find(t => t.key === _held)
        _at = pointer.point.position
        const middle = Qt.point(_at.x - _grip.x + tile.width / 2, _at.y - _grip.y + tile.height / 2)
        const others = _live.filter(k => k !== _held)
        let best = null
        let least = Infinity
        for (let i = 0; i <= others.length; i++) {
            const keys = _insert(others, _held, i)
            const rect = _rectOf(_cellOf(_packed(keys), _held))
            const away = Math.hypot(rect.x + rect.width / 2 - middle.x, rect.y + rect.height / 2 - middle.y)
            if (away < least - 0.5) {
                least = away
                best = keys
            }
        }
        if (best.join() !== _live.join()) {
            _live = best
        }
    }

    function _drop() {
        if (_held === "") {
            return
        }
        const keys = shownKeys
        _startGlide()
        _direct = ""
        _live = keys
        _held = ""
        if (keys.join() !== _packed(order).cells.map(c => c.key).join()) {
            _tell(keys)
        }
        _live = null
    }

    // The nearest tile in a direction from the one with `key`, "" for none.
    function _neighbour(key, dx, dy) {
        const own = _rectOf(_cellOf(_plan, key))
        let found = ""
        let least = Infinity
        for (const cell of _plan.cells) {
            const rect = _rectOf(cell)
            const right = rect.x + rect.width / 2 - own.x - own.width / 2
            const down = rect.y + rect.height / 2 - own.y - own.height / 2
            const ahead = dx !== 0 ? (dx > 0 ? rect.x - own.x - own.width : own.x - rect.x - rect.width)
                                   : (dy > 0 ? rect.y - own.y - own.height : own.y - rect.y - rect.height)
            const away = Math.abs(right) * (dx !== 0 ? 1 : 2) + Math.abs(down) * (dy !== 0 ? 1 : 2)
            if (ahead < 0 || away >= least) {
                continue
            }
            least = away
            found = cell.key
        }
        return found
    }

    function _arrow(event, dx, dy) {
        const tile = _tiles.find(t => t.activeFocus)
        const moving = event.modifiers & Qt.ControlModifier
        const next = tile && _held === "" && (!moving || arrangeable) ? _neighbour(tile.key, dx, dy) : ""
        event.accepted = next !== ""
        if (next === "") {
            return
        }
        if (moving) {
            moveTile(tile.key, shownKeys.indexOf(next) - shownKeys.indexOf(tile.key))
            return
        }
        _tiles.find(t => t.key === next).forceActiveFocus(Qt.TabFocusReason)
    }

    Keys.onLeftPressed: event => _arrow(event, -1, 0)
    Keys.onRightPressed: event => _arrow(event, 1, 0)
    Keys.onUpPressed: event => _arrow(event, 0, -1)
    Keys.onDownPressed: event => _arrow(event, 0, 1)
    Keys.onEscapePressed: event => {
        event.accepted = _held !== ""
        cancelArranging()
    }

    Timer {
        id: glideEnd
        interval: KanteStyle.duration
        onTriggered: bento._gliding = false
    }

    // Where the lifted tile lands.
    KanteDropZone {
        readonly property var cell: bento._held === "" ? null : bento._cellOf(bento._plan, bento._held)
        readonly property rect spot: cell ? bento._rectOf(cell) : Qt.rect(0, 0, 0, 0)
        objectName: "bentoGap"
        visible: cell !== null
        x: spot.x
        y: spot.y
        width: spot.width
        height: spot.height
    }

    // Under the lifted tile: Kante's cards are see-through.
    KanteCard {
        readonly property Item lifted: bento._tiles.find(t => t.key === bento._held) ?? null
        objectName: "bentoLiftedGround"
        visible: lifted !== null
        x: lifted?.x ?? 0
        y: lifted?.y ?? 0
        z: 1
        width: lifted?.width ?? 0
        height: lifted?.height ?? 0
        color: Qt.alpha(KanteStyle.backgroundColor, 1)
        chamfer: KanteStyle.chamferSmall
    }

    // A slot per tile: its place, gliding while the tiles make room, which the tile takes over.
    // The model is a number: for items as the model Qt copies every property of each. The slots have
    // an item of their own, so that none of them counts as a change among the tiles (`_tiles`).
    Item {
        z: 3

        Repeater {
            model: bento._tiles.length

            Item {
                id: slot

                required property int index
                readonly property Item tile: bento._tiles[index] ?? null
                readonly property string key: tile?.key ?? ""
                readonly property var cell: bento._cellOf(bento._plan, key)
                readonly property rect spot: cell ? bento._rectOf(cell) : Qt.rect(0, 0, 0, 0)
                readonly property bool held: bento._held === key

                x: held ? bento._at.x - bento._grip.x : spot.x
                y: held ? bento._at.y - bento._grip.y : spot.y
                width: spot.width
                height: spot.height

                Behavior on x {
                    enabled: bento._gliding && bento._direct !== slot.key
                    NumberAnimation { duration: KanteStyle.duration; easing.type: Easing.OutCubic }
                }
                Behavior on y {
                    enabled: bento._gliding && bento._direct !== slot.key
                    NumberAnimation { duration: KanteStyle.duration; easing.type: Easing.OutCubic }
                }

                // RestoreNone: when tiles come or go the slots are made anew, and the old ones, deleted
                // later, would put the tiles back to what they were before.
                Binding { target: slot.tile; property: "x"; value: slot.x; restoreMode: Binding.RestoreNone }
                Binding { target: slot.tile; property: "y"; value: slot.y; restoreMode: Binding.RestoreNone }
                Binding { target: slot.tile; property: "width"; value: slot.width; restoreMode: Binding.RestoreNone }
                Binding { target: slot.tile; property: "height"; value: slot.height; restoreMode: Binding.RestoreNone }
                Binding { target: slot.tile; property: "z"; value: slot.held ? 2 : 0; restoreMode: Binding.RestoreNone }

                Loader {
                    anchors.fill: parent
                    active: slot.held
                    sourceComponent: KantePickedFrame {}
                }
                // Only while arranging is allowed: a button whose pressAndHold is heard sends no click
                // after a long press.
                Loader {
                    active: bento.arrangeable
                    sourceComponent: Connections {
                        target: slot.tile
                        ignoreUnknownSignals: true
                        function onPressAndHold() {
                            bento._lift(slot.tile)
                        }
                    }
                }
            }
        }
    }

    // Over the tiles: hears every press beside them. The drag handler takes the pointer once a
    // tile is lifted, so that neither the tile nor a page that scrolls keeps or steals it.
    Item {
        anchors.fill: parent
        z: 4

        PointHandler {
            id: pointer
            enabled: bento.arrangeable
            onPointChanged: if (bento._held !== "" && active) bento._follow()
            onActiveChanged: if (!active) bento._drop()
        }
        DragHandler {
            objectName: "bentoDrag"
            target: null
            enabled: bento.arrangeable
            // Only a lifted tile is dragged: else the threshold is Qt's highest.
            readonly property int neverByItself: 32767
            dragThreshold: bento._held !== "" ? 0 : neverByItself
            grabPermissions: PointerHandler.CanTakeOverFromAnything
            // The system takes the finger over: told here, before the press ends above.
            onCanceled: bento.cancelArranging()
        }
    }
}
