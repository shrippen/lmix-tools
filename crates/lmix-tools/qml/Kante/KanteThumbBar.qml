pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Layouts
import QtQuick.Templates as T
import "."

/**
 * Thumb bar: the one to three most frequent actions of a page, fixed at the bottom where the
 * thumb is. The middle one is the main action and yellow; each is at least 56 px high, for
 * gloves. Put it in the page's footer.
 *   startAction, mainAction, endAction   Actions (text, icon, enabled, triggered); null: no button
 *   bottomInset                          room under the buttons (a gesture area of the system)
 */
Rectangle {
    id: bar

    property T.Action startAction: null
    property T.Action mainAction: null
    property T.Action endAction: null
    property real bottomInset: 0
    /** Never below 56 px, however small the platform's grid unit is. */
    readonly property real buttonHeight: Math.max(56, KanteStyle.unit(56))

    implicitWidth: KanteStyle.unit(360)
    implicitHeight: buttonHeight + 2 * row.pad + bottomInset
    color: KanteStyle.sunkenColor

    Accessible.role: Accessible.ToolBar

    Rectangle {
        width: parent.width
        height: KanteStyle.borderWidth
        color: KanteStyle.ruleColor
    }

    RowLayout {
        id: row

        readonly property real pad: KanteStyle.unit(10)

        x: pad
        y: pad
        width: parent.width - 2 * pad
        height: bar.buttonHeight
        spacing: KanteStyle.unit(8)
        // Equally wide, unless a label needs more than its share and the others can spare it: then
        // each gets what its label needs. Too little room for all labels: equally wide again.
        uniformCellSizes: {
            const gaps = (actions.count - 1) * spacing
            let widest = 0
            let sum = 0
            for (let i = 0; i < actions.count; i++) {
                const needed = actions.itemAt(i)?.implicitWidth ?? 0
                widest = Math.max(widest, needed)
                sum += needed
            }

            return actions.count * widest + gaps <= width || sum + gaps > width
        }

        Repeater {
            id: actions

            model: [bar.startAction, bar.mainAction, bar.endAction].filter(a => a !== null)

            KanteButton {
                required property T.Action modelData
                action: modelData
                emphasis: modelData === bar.mainAction ? KanteButton.Emphasis.Primary : KanteButton.Emphasis.Normal
                size: KanteButton.Size.Large
                Layout.fillWidth: true
                Layout.fillHeight: true
            }
        }
    }
}
