pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Templates as T
import "."

/**
 * A wheel to choose one of a few options that clicks into each, as the ring of a machine: the
 * views or focal lengths of a camera monitor. It lies over a live picture (stage colours).
 *
 *   names         the options, short ("FLSCLR"); `spoken` their full names for a screen reader
 *   currentIndex  the option at the mark; set by the wheel, and by the app
 *   orientation   Qt.Vertical (default, a side bar) or Qt.Horizontal (above a shutter)
 *   stepSize      from one option to the next (default max(44, unit(44)))
 *   grip          how hard it clings to an option while dragged: 0 moves with the finger, 1 hard
 *
 * Drag it, tap an option, turn the mouse wheel, or use the arrow keys, Home and End. Let go, it falls
 * into the nearest option without swinging. At either end it hardly gives.
 *
 *   activated(index)  the person chose another option
 *   detent()          it clicked into an option: the app lets the device tick (Kante reaches no motor)
 *   grain()           dragged, it ran a quarter of the way to the next option: a fine tick, so the
 *                     hand feels the wheel run and not only arrive
 *   stopped()         it was turned against its end: a firmer, double tick
 */
// A Control for its visualFocus: the ring shows for Tab, not for a touch.
T.Control {
    id: wheel

    property var names: []
    property var spoken: names
    property int currentIndex: 0
    property int orientation: Qt.Vertical
    property real stepSize: Math.max(44, KanteStyle.unit(44))
    property real grip: 0.55
    readonly property int last: names.length - 1
    readonly property bool upright: orientation === Qt.Vertical
    /** Where the wheel stands, in options; between two while it is dragged. */
    readonly property real position: reel.at
    /** The option at the mark: currentIndex, or the last one while the list is shorter than that. An empty list is not filled yet: it waits. */
    readonly property int chosen: last < 0 ? currentIndex : Math.max(0, Math.min(last, currentIndex))

    signal activated(int index)
    signal detent()
    signal grain()
    signal stopped()

    /** Turns to an option as the person does; past an end it stays and says so. */
    function turnTo(index) {
        const to = Math.max(0, Math.min(last, index))
        if (to !== index) {
            stopped()
        }
        choose(to)
        reel.settle()
    }

    function choose(index) {
        if (index === chosen || last < 0) {
            return
        }
        reel.filled = true
        currentIndex = index
        detent()
        activated(index)
    }

    /** The place for a finger at `x` options: slow near an option, quick between two. */
    function clung(x) {
        const near = Math.round(x)
        const off = x - near

        return near + Math.sign(off) * Math.pow(Math.abs(off) * 2, 1 + 2 * grip) / 2
    }

    /** The finger's place for a wheel that stands at `at`: the way back from clung(). */
    function loose(at) {
        const near = Math.round(at)
        const off = at - near

        return near + Math.sign(off) * Math.pow(Math.abs(off) * 2, 1 / (1 + 2 * grip)) / 2
    }

    implicitWidth: upright ? KanteStyle.unit(72) : 5 * stepSize
    implicitHeight: upright ? 5 * stepSize : Math.max(48, KanteStyle.unit(48))
    focusPolicy: Qt.StrongFocus
    clip: true
    onLastChanged: {
        reel.filled = reel.filled && last >= 0
        Qt.callLater(() => { reel.filled = wheel.last >= 0 })
    }
    onChosenChanged: {
        if (!reel.filled) {
            reel.stand()
        } else if (!touch.turning) {
            reel.settle()
        }
    }
    Component.onCompleted: {
        reel.stand()
        Qt.callLater(() => { reel.filled = wheel.last >= 0 })
    }

    Keys.onPressed: event => {
        const steps = { [Qt.Key_Down]: 1, [Qt.Key_Right]: 1, [Qt.Key_Up]: -1, [Qt.Key_Left]: -1 }
        if (steps[event.key] !== undefined) {
            wheel.turnTo(wheel.chosen + steps[event.key])
        } else if (event.key === Qt.Key_Home) {
            wheel.turnTo(0)
        } else if (event.key === Qt.Key_End) {
            wheel.turnTo(wheel.last)
        } else {
            return
        }
        event.accepted = true
        // Turned by key after a touch: the ring shows from now on.
        wheel.focusReason = Qt.TabFocusReason
    }

    Accessible.role: Accessible.Slider
    Accessible.name: spoken[chosen] ?? ""
    Accessible.focusable: true
    Accessible.onIncreaseAction: turnTo(chosen + 1)
    Accessible.onDecreaseAction: turnTo(chosen - 1)

    // Dark enough that the chosen option is read over a white picture.
    KantePolygon {
        objectName: "kanteWheelGround"
        anchors.fill: parent
        fillColor: Qt.alpha(KanteStyle.stageColor, 0.75)
        strokeColor: wheel.visualFocus ? KanteStyle.focusColor : Qt.alpha(KanteStyle.stageTextColor, 0.4)
        strokeWidth: wheel.visualFocus ? 2 : KanteStyle.borderWidth
        cutTopRight: KanteStyle.cutSmall
    }

    // The mark the chosen option stands at.
    Rectangle {
        objectName: "kanteWheelMark"
        width: wheel.upright ? KanteStyle.unit(3) : wheel.stepSize * 0.6
        height: wheel.upright ? wheel.stepSize * 0.6 : KanteStyle.unit(3)
        x: wheel.upright ? 0 : (wheel.width - width) / 2
        y: wheel.upright ? (wheel.height - height) / 2 : wheel.height - height
        color: KanteStyle.readable(KanteStyle.primaryColor, KanteStyle.stageColor)
    }

    Item {
        id: reel

        property real at: 0
        // The list has stood since it was filled: only then is a change of the option seen moving.
        // An app that looks its option up in the list has it a moment after the list.
        property bool filled: false

        /** Into the nearest option, quickly and without swinging over. */
        function settle() {
            fall.stop()
            fall.to = wheel.chosen
            fall.start()
        }

        /** At its option at once: it is not seen moving when the page opens. */
        function stand() {
            fall.stop()
            at = wheel.chosen
        }

        anchors.fill: parent

        NumberAnimation {
            id: fall

            target: reel
            property: "at"
            duration: KanteStyle.durationFast
            easing.type: Easing.OutCubic
        }

        Repeater {
            model: wheel.names

            Item {
                id: option

                required property string modelData
                required property int index
                readonly property real off: index - reel.at
                readonly property bool chosen: index === wheel.chosen
                // Not the primary colour: it is made for a ground of its own, not for a picture.
                readonly property color ink: KanteStyle.stageTextColor

                objectName: "kanteWheelOption"
                width: wheel.upright ? wheel.width : wheel.stepSize
                height: wheel.upright ? wheel.stepSize : wheel.height
                x: wheel.upright ? 0 : (wheel.width - width) / 2 + off * wheel.stepSize
                y: wheel.upright ? (wheel.height - height) / 2 + off * wheel.stepSize : 0
                opacity: Math.max(0.25, 1 - Math.abs(off) * 0.3)

                Text {
                    anchors.centerIn: parent
                    width: Math.min(implicitWidth, parent.width - KanteStyle.unit(8))
                    text: option.modelData
                    font: KanteStyle.headingFont(KanteStyle.defaultFont.pointSize)
                    fontSizeMode: Text.HorizontalFit
                    minimumPointSize: KanteStyle.smallFont.pointSize * 0.8
                    color: option.ink
                }

                // A notch between this option and the next.
                Rectangle {
                    visible: option.index < wheel.last
                    width: wheel.upright ? KanteStyle.unit(6) : KanteStyle.borderWidth
                    height: wheel.upright ? KanteStyle.borderWidth : KanteStyle.unit(6)
                    x: wheel.upright ? parent.width - width : parent.width
                    y: wheel.upright ? parent.height : 0
                    color: Qt.alpha(KanteStyle.stageTextColor, 0.6)
                }
            }
        }
    }

    MouseArea {
        id: touch

        // Pixels before a press becomes a turn, and a wheel's angle for one option.
        readonly property real slack: KanteStyle.unit(6)
        readonly property int notch: 120
        // Options past the last one before the next is chosen: more than half, so a finger that
        // trembles between two does not flutter. At an end: where it says stop, and where it forgets.
        readonly property real reach: 0.6
        readonly property real endHit: 0.35
        readonly property real endFree: 0.2
        // Grains from one option to the next, the option itself among them.
        readonly property int grains: 4
        // The grain felt last. The next counts from 0.9 of the way on: a trembling finger feels none.
        property int felt: 0
        property bool turning: false
        property bool atEnd: false
        property real from: 0
        property real start: 0
        property real angle: 0

        function along(mouse) { return wheel.upright ? mouse.y : mouse.x }

        /** A grain where the finger passed one; none at an option (it clicks). */
        function run(at) {
            if (Math.abs(at * grains - felt) < 0.9) {
                return
            }
            felt = Math.round(at * grains)
            if (felt % grains !== 0) {
                wheel.grain()
            }
        }

        function finish() {
            if (turning) {
                wheel.choose(Math.round(reel.at))
            }
            turning = false
            reel.settle()
        }

        anchors.fill: parent
        preventStealing: true
        onPressed: mouse => {
            fall.stop()
            wheel.forceActiveFocus(Qt.MouseFocusReason)
            // Also where it had the focus from a key.
            wheel.focusReason = Qt.MouseFocusReason
            start = along(mouse)
            from = wheel.loose(reel.at)
            felt = Math.round(from * grains)
            atEnd = false
        }
        onPositionChanged: mouse => {
            const way = along(mouse) - start
            turning = turning || Math.abs(way) > slack
            if (!turning) {
                return
            }

            const asked = from - way / wheel.stepSize
            const inside = Math.max(0, Math.min(wheel.last, asked))
            const over = asked - inside
            if (Math.abs(inside - wheel.chosen) > reach) {
                const ahead = inside > wheel.chosen ? Math.ceil(inside * grains) : Math.floor(inside * grains)
                wheel.choose(Math.round(inside))
                // The click stands alone: no grain right behind it.
                felt = ahead
            }
            run(inside)
            // It gives a little past its end, never to the next option.
            reel.at = wheel.clung(inside) + Math.max(-0.18, Math.min(0.18, over * 0.2))

            if (Math.abs(over) > endHit && !atEnd) {
                atEnd = true
                wheel.stopped()
            } else if (Math.abs(over) < endFree) {
                atEnd = false
            }
        }
        onReleased: mouse => {
            if (!turning) {
                const middle = (wheel.upright ? height : width) / 2
                wheel.turnTo(Math.round(reel.at + (along(mouse) - middle) / wheel.stepSize))
            }
            finish()
        }
        onCanceled: finish()
        onWheel: event => {
            angle += event.angleDelta.y
            const steps = Math.trunc(angle / notch)
            if (steps === 0) {
                return
            }
            angle -= steps * notch
            wheel.turnTo(wheel.chosen - steps)
        }
    }
}
