import QtQuick
import "."

/**
 * An inline choice in running text (a cloze, Kante 1.87, from klang): a sentence with words that
 * cycle through their options when tapped ("Es ist [spät]. Ich bin [müde] ..."). For a word
 * game, a language lesson, a form letter with variants. The text wraps like normal text, at the
 * spaces; a choice is a word of its own.
 *   model    the parts in order: `{text: "Es ist "}` plain text, `{choices: ["früh", "spät"],
 *            index: 1}` a choice with the option shown first (`index` default 0)
 *   font     the text's font, KanteStyle.defaultFont
 *   color    plain text, KanteStyle.textColor
 *   choiceColor  the choices, KanteStyle.accentTextColor; they are underlined too, so the colour
 *            is not the only sign that a word can be tapped
 *   text     the sentence as it reads now (read only), indexOf(part), textOf(part), cycle(part)
 *   chosen(part, index)   a choice moved to option `index`; `part` is its place in `model`. The
 *            component keeps the picks itself; an app that stores them writes `index` back into
 *            its model (that resets the picks to the model, the same values)
 * A choice takes Tab focus with a frame in the focus colour; Enter, Return or Space, a click or a
 * tap move to the next option (the last to the first). It shows the options as a tip on hover and
 * focus (`KanteHoverTip`) and screen readers hear it as a button named with its word and
 * described with the options. Kante, Kante Light and System look the same apart from the style's
 * colours and the tip.
 */
Flow {
    id: root

    property var model: []
    property font font: KanteStyle.defaultFont
    property color color: KanteStyle.textColor
    property color choiceColor: KanteStyle.accentTextColor

    /** Option shown per part (-1 for plain text); reset whenever `model` changes. */
    property var _picks: _initialPicks()

    /** A choice moved to option `index`. */
    signal chosen(int part, int index)

    /** The sentence as it reads now. */
    readonly property string text: {
        let out = ""
        for (let part = 0; part < model.length; part++) {
            out += textOf(part)
        }
        return out
    }

    // The words as items: a choice or one word of text with whether a space follows it.
    readonly property var _tokens: _split()
    readonly property real _gap: spaceProbe.advanceWidth

    spacing: 0

    function _initialPicks() {
        return model.map(p => p.choices ? (p.index || 0) : -1)
    }

    function _split() {
        const out = []
        const word = /(\s*)(\S+)(\s*)/g
        for (let part = 0; part < model.length; part++) {
            const p = model[part]
            if (p.choices) {
                out.push({ part: part, choice: true, text: "", space: false })
                continue
            }

            const plain = p.text || ""
            // Space that starts a part belongs to the word before it.
            if (out.length > 0 && /^\s/.test(plain)) {
                out[out.length - 1].space = true
            }
            word.lastIndex = 0
            let m
            while ((m = word.exec(plain)) !== null) {
                out.push({ part: part, choice: false, text: m[2], space: m[3].length > 0 })
            }
        }
        return out
    }

    onModelChanged: _picks = _initialPicks()

    function indexOf(part) {
        return part >= 0 && part < _picks.length && part < model.length ? _picks[part] : -1
    }

    function textOf(part) {
        const p = model[part]
        if (!p) {
            return ""
        }
        if (!p.choices) {
            return p.text || ""
        }

        // The picks catch up with a new model a moment later.
        const index = indexOf(part)
        return String(p.choices[index >= 0 && index < p.choices.length ? index : 0])
    }

    /** Moves the choice at `part` to its next option. */
    function cycle(part) {
        const index = indexOf(part)
        if (index < 0 || !enabled) {
            return
        }
        const next = (index + 1) % model[part].choices.length
        const picks = _picks.slice()
        picks[part] = next
        _picks = picks
        chosen(part, next)
    }

    TextMetrics {
        id: spaceProbe
        font: root.font
        text: " "
    }

    Repeater {
        model: root._tokens

        delegate: Item {
            id: word

            required property var modelData
            readonly property bool isChoice: modelData.choice

            // A Flow places by width and height, so they follow the implicit size.
            implicitWidth: (isChoice ? hit.width : label.implicitWidth) + (modelData.space ? root._gap : 0)
            implicitHeight: label.implicitHeight
            width: implicitWidth
            height: implicitHeight

            Text {
                id: label
                visible: !word.isChoice
                text: word.modelData.text
                font: root.font
                color: root.color
            }

            // The choice: the word, tappable and reachable by keyboard.
            Item {
                id: hit
                objectName: word.isChoice ? "kanteChoice" : ""
                visible: word.isChoice
                width: pick.implicitWidth
                height: pick.implicitHeight
                activeFocusOnTab: word.isChoice && root.enabled
                Accessible.role: Accessible.Button
                Accessible.name: pick.text
                Accessible.description: optionsText
                Accessible.onPressAction: root.cycle(word.modelData.part)

                readonly property var options: word.isChoice ? root.model[word.modelData.part].choices : []
                readonly property string optionsText: options.join(" / ")

                Rectangle {
                    anchors.fill: parent
                    visible: hover.hovered || hit.activeFocus
                    color: hover.hovered ? KanteStyle.selectionColor : "transparent"
                    border.width: hit.activeFocus ? KanteStyle.lineWidth : 0
                    border.color: KanteStyle.focusColor
                }

                Text {
                    id: pick
                    text: word.isChoice ? root.textOf(word.modelData.part) : ""
                    font: root.font
                    color: root.choiceColor
                }

                // The underline and the colour mark a word to tap, not to read.
                Rectangle {
                    y: pick.height - height
                    width: pick.width
                    height: KanteStyle.lineWidth
                    color: root.choiceColor
                }

                HoverHandler {
                    id: hover
                    enabled: root.enabled
                    cursorShape: Qt.PointingHandCursor
                }
                TapHandler {
                    enabled: root.enabled
                    onTapped: {
                        hit.forceActiveFocus()
                        root.cycle(word.modelData.part)
                    }
                }
                Keys.onPressed: function (event) {
                    if (event.key !== Qt.Key_Return && event.key !== Qt.Key_Enter && event.key !== Qt.Key_Space) {
                        return
                    }
                    event.accepted = true
                    root.cycle(word.modelData.part)
                }

                KanteHoverTip {
                    objectName: word.isChoice ? "kanteChoiceTip" : ""
                    target: hit
                    text: hit.optionsText
                    enabled: word.isChoice && hit.options.length > 1
                }
            }
        }
    }
}
