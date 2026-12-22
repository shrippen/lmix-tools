import QtQuick
import QtQuick.Templates as T
import "."

/**
 * A wheel that turns freely between a smallest and a largest value, as the zoom ring of a lens. It
 * lies over a live picture (stage colours), beside or in place of a KanteDetentWheel.
 *
 *   from, to      the ends, both above 0
 *   value         where it stands; set by the wheel, and by the app (outside, the wheel stands at the end)
 *   marks         the values engraved with their number ([18, 25, 35, 50])
 *   format        value => text, for the engraving and a screen reader
 *   orientation   Qt.Vertical (default, a side bar) or Qt.Horizontal (above a shutter)
 *   octave        pixels from a value to its double: equal ways change the picture equally
 *
 * Drag it, tap a place on it, turn the mouse wheel, or use the arrow keys (a notch), Page Up and
 * Page Down (the next mark), Home and End. Let go, it stays where it is.
 *
 *   moved(value)  the person turned it
 *   grain()       it came to a notch: a fine tick
 *   detent()      it came to a mark
 *   stopped()     it was turned against its end
 * A notch or mark ticks again only once the wheel has left it, so a trembling finger feels nothing.
 */
T.Control {
    id: ring

    property real from: 1
    property real to: 2
    property real value: from
    property var marks: []
    property var format: v => String(Math.round(v))
    property int orientation: Qt.Vertical
    property real octave: KanteStyle.unit(180)
    readonly property bool upright: orientation === Qt.Vertical
    readonly property bool usable: from > 0 && to > from
    /** Where it stands, in octaves above `from`. */
    readonly property real position: place(value)
    /** Its whole way, in octaves. */
    readonly property real way: usable ? Math.log2(to / from) : 0

    signal moved(real value)
    signal grain()
    signal detent()
    signal stopped()

    function place(v) {
        return usable && v > 0 ? Math.max(0, Math.min(way, Math.log2(v / from))) : 0
    }

    /** The value at a place; the exact ends, as a power gives them back a hair off. */
    function valueAt(at) {
        return at <= touch.eps ? from : at >= way - touch.eps ? to : from * Math.pow(2, at)
    }

    /** Turns to a place as the person does; past an end it stays and says so. */
    function turnTo(at) {
        if (!usable) {
            return
        }

        move(at)
        if (at < -touch.eps || at > way + touch.eps) {
            stopped()
        }
    }

    function move(at) {
        const before = position
        const next = Math.max(0, Math.min(way, at))
        const to = valueAt(next)
        if (Math.abs(to - value) < touch.eps * to) {
            return
        }
        value = to
        moved(to)
        touch.feel(before, next)
    }

    /** To the next mark in a direction, or the end. */
    function toMark(direction) {
        const end = direction > 0 ? way : 0
        if (usable && Math.abs(value - valueAt(end)) < touch.eps * value) {
            stopped()
            return
        }
        const eps = 1e-4
        const ahead = marks.filter(m => m >= from && m <= to).map(m => place(m)).filter(p => (p - position) * direction > eps)
        turnTo(ahead.length === 0 ? end : direction > 0 ? Math.min(...ahead) : Math.max(...ahead))
    }

    implicitWidth: upright ? KanteStyle.unit(72) : KanteStyle.unit(320)
    implicitHeight: upright ? KanteStyle.unit(320) : Math.max(48, KanteStyle.unit(48))
    focusPolicy: Qt.StrongFocus
    clip: true

    Keys.onPressed: event => {
        const notch = 1 / notches.perOctave
        const steps = { [Qt.Key_Down]: notch, [Qt.Key_Right]: notch, [Qt.Key_Up]: -notch, [Qt.Key_Left]: -notch }
        if (steps[event.key] !== undefined) {
            ring.turnTo(ring.position + steps[event.key])
        } else if (event.key === Qt.Key_PageDown || event.key === Qt.Key_PageUp) {
            ring.toMark(event.key === Qt.Key_PageDown ? 1 : -1)
        } else if (event.key === Qt.Key_Home) {
            ring.turnTo(0)
        } else if (event.key === Qt.Key_End) {
            ring.turnTo(ring.way)
        } else {
            return
        }
        event.accepted = true
        ring.focusReason = Qt.TabFocusReason
    }

    Accessible.role: Accessible.Slider
    Accessible.name: format(valueAt(position))
    Accessible.focusable: true
    Accessible.onIncreaseAction: turnTo(position + 1 / notches.perOctave)
    Accessible.onDecreaseAction: turnTo(position - 1 / notches.perOctave)

    // Dark enough that the engraving is read over a white picture.
    KantePolygon {
        objectName: "kanteZoomGround"
        anchors.fill: parent
        fillColor: Qt.alpha(KanteStyle.stageColor, 0.75)
        strokeColor: ring.visualFocus ? KanteStyle.focusColor : Qt.alpha(KanteStyle.stageTextColor, 0.4)
        strokeWidth: ring.visualFocus ? 2 : KanteStyle.borderWidth
        cutTopRight: KanteStyle.cutSmall
    }

    // The ring: it moves as one, its notches and numbers keep their place on it.
    Item {
        id: reel

        x: ring.upright ? 0 : ring.width / 2 - ring.position * ring.octave
        y: ring.upright ? ring.height / 2 - ring.position * ring.octave : 0

        Repeater {
            id: notches

            readonly property int perOctave: 12

            model: ring.usable ? Math.floor(ring.way * perOctave + 1e-6) + 1 : 0

            Rectangle {
                required property int index
                readonly property real at: index / notches.perOctave * ring.octave

                width: ring.upright ? KanteStyle.unit(6) : KanteStyle.borderWidth
                height: ring.upright ? KanteStyle.borderWidth : KanteStyle.unit(6)
                x: ring.upright ? ring.width - width : at - width / 2
                y: ring.upright ? at - height / 2 : 0
                color: Qt.alpha(KanteStyle.stageTextColor, 0.6)
            }
        }
        Repeater {
            model: ring.marks.filter(m => m >= ring.from && m <= ring.to)

            Item {
                id: mark

                required property real modelData
                readonly property real at: ring.place(modelData) * ring.octave

                objectName: "kanteZoomMark"
                x: ring.upright ? 0 : at
                y: ring.upright ? at : 0

                Rectangle {
                    width: ring.upright ? KanteStyle.unit(12) : KanteStyle.unit(2)
                    height: ring.upright ? KanteStyle.unit(2) : KanteStyle.unit(12)
                    x: ring.upright ? ring.width - width : -width / 2
                    y: ring.upright ? -height / 2 : 0
                    color: KanteStyle.stageTextColor
                }
                Text {
                    x: ((ring.upright ? ring.width - KanteStyle.unit(12) : 0) - width) / 2
                    y: ((ring.upright ? 0 : ring.height + KanteStyle.unit(8)) - height) / 2
                    text: ring.format(mark.modelData)
                    font: KanteStyle.headingFont(KanteStyle.defaultFont.pointSize)
                    color: KanteStyle.stageTextColor
                }
            }
        }
    }

    // Where the value is read: on the notches' side, clear of the number.
    Rectangle {
        objectName: "kanteZoomIndex"
        width: ring.upright ? KanteStyle.unit(18) : KanteStyle.unit(3)
        height: ring.upright ? KanteStyle.unit(3) : KanteStyle.unit(18)
        x: ring.upright ? ring.width - width : (ring.width - width) / 2
        y: ring.upright ? (ring.height - height) / 2 : 0
        color: KanteStyle.readable(KanteStyle.primaryColor, KanteStyle.stageColor)
    }

    MouseArea {
        id: touch

        readonly property real slack: KanteStyle.unit(6)
        readonly property int notch: 120
        // Places and values nearer than this are the same.
        readonly property real eps: 1e-6
        // How far the wheel must leave a place before it ticks there again, in octaves.
        readonly property real clear: 0.4 / notches.perOctave
        // The places that ticked and were not left yet.
        property var felt: []
        // How far past an end it says stop, and where it forgets, in octaves.
        readonly property real endHit: 0.08
        readonly property real endFree: 0.05
        property bool turning: false
        property bool atEnd: false
        // How far it was scrolled past an end, in octaves: a touchpad comes in small steps.
        property real beyond: 0
        property real begun: 0
        property real start: 0

        function along(mouse) { return ring.upright ? mouse.y : mouse.x }

        /** Ticks for what lies between two places, the arrival included, the start not. */
        function feel(a, b) {
            // The app may have turned it since.
            felt = felt.filter(p => Math.abs(p - a) < clear)
            const low = Math.min(a, b)
            const high = Math.max(a, b)
            const come = p => p >= low - eps && p <= high + eps && Math.abs(p - a) > eps && !felt.some(f => Math.abs(f - p) < eps)
            const marks = ring.marks.filter(m => m >= ring.from && m <= ring.to).map(m => ring.place(m)).filter(come)
            const grains = []
            for (let i = Math.ceil(low * notches.perOctave - eps); i <= high * notches.perOctave + eps; i++) {
                if (come(i / notches.perOctave)) {
                    grains.push(i / notches.perOctave)
                }
            }
            felt = felt.concat(marks, grains).filter(p => Math.abs(p - b) < clear)
            if (marks.length > 0) {
                ring.detent()
            } else if (grains.length > 0) {
                ring.grain()
            }
        }

        /** Dragged or scrolled: says once that the end is reached, until it was left. */
        function push(at) {
            if (!ring.usable) {
                return
            }
            ring.move(at)
            const over = Math.max(-at, at - ring.way)
            if (over > endHit && !atEnd) {
                atEnd = true
                ring.stopped()
            } else if (over < endFree) {
                atEnd = false
            }
        }

        anchors.fill: parent
        preventStealing: true
        onPressed: mouse => {
            ring.forceActiveFocus(Qt.MouseFocusReason)
            ring.focusReason = Qt.MouseFocusReason
            turning = false
            atEnd = false
            start = along(mouse)
            begun = ring.position
        }
        onPositionChanged: mouse => {
            const way = along(mouse) - start
            if (!turning && Math.abs(way) > slack) {
                turning = true
                // It follows the finger without a jump over the slack.
                start += Math.sign(way) * slack
            }
            if (turning) {
                push(begun - (along(mouse) - start) / ring.octave)
            }
        }
        onReleased: mouse => {
            if (!turning) {
                const middle = (ring.upright ? height : width) / 2
                // A tap past an end goes to it.
                ring.turnTo(Math.max(0, Math.min(ring.way, ring.position + (along(mouse) - middle) / ring.octave)))
            }
            turning = false
        }
        onCanceled: turning = false
        onWheel: event => {
            const step = -event.angleDelta.y / notch / notches.perOctave
            // Only on and on against the same end does it add up.
            const end = beyond > 0 ? ring.way : 0
            if (beyond * step < 0 || ring.position !== end) {
                beyond = 0
            }
            const at = ring.position + beyond + step
            push(at)
            beyond = at - Math.max(0, Math.min(ring.way, at))
        }
    }
}
