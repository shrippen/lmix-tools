import QtQuick
import QtQuick.Shapes
import "."

/**
 * A learning path (Kante 1.25, for Kaiwa; web: `.path > .node`; decision D-6). A column of
 * nodes with a bar on the left and a sign, so the state never hangs on colour:
 *
 *   done     positive bar and a check
 *   current  accent bar, tinted surface and a filled square: the chosen node
 *   open     neutral bar and a hollow square: unlocked, to do, not the chosen node
 *   review   info bar and a diamond, indented as a side branch (repetition between units)
 *   locked   muted, dimmed, with `lockedText` after the meta line
 *
 * Every node but a locked one is a button: click, Enter or Space fire `activated(index)`.
 * KanteSteps stays for wizards (one line, no branches).
 *
 *   model  [{title: "An der Konbini", meta: "N5-03 · 2 von 4", state: "current"}, …]
 *
 * An entry may carry `text` (1.78): a sentence under title and meta, in the body font, wrapped,
 * never elided; the node grows with it. A screen reader hears it after the meta line.
 *
 * A node can be a card (1.86, Kaiwa's path as a way): `badge` is a small review pill under the
 * meta line ("2 fällig"), `image` a picture (a url) at the right, `actions` buttons inside the
 * node: [{id: "n5-03-a", text: "An der Konbini", emphasis: "primary"|"quiet"|"normal",
 * image: url (small, before the button)}], each fires `actionTriggered(index, id)`; the node
 * itself still fires `activated`. A screen reader hears the badge after the meta line.
 * `connected` joins the node bars into one line, a way. An entry with `folded: true` hides
 * until `foldedOpen`. One row after the nodes toggles `foldedOpen`: it reads `foldedText`
 * ("+ 6 gesperrt: …") while closed and `foldedOpenText` ("Weniger anzeigen") while open, stays
 * where it is (so focus stays) and tells a screen reader that it expands and whether it is
 * open. Without `foldedText` nothing folds. Defaults draw as before.
 */
Column {
    id: path

    property var model: []
    property string lockedText: "gesperrt"
    property string doneText: "erledigt"
    property string reviewText: "Wiederholung"
    property string currentText: "aktuell"
    property string openText: "offen"

    /** Join the bars of the nodes into one line. */
    property bool connected: false
    /** The toggle row for the nodes with `folded: true`; empty: nothing folds. */
    property string foldedText: ""
    /** The same row while the nodes show; empty keeps `foldedText`. */
    property string foldedOpenText: ""
    property bool foldedOpen: false

    signal activated(int index)
    signal actionTriggered(int index, string id)

    spacing: KanteStyle.unit(6)
    width: KanteStyle.unit(360)

    Accessible.role: Accessible.List

    readonly property bool folding: foldedText.length > 0 && model.some(m => m.folded === true)
    readonly property bool foldRowShown: folding
    // The last node of each pass: its bar ends there, unless more follow.
    readonly property int lastShown: model.length - 1
    readonly property int lastFolded: {
        for (let i = model.length - 1; i >= 0; i--) {
            if (model[i].folded === true) {
                return i
            }
        }
        return -1
    }

    // One node. The unfolded ones come first, then the toggle row, then the folded ones, so
    // Tab from the row reaches the first node it opened.
    Component {
        id: nodeDelegate
        Item {
            id: node
            required property int index
            required property var modelData
            property bool late: false
            readonly property string st: modelData.state || "locked"
            readonly property bool locked: st === "locked"
            readonly property var actions: modelData.actions || []
            readonly property string badge: modelData.badge || ""
            readonly property string image: modelData.image || ""
            // A card with more than text: the sign and texts sit at the top.
            readonly property bool rich: actions.length > 0 || badge.length > 0 || image.length > 0
            readonly property bool folded: path.folding && modelData.folded === true
            readonly property bool hidden: late ? !(folded && path.foldedOpen) : folded
            readonly property bool reaches: path.connected
                && (late ? node.index < path.lastFolded : (path.foldRowShown || node.index < path.lastShown))
            readonly property real indent: st === "review" ? KanteStyle.unit(26) : 0
            readonly property color tone: st === "done" ? KanteStyle.positiveTextColor
                : st === "current" ? KanteStyle.accentColor
                : st === "review" ? KanteStyle.infoColor : KanteStyle.frameColor
            readonly property string stateWord: st === "done" ? path.doneText : st === "current" ? path.currentText
                : st === "review" ? path.reviewText : st === "open" ? path.openText : path.lockedText

            width: path.width
            height: Math.max(KanteStyle.heightLarge, texts.implicitHeight + KanteStyle.unit(14),
                             pic.visible ? pic.height + KanteStyle.unit(14) : 0)
                    + (actionsColumn.visible ? actionsColumn.implicitHeight + KanteStyle.unit(6) : 0)
            visible: !hidden
            opacity: locked ? 0.55 : 1
            activeFocusOnTab: !locked

            Accessible.role: Accessible.ListItem
            Accessible.name: (modelData.title || "") + ", " + stateWord
            Accessible.description: [modelData.meta || "", badge, modelData.text || ""].filter(s => s.length > 0).join(". ")
            Accessible.onPressAction: if (!node.locked) path.activated(node.index)
            Keys.onReturnPressed: if (!node.locked) path.activated(node.index)
            Keys.onSpacePressed: if (!node.locked) path.activated(node.index)

            KantePolygon {
                x: node.indent
                width: parent.width - node.indent
                height: parent.height
                fillColor: node.st === "current" ? KanteStyle.tint(KanteStyle.accentColor, 0.12) : KanteStyle.cardColor
                cutTopRight: KanteStyle.active ? KanteStyle.unit(6) : 0
            }
            Rectangle {
                x: node.indent
                width: KanteStyle.unit(4)
                // Reaches the next node when the path is connected.
                height: parent.height + (node.reaches ? path.spacing : 0)
                color: node.tone
            }
            Shape {
                id: sign
                x: node.indent + KanteStyle.unit(16)
                y: node.rich ? KanteStyle.unit(14) : (parent.height - height) / 2
                width: KanteStyle.unit(12)
                height: width
                visible: !node.locked
                antialiasing: true
                ShapePath {
                    readonly property real s: sign.width
                    readonly property bool line: node.st === "done" || node.st === "open"
                    strokeWidth: line ? 2 : -1
                    strokeColor: node.st === "open" ? KanteStyle.mutedTextColor : line ? node.tone : "transparent"
                    fillColor: line ? "transparent" : node.tone
                    PathSvg {
                        path: {
                            const s = sign.width
                            if (node.st === "done") return "M " + 0.1 * s + " " + 0.55 * s + " L " + 0.4 * s + " " + 0.85 * s + " L " + 0.95 * s + " " + 0.15 * s
                            if (node.st === "review") return "M " + s / 2 + " 0 L " + s + " " + s / 2 + " L " + s / 2 + " " + s + " L 0 " + s / 2 + " Z"
                            if (node.st === "open") return "M 1 1 L " + (s - 1) + " 1 L " + (s - 1) + " " + (s - 1) + " L 1 " + (s - 1) + " Z"
                            return "M 0 0 L " + s + " 0 L " + s + " " + s + " L 0 " + s + " Z"
                        }
                    }
                }
            }
            Column {
                id: texts
                x: node.indent + KanteStyle.unit(40)
                y: node.rich ? KanteStyle.unit(7) : (parent.height - height) / 2
                width: parent.width - x - KanteStyle.unit(12) - (pic.visible ? pic.width + KanteStyle.unit(12) : 0)
                spacing: KanteStyle.unit(2)
                Text {
                    width: parent.width
                    text: KanteStyle.caps(node.modelData.title || "", font)
                    Accessible.name: node.modelData.title || ""
                    color: KanteStyle.strongTextColor
                    font: KanteStyle.titleFont(KanteStyle.defaultFont.pointSize)
                    elide: Text.ElideRight
                }
                Text {
                    width: parent.width
                    text: KanteStyle.caps([node.modelData.meta || "", node.locked ? path.lockedText : ""].filter(s => s.length > 0).join(" · "), font)
                    Accessible.name: [node.modelData.meta || "", node.locked ? path.lockedText : ""].filter(s => s.length > 0).join(" · ")
                    visible: text.length > 0
                    color: KanteStyle.mutedTextColor
                    font: KanteStyle.labelFont()
                    elide: Text.ElideRight
                }
                Text {
                    width: parent.width
                    text: node.modelData.text || ""
                    visible: text.length > 0
                    color: KanteStyle.textColor
                    font: KanteStyle.defaultFont
                    wrapMode: Text.Wrap
                }
                KantePill {
                    visible: node.badge.length > 0
                    status: KantePill.State.Review
                    text: node.badge
                    Accessible.ignored: true
                }
            }
            // Under the texts, the full width of the node: the node's buttons.
            Column {
                id: actionsColumn
                visible: node.actions.length > 0
                x: texts.x
                y: Math.max(texts.y + texts.height, pic.visible ? pic.y + pic.height : 0) + KanteStyle.unit(6)
                width: parent.width - x - KanteStyle.unit(12)
                spacing: KanteStyle.unit(6)
                Repeater {
                    model: node.actions
                    delegate: Row {
                        id: action
                        required property int index
                        required property var modelData
                        width: actionsColumn.width
                        spacing: KanteStyle.unit(8)
                        Image {
                            visible: !!action.modelData.image
                            source: action.modelData.image || ""
                            width: KanteStyle.unit(48)
                            height: KanteStyle.unit(24)
                            sourceSize.width: width
                            fillMode: Image.PreserveAspectFit
                            anchors.verticalCenter: parent.verticalCenter
                            Accessible.ignored: true
                        }
                        KanteButton {
                            width: parent.width - (parent.children[0].visible ? KanteStyle.unit(56) : 0)
                            text: action.modelData.text || ""
                            emphasis: action.modelData.emphasis === "primary" ? KanteButton.Emphasis.Primary
                                : action.modelData.emphasis === "quiet" ? KanteButton.Emphasis.Quiet : KanteButton.Emphasis.Normal
                            onClicked: path.actionTriggered(node.index, action.modelData.id || "")
                        }
                    }
                }
            }
            Image {
                id: pic
                visible: node.image.length > 0
                source: node.image
                x: parent.width - width - KanteStyle.unit(12)
                y: KanteStyle.unit(7)
                width: KanteStyle.unit(96)
                height: KanteStyle.unit(48)
                sourceSize.width: width
                fillMode: Image.PreserveAspectFit
                Accessible.ignored: true
            }
            KantePolygon {
                // Focus along the cut shape.
                visible: node.activeFocus
                x: node.indent
                width: parent.width - node.indent
                height: parent.height
                strokeColor: KanteStyle.focusColor
                strokeWidth: 2
                cutTopRight: KanteStyle.active ? KanteStyle.unit(6) : 0
            }
            TapHandler {
                enabled: !node.locked
                onTapped: { node.forceActiveFocus(Qt.MouseFocusReason); path.activated(node.index) }
            }
            HoverHandler { enabled: !node.locked; cursorShape: Qt.PointingHandCursor }
        }
    }

    Repeater {
        model: path.model
        delegate: nodeDelegate
    }

    // The folded nodes as one row (a toggle button); it stays, so focus stays on it.
    Item {
        id: fold
        visible: path.foldRowShown
        width: path.width
        height: Math.max(KanteStyle.heightLarge, foldLabel.implicitHeight + KanteStyle.unit(14))
        activeFocusOnTab: true

        Accessible.role: Accessible.Button
        Accessible.name: foldLabel.text
        Accessible.expandable: true
        Accessible.expanded: path.foldedOpen
        Accessible.onPressAction: path.foldedOpen = !path.foldedOpen
        Keys.onReturnPressed: path.foldedOpen = !path.foldedOpen
        Keys.onSpacePressed: path.foldedOpen = !path.foldedOpen

        KantePolygon {
            width: parent.width
            height: parent.height
            fillColor: KanteStyle.cardColor
            strokeColor: fold.activeFocus ? KanteStyle.focusColor : "transparent"
            strokeWidth: 2
            cutTopRight: KanteStyle.active ? KanteStyle.unit(6) : 0
        }
        // Bridges the gap to the first opened node, so a connected line runs on.
        Rectangle {
            width: KanteStyle.unit(4)
            height: parent.height + (path.connected && path.foldedOpen ? path.spacing : 0)
            color: KanteStyle.frameColor
        }
        Text {
            id: foldLabel
            x: KanteStyle.unit(40)
            anchors.verticalCenter: parent.verticalCenter
            width: parent.width - x - KanteStyle.unit(12)
            text: path.foldedOpen && path.foldedOpenText.length > 0 ? path.foldedOpenText : path.foldedText
            color: KanteStyle.mutedTextColor
            font: KanteStyle.defaultFont
            wrapMode: Text.Wrap
        }
        TapHandler { onTapped: { fold.forceActiveFocus(Qt.MouseFocusReason); path.foldedOpen = !path.foldedOpen } }
        HoverHandler { cursorShape: Qt.PointingHandCursor }
    }

    Repeater {
        model: path.folding && path.foldedOpen ? path.model : []
        delegate: nodeDelegate
        onItemAdded: (index, item) => item.late = true
    }
}
