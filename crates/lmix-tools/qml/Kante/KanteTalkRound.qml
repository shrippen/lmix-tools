import QtQuick
import QtQuick.Shapes
import "."

/**
 * The round talk button (for Kaiwa's talk bar; web: none yet): a disc with a mark
 * per state and one line of words under it. It shares the states, the logic and the words of
 * KanteTalkButton (`KanteTalkButton.State`, `.Mode`, the same `titles`, `hints`, `hint`), only
 * drawn as a disc. Each state has a shape of its own next to its colour, so it never hangs on
 * colour:
 *
 *   Ready      microphone on the primary disc
 *   Listening  stop square, a ring that grows with `level` (0..1)
 *   Thinking   diamond, info ring (no action)
 *   Speaking   three bars, positive ring; a click interrupts
 *   Error      triangle, negative ring; a click asks for the remedy
 *
 * The app owns the state: the button only says what the person did (talkStarted, talkEnded,
 * interruptRequested, errorActionRequested). Space and Enter work like the mouse (Space held in
 * Hold mode). The line under the disc is what a screen reader hears. `readyText` replaces the
 * line while ready (default: the hint of the mode). `diameter` defaults to unit(84); the item
 * leaves room around the disc for the level ring.
 *
 *   KanteTalkRound { talkState: session.state; level: mic.level; onTalkStarted: mic.start() }
 */
Item {
    id: talk

    property int talkState: KanteTalkButton.State.Ready
    property int mode: KanteTalkButton.Mode.Hold
    /** Input level 0..1 while listening. */
    property real level: 0
    property var titles: ["Sprechen", "Hört zu", "Denkt nach", "Spricht", "Kein Mikrofon"]
    property var hints: ["Leertaste halten", "Loslassen zum Senden", "", "Tippen zum Unterbrechen", "Einstellungen öffnen"]
    /** Overrides the second line of the current state. */
    property string hint: ""
    /** The words under the disc while ready; empty: the hint of the mode. */
    property string readyText: ""
    property real diameter: KanteStyle.unit(84)

    signal talkStarted()
    signal talkEnded()
    signal interruptRequested()
    signal errorActionRequested()

    readonly property bool listening: talkState === KanteTalkButton.State.Listening
    readonly property string title: titles[talkState] || ""
    readonly property string hintText: hint.length > 0 ? hint
        : (talkState === KanteTalkButton.State.Ready && mode === KanteTalkButton.Mode.Toggle ? "Leertaste" : (hints[talkState] || ""))
    // Ready says how to talk; the other states say what is going on, then what to do.
    readonly property string line: talkState === KanteTalkButton.State.Ready
        ? (readyText.length > 0 ? readyText : hintText)
        : hintText.length === 0 ? title : title + " · " + hintText

    // The mark's room inside the disc, and the room the level ring needs around it.
    readonly property real mark: diameter * 0.4
    readonly property real reach: diameter * 0.14
    readonly property color ring: {
        switch (talkState) {
        case KanteTalkButton.State.Thinking: return KanteStyle.infoColor
        case KanteTalkButton.State.Speaking: return KanteStyle.positiveTextColor
        case KanteTalkButton.State.Error: return KanteStyle.negativeTextColor
        default: return KanteStyle.accentColor
        }
    }
    readonly property bool filled: talkState === KanteTalkButton.State.Ready || listening
    readonly property color fill: filled ? KanteStyle.primaryColor : KanteStyle.cardColor
    readonly property color ink: filled ? KanteStyle.primaryTextColor : ring

    implicitWidth: Math.max(diameter + 2 * reach, label.implicitWidth)
    implicitHeight: diameter + 2 * reach + label.implicitHeight + KanteStyle.unit(4)
    opacity: enabled ? 1 : 0.45

    activeFocusOnTab: true
    Accessible.role: Accessible.Button
    Accessible.name: line
    Accessible.onPressAction: talk.click()

    function press() {
        if (talkState === KanteTalkButton.State.Ready) {
            talkStarted()
        } else if (talkState === KanteTalkButton.State.Listening && mode === KanteTalkButton.Mode.Toggle) {
            talkEnded()
        } else if (talkState === KanteTalkButton.State.Speaking) {
            interruptRequested()
        } else if (talkState === KanteTalkButton.State.Error) {
            errorActionRequested()
        }
    }
    function release() {
        if (listening && mode === KanteTalkButton.Mode.Hold) talkEnded()
    }
    /** One activation without holding (Enter, a screen reader's press): toggles in both modes. */
    function click() {
        if (listening) talkEnded()
        else press()
    }

    Keys.onPressed: event => {
        if (event.key === Qt.Key_Space && !event.isAutoRepeat) { talk.press(); event.accepted = true }
        else if (event.key === Qt.Key_Return || event.key === Qt.Key_Enter) { talk.click(); event.accepted = true }
    }
    Keys.onReleased: event => {
        if (event.key === Qt.Key_Space && !event.isAutoRepeat) { talk.release(); event.accepted = true }
    }

    // Listening: a ring that grows with the level of the voice, within `reach`.
    Rectangle {
        anchors.horizontalCenter: parent.horizontalCenter
        y: talk.reach
        width: talk.diameter
        height: talk.diameter
        radius: width / 2
        visible: talk.listening
        color: "transparent"
        border.width: KanteStyle.unit(3)
        border.color: KanteStyle.accentColor
        scale: 1 + Math.min(1, talk.level) * 2 * talk.reach / talk.diameter * 0.85
        opacity: 0.6
    }
    Rectangle {
        id: plate
        anchors.horizontalCenter: parent.horizontalCenter
        y: talk.reach
        width: talk.diameter
        height: talk.diameter
        radius: width / 2
        color: talk.fill
        border.width: talk.talkState === KanteTalkButton.State.Ready || talk.listening ? 0 : KanteStyle.unit(3)
        border.color: talk.ring

        // Ready: microphone.
        Item {
            anchors.centerIn: parent
            width: talk.mark
            height: talk.mark
            visible: talk.talkState === KanteTalkButton.State.Ready
            Rectangle {
                x: parent.width * 0.375
                y: 0
                width: parent.width * 0.25
                height: parent.height * 0.5
                radius: width / 2
                color: talk.ink
            }
            Shape {
                anchors.fill: parent
                antialiasing: true
                ShapePath {
                    strokeWidth: KanteStyle.unit(2)
                    strokeColor: talk.ink
                    fillColor: "transparent"
                    capStyle: ShapePath.RoundCap
                    PathSvg {
                        path: {
                            const s = talk.mark
                            return "M " + s * 0.2 + " " + s * 0.45 + " A " + s * 0.3 + " " + s * 0.3 + " 0 0 0 " + s * 0.8 + " " + s * 0.45
                                + " M " + s * 0.5 + " " + s * 0.75 + " L " + s * 0.5 + " " + s
                        }
                    }
                }
            }
        }
        // Listening: stop square.
        Rectangle {
            anchors.centerIn: parent
            width: talk.mark * 0.7
            height: width
            visible: talk.listening
            color: talk.ink
        }
        // Thinking: diamond, error: triangle.
        Shape {
            anchors.centerIn: parent
            width: talk.mark
            height: talk.mark
            visible: talk.talkState === KanteTalkButton.State.Thinking || talk.talkState === KanteTalkButton.State.Error
            antialiasing: true
            ShapePath {
                strokeWidth: -1
                fillColor: talk.ink
                PathSvg {
                    path: {
                        const s = talk.mark
                        return talk.talkState === KanteTalkButton.State.Thinking
                            ? "M " + s / 2 + " 0 L " + s + " " + s / 2 + " L " + s / 2 + " " + s + " L 0 " + s / 2 + " Z"
                            : "M " + s / 2 + " 0 L " + s + " " + s + " L 0 " + s + " Z"
                    }
                }
            }
        }
        // Speaking: three bars of different heights.
        Row {
            anchors.centerIn: parent
            spacing: talk.mark * 0.12
            visible: talk.talkState === KanteTalkButton.State.Speaking
            Repeater {
                model: [0.5, 1, 0.7]
                delegate: Rectangle {
                    required property real modelData
                    anchors.verticalCenter: parent.verticalCenter
                    width: talk.mark * 0.18
                    height: talk.mark * modelData
                    color: talk.ink
                }
            }
        }
        // The focus: a cyan ring outside the disc.
        Rectangle {
            visible: talk.activeFocus
            anchors.fill: parent
            anchors.margins: -KanteStyle.unit(4)
            radius: width / 2
            color: "transparent"
            border.width: 2
            border.color: KanteStyle.focusColor
        }
    }

    Text {
        id: label
        anchors.top: plate.bottom
        anchors.topMargin: talk.reach + KanteStyle.unit(4)
        anchors.horizontalCenter: parent.horizontalCenter
        text: talk.line
        Accessible.ignored: true
        color: KanteStyle.textColor
        font: KanteStyle.defaultFont
    }

    TapHandler {
        onPressedChanged: {
            if (pressed) {
                talk.forceActiveFocus(Qt.MouseFocusReason)
                talk.press()
            } else {
                talk.release()
            }
        }
    }
    HoverHandler { cursorShape: talk.talkState === KanteTalkButton.State.Thinking ? Qt.ArrowCursor : Qt.PointingHandCursor }
}
