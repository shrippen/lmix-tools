import QtQuick
import QtQuick.Controls as QQC2
import "."

/**
 * Steps of a process (a wizard): `model` is a list of labels, `current` the active index.
 * Every state has a shape besides its colour (Kante 1.27, WCAG 1.4.1), as `.steps` on the web:
 *
 *   done      green bar, a filled square with a check mark instead of the number
 *   current   thick accent bar, the number on a filled primary square, the step framed
 *             with a 2 px outline, its label in the strong text colour
 *   upcoming  thin bar, the number in a hollow square, muted label
 *   skipped   a passed step in `skipped` (1.49): muted 4 px bar, a dash in a hollow square,
 *             so a step the user left out never shows the done check (Kontra: latency)
 *   error     a step in `errors`, in whatever position: negative bar, an exclamation mark on a
 *             filled negative square, the label in the negative colour; the current step keeps
 *             its outline, in the negative colour
 *
 * `clickable`: a step is a button (click, Return, Enter or Space fire `activated(index)`),
 * reachable by Tab, with a frame under the pointer and focus brackets. Off by default: the steps
 * only show where a process stands.
 *
 * Screen readers hear each step as "Schritt 2 von 4: Erkennen, aktuell"; the words come
 * from `stepText` and `stateNames`, an app sets its translations once.
 *
 * `reached` (default none) lists steps that are done whatever their place, for goals met in any
 * order: such a step looks done and is heard as done (a current one "aktuell, erledigt"), the
 * current step keeps its marks. `celebrate(index, text, author)` pulses one step once (a halo in
 * the positive colour; no pulse with `KanteStyle.animate` off) and shows `text` for `cheerTime`
 * ms in a small card (a popup: over whatever comes later in the page, not cut by a clipping parent,
 * no focus) under the steps, over the author's name when given. The card takes no room: nothing moves. A screen reader hears it once, when it appears.
 *
 * Narrower than all labels need (a width set by a layout, e.g. half a laptop screen): only
 * the current step keeps its label, the others show their sign (Kante 1.39, `compact`).
 *
 *   ┌──────────────┬────┬────┬────┐
 *   │ ■01          │ □02│ □03│ □04│     compact: the current step named, the rest by number
 *   │ INSTRUMENT   │    │    │    │
 */
Item {
    id: steps

    property var model: []
    property int current: 0
    /** Words of a step for screen readers; %1 its number, %2 the count. */
    property string stepText: "Schritt %1 von %2"
    property var stateNames: ({ done: "erledigt", current: "aktuell", upcoming: "offen", skipped: "übersprungen", error: "Fehler" })
    /** Indexes of passed steps the user skipped (1.49). */
    property var skipped: []
    /** Indexes of steps that failed, whether passed, current or upcoming. */
    property var errors: []
    /** Indexes of steps that are done in any order, besides those before `current`. */
    property var reached: []
    /** Steps fire `activated` and take focus. */
    property bool clickable: false
    /** Least width of a step with its label (1.81); a smaller value fits more steps before
     *  the bar turns compact, e.g. 8 steps in 848 px. */
    property real minStepWidth: KanteStyle.unit(110)
    /** How long the text of `celebrate` stays, in ms. */
    property int cheerTime: 4000
    /** The text of `celebrate` while it shows; empty otherwise. */
    readonly property alias cheer: cheerText.text
    /** The name over the text of `celebrate`. */
    readonly property alias cheerAuthor: authorText.text

    /** A step was chosen: click, Return, Enter or Space; only with `clickable`. */
    signal activated(int index)
    /** A step pulses (from `celebrate`); not sent when motion is off. */
    signal celebrated(int index)

    property int _pulse: -1

    /** Pulses step `index` once and shows `text` (and `author` over it) for `cheerTime`. */
    function celebrate(index, text, author) {
        cheerText.text = text || ""
        authorText.text = author || ""
        cheerTimer.restart()
        if (!KanteStyle.animate) {
            return
        }
        // Reset first, so the same step can pulse twice.
        _pulse = -1
        _pulse = index
        celebrated(index)
    }

    property alias spacing: row.spacing

    /** Width all steps need with their labels: the sum of each step's named width, taken
     *  from its label (laid out whether shown or not), so it follows font changes. It sums
     *  the delegates made so far (the Repeater's `built`): created asynchronously (a Loader,
     *  a view's cache), they come after the count, and itemAt() alone does not notify. */
    readonly property real fullWidth: {
        let w = 0
        const made = Math.min(steps.count, repeater.built)
        for (let i = 0; i < made; i++) {
            const it = repeater.itemAt(i)
            w += it ? it.namedWidth : 0
        }
        return w + spacing * Math.max(0, steps.count - 1)
    }
    /** Too narrow for every label: only the current step keeps its label. The steps' own
     *  size is fullWidth, whatever they show (1.39), so only a width set from outside (a
     *  layout) makes them compact, and they leave it again when that width grows. */
    readonly property bool compact: width > 0 && width < fullWidth - 0.5
    readonly property alias count: repeater.count

    implicitWidth: fullWidth
    implicitHeight: row.implicitHeight

    Accessible.role: Accessible.List

    Timer {
        id: cheerTimer
        interval: steps.cheerTime
        onTriggered: {
            cheerText.text = ""
            authorText.text = ""
        }
    }

    Row {
        id: row
        spacing: 2

        Repeater {
            id: repeater
            model: steps.model
            /** Delegates made so far, for fullWidth. */
            property int built: 0
            onItemAdded: built++
            onItemRemoved: built--
            delegate: Item {
                id: step
                required property int index
                required property var modelData
                objectName: "step" + index
                // The pulsing step's halo stays above its neighbours.
                z: steps._pulse === index ? 1 : 0
                readonly property bool passed: index < steps.current
                readonly property bool skippedStep: passed && (steps.skipped || []).indexOf(index) >= 0
                readonly property bool reachedStep: (steps.reached || []).indexOf(index) >= 0
                readonly property bool done: (passed || reachedStep) && !skippedStep && !failed
                readonly property bool now: index === steps.current
                readonly property bool failed: (steps.errors || []).indexOf(index) >= 0
                readonly property string stateKey: failed ? "error" : (skippedStep ? "skipped" : (done ? "done" : (now ? "current" : "upcoming")))
                readonly property real signSize: Math.max(KanteStyle.unit(20), number.implicitHeight + KanteStyle.unit(4))
                readonly property bool named: !steps.compact || now
                /** Width with the label shown. */
                readonly property real namedWidth: Math.max(steps.minStepWidth, label.implicitWidth + KanteStyle.unit(24))
                width: named ? namedWidth : signSize + KanteStyle.unit(20)
                height: Math.max(KanteStyle.unit(60), label.y + label.implicitHeight + KanteStyle.unit(8))

                /** The word for a state; a failed current step says both, "aktuell, Fehler". */
                function stateWord(key) {
                    return steps.stateNames && steps.stateNames[key] !== undefined ? steps.stateNames[key] : key
                }

                activeFocusOnTab: steps.clickable
                function choose() {
                    if (steps.clickable) {
                        steps.activated(index)
                    }
                }
                Keys.onReturnPressed: choose()
                Keys.onEnterPressed: choose()
                Keys.onSpacePressed: choose()

                Accessible.role: steps.clickable ? Accessible.Button : Accessible.ListItem
                Accessible.onPressAction: choose()
                Accessible.name: steps.stepText.arg(index + 1).arg(steps.model ? steps.model.length : 0) + ": " + modelData
                                 + ", " + (now && stateKey !== "current" ? stateWord("current") + ", " : "") + stateWord(stateKey)

                Rectangle { anchors.fill: parent; color: KanteStyle.cardColor }
                Connections {
                    target: steps
                    function on_PulseChanged() {
                        if (steps._pulse === step.index) {
                            pulse.restart()
                        }
                    }
                }
                // The current step: a 2 px outline around the whole step.
                Rectangle {
                    anchors.fill: parent
                    visible: step.now
                    color: "transparent"
                    border.width: 2
                    border.color: step.failed ? KanteStyle.negativeTextColor : KanteStyle.accentTextColor
                }
                // Bar: 4 px done or skipped, 6 px current, 2 px upcoming.
                Rectangle {
                    width: parent.width
                    height: KanteStyle.unit(step.now ? 6 : (step.passed || step.reachedStep || step.failed ? 4 : 2))
                    color: step.failed ? KanteStyle.negativeTextColor : step.done ? KanteStyle.positiveTextColor
                         : (step.now ? KanteStyle.accentColor : (step.skippedStep ? KanteStyle.mutedTextColor : KanteStyle.frameColor))
                }
                // Sign: check on a filled square (done), number on a filled square (current),
                // number in a hollow square (upcoming).
                Rectangle {
                    id: sign
                    x: KanteStyle.unit(10)
                    y: KanteStyle.unit(12)
                    width: step.signSize
                    height: step.signSize
                    color: step.failed ? KanteStyle.negativeTextColor : step.done ? KanteStyle.positiveTextColor : (step.now ? KanteStyle.primaryColor : "transparent")
                    border.width: step.done || step.now || step.failed ? 0 : 1
                    border.color: KanteStyle.mutedTextColor
                    KanteTick {
                        visible: step.done
                        anchors.centerIn: parent
                        width: parent.width - KanteStyle.unit(6)
                        height: width
                        checked: true
                        color: KanteStyle.inkOn(KanteStyle.positiveTextColor)
                    }
                    Text {
                        id: number
                        visible: !step.done
                        anchors.centerIn: parent
                        text: step.failed ? "!" : step.skippedStep ? "–" : (step.index + 1 < 10 ? "0" : "") + (step.index + 1)
                        color: step.failed ? KanteStyle.inkOn(KanteStyle.negativeTextColor) : step.now ? KanteStyle.primaryTextColor : KanteStyle.mutedTextColor
                        font: KanteStyle.monoFont(KanteStyle.labelFont().pointSize, step.now || step.failed)
                    }
                }
                // Clickable: a frame under the pointer, brackets for keyboard focus.
                Item {
                    anchors.fill: parent
                    Rectangle {
                        anchors.fill: parent
                        visible: steps.clickable && hover.hovered && !step.now
                        color: "transparent"
                        border.width: 2
                        border.color: KanteStyle.frameColor
                    }
                    KanteBrackets {
                        anchors.fill: parent
                        active: steps.clickable && step.activeFocus
                    }
                }
                // `celebrate`: a halo in the positive colour that comes and goes once.
                Rectangle {
                    id: halo
                    z: 1
                    anchors.fill: parent
                    anchors.margins: -KanteStyle.unit(4)
                    color: "transparent"
                    border.width: 3
                    border.color: KanteStyle.positiveTextColor
                    opacity: 0
                    SequentialAnimation on opacity {
                        id: pulse
                        running: false
                        NumberAnimation { to: 1; duration: KanteStyle.duration }
                        NumberAnimation { to: 0; duration: KanteStyle.duration * 2 }
                    }
                }
                Text {
                    id: label
                    visible: step.named
                    x: KanteStyle.unit(10)
                    y: sign.y + sign.height + KanteStyle.unit(2)
                    text: KanteStyle.caps(step.modelData, font)
                    Accessible.name: step.modelData
                    color: step.failed ? KanteStyle.negativeTextColor : step.now ? KanteStyle.strongTextColor : KanteStyle.mutedTextColor
                    font: KanteStyle.headingFont(KanteStyle.defaultFont.pointSize)
                }

                HoverHandler {
                    id: hover
                    enabled: steps.clickable
                    cursorShape: Qt.PointingHandCursor
                }
                TapHandler {
                    enabled: steps.clickable
                    onTapped: {
                        step.forceActiveFocus()
                        step.choose()
                    }
                }
            }
        }
    }

    // The text of `celebrate`: a popup, so it draws over whatever comes later in the page and
    // is not cut by a clipping parent. No focus, no modal, no closing by itself; it follows its
    // parent when the page scrolls, and margins 0 keep it inside the window. For `cheerTime` it
    // takes the clicks on its own area and stays even when the steps are scrolled out of view.
    QQC2.Popup {
        id: bubble
        objectName: "cheerCard"
        parent: steps
        x: 0
        y: row.implicitHeight + KanteStyle.unit(8)
        visible: cheerText.text.length > 0
        modal: false
        focus: false
        closePolicy: QQC2.Popup.NoAutoClose
        padding: 0
        margins: 0
        width: Math.min(Math.max(cheerText.implicitWidth, authorText.implicitWidth) + KanteStyle.unit(32),
                        Math.max(steps.width, KanteStyle.unit(160)))
        height: bubbleColumn.implicitHeight + KanteStyle.unit(22)
        enter: null
        exit: null
        background: KanteCard {
            color: KanteStyle.cardColor
            barColor: KanteStyle.accentColor
        }
        contentItem: Item {
            Accessible.role: Accessible.AlertMessage
            Accessible.name: (authorText.text.length > 0 ? authorText.text + ": " : "") + cheerText.text
            Column {
                id: bubbleColumn
                x: KanteStyle.unit(16)
                y: KanteStyle.unit(14)
                width: parent.width - KanteStyle.unit(32)
                Text {
                    id: authorText
                    visible: text.length > 0
                    width: parent.width
                    color: KanteStyle.mutedTextColor
                    font: KanteStyle.smallFont
                }
                Text {
                    id: cheerText
                    width: parent.width
                    wrapMode: Text.Wrap
                    color: KanteStyle.strongTextColor
                    font: KanteStyle.studyFont()
                }
            }
        }
    }
}
