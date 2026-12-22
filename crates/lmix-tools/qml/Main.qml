import QtQuick
import QtQml
import QtQuick.Window
import Kante
import org.lmix.tools

/**
 * The monitor's window: one source, its controls over the picture.
 *
 *   ┌──────────────────────────────┐
 *   │ MonitorView (picture, helps) │   full screen on all screens: the
 *   │                              │   other ones each get a window with
 *   │ [Source] [View] [Sound] [⛶]  │   a MonitorView of their own
 *   └──────────────────────────────┘
 *
 * `options` is what the user chose, `now` what the source is like. Both
 * are plain objects from MonitorCore; `change()` is the only way to write.
 */
Window {
    id: window

    property var options: JSON.parse(monitorCore.options())
    property var now: JSON.parse(monitorCore.state())
    readonly property var view: options.view
    property bool placed: false
    readonly property bool windowed: view.fullscreen === "off"
    readonly property int pollMs: 100
    readonly property int idleMs: 3000

    /** Writes options: `change(o => o.muted = true)`. */
    function change(edit) {
        const next = JSON.parse(JSON.stringify(options))
        edit(next)
        options = next
        monitorCore.setOptions(JSON.stringify(next))
    }

    function toggleFullscreen() {
        change(o => o.view.fullscreen = windowed ? "one" : "off")
    }

    /** Size and place are kept once the user let go of the window. */
    function keepPlace() {
        if (windowed && visibility === Window.Windowed) {
            placeTimer.restart()
        }
    }

    title: options.source === "" ? qsTr("Monitor") : qsTr("%1 – Monitor").arg(options.source)
    color: KanteStyle.stageColor
    minimumWidth: KanteStyle.unit(480)
    minimumHeight: KanteStyle.unit(270)
    flags: Qt.Window | (view.onTop ? Qt.WindowStaysOnTopHint : 0) | (view.frameless ? Qt.FramelessWindowHint : 0)
    // The window manager asks for the place once, when the window appears.
    visibility: !placed ? Window.Hidden : windowed ? Window.Windowed : Window.FullScreen

    Component.onCompleted: {
        width = view.width
        height = view.height
        if (view.x !== null && view.y !== null) {
            x = view.x
            y = view.y
        }
        placed = true
    }
    onXChanged: keepPlace()
    onYChanged: keepPlace()
    onWidthChanged: keepPlace()
    onHeightChanged: keepPlace()
    onClosing: Qt.quit()

    Binding {
        target: KanteStyle
        property: "kind"
        value: ({ kante: KanteStyle.Kind.Kante, kanteLight: KanteStyle.Kind.KanteLight, system: KanteStyle.Kind.System })[window.view.style]
    }

    MonitorCore {
        id: monitorCore
    }

    Timer {
        interval: window.pollMs
        running: true
        repeat: true
        onTriggered: window.now = JSON.parse(monitorCore.state())
    }

    Timer {
        id: placeTimer
        interval: 500
        onTriggered: window.change(o => Object.assign(o.view, {
            x: window.x, y: window.y, width: window.width, height: window.height
        }))
    }

    MonitorView {
        id: screenView
        anchors.fill: parent
        core: monitorCore
        options: window.options
        now: window.now
    }

    // Not `Keys`: they would end at the first button clicked. For every
    // screen's window.
    component Key: Shortcut {
        context: Qt.ApplicationShortcut
        autoRepeat: false
    }

    Key {
        sequences: ["F", "F11"]
        onActivated: window.toggleFullscreen()
    }
    Key {
        sequence: "Esc"
        // An open panel closes first; another screen may have the keyboard.
        onActivated: controls.panelOpen ? controls.closePanels()
                                        : window.change(o => o.view.fullscreen = "off")
    }
    Key {
        sequence: "M"
        onActivated: window.change(o => o.muted = !o.muted)
    }
    Key {
        sequence: "I"
        onActivated: window.change(o => o.view.values = !o.view.values)
    }

    // Over the picture: the video item takes the pointer for itself.
    Item {
        anchors.fill: parent

        HoverHandler {
            id: pointer
            // Another picture under a resting pointer is no movement.
            property point last
            onPointChanged: {
                if (point.position !== last) {
                    last = point.position
                    idleTimer.restart()
                }
            }
            cursorShape: controls.shown ? Qt.ArrowCursor : Qt.BlankCursor
        }
        TapHandler {
            onTapped: idleTimer.restart()
            onDoubleTapped: window.toggleFullscreen()
        }
        // A window without a frame is moved by its picture.
        DragHandler {
            enabled: window.view.frameless && window.windowed
            target: null
            onActiveChanged: if (active) {
                window.startSystemMove()
            }
        }
        Timer {
            id: idleTimer
            interval: window.idleMs
            running: true
        }
    }

    ControlBar {
        id: controls
        anchors {
            left: parent.left
            right: parent.right
            bottom: parent.bottom
            margins: KanteStyle.unit(12)
        }
        shown: idleTimer.running || busy || window.now.signal === "none"
        options: window.options
        now: window.now
        onChange: edit => window.change(edit)
        onToggleFullscreen: window.toggleFullscreen()
        onFindOutputs: monitorCore.findOutputs()
    }

    // The other screens.
    Instantiator {
        model: window.view.fullscreen === "all"
            ? Application.screens.filter(screen => screen.name !== window.screen.name) : []

        Window {
            required property var modelData

            screen: modelData
            x: modelData.virtualX
            y: modelData.virtualY
            visibility: Window.FullScreen
            color: KanteStyle.stageColor
            title: window.title

            MonitorView {
                anchors.fill: parent
                core: monitorCore
                options: window.options
                now: window.now
            }
        }
    }
}
