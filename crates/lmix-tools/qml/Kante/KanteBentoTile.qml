import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts
import org.kde.kirigami as Kirigami
import "."

/**
 * A tile of a `KanteBento`: a button that opens something and shows what is in there.
 *
 *   ┌───────────────────────────┐
 *   │ sign         figure, unit │   sign: `icon` or `glyph`; `aside` adds items under the figure
 *   │          body             │   body: the default slot
 *   │ text / hint        corner │   corner: items bottom right (a button of their own)
 *   └───────────────────────────┘
 *
 *   key, columnSpan, rowSpan, shown   see KanteBento
 *   figure, unit   the number the tile stands for, and the line under it ("41", "takes")
 *   tier           a bar along the top edge: Good, Check or Bad. Colour alone says nothing: name
 *                  the state in `hint` or `unit` too ("3 open").
 *   filled         false while the values are still being worked out: bars stand for them
 *   titleOnTop     `text` and `subtitle` stand over the figure; the bottom is the body's
 *   stretch        the body takes the free height; else it stands in the middle
 * Screen readers hear a button with `text`, then figure, unit and hint.
 */
KanteOptionTile {
    id: tile

    enum Tier {
        None,
        Good,
        Check,
        Bad
    }

    property string key: ""
    property int columnSpan: 1
    property int rowSpan: 1
    property bool shown: true

    property string figure: ""
    property string unit: ""
    property string subtitle: ""
    property int tier: KanteBentoTile.Tier.None
    property bool filled: true
    property bool titleOnTop: false
    property bool stretch: false
    property bool showHint: true
    default property alias body: bodyColumn.data
    property alias aside: asideColumn.data
    property alias corner: cornerColumn.data

    // A platform may give its font in pixels only.
    readonly property real base: KanteStyle.defaultFont.pointSize > 0 ? KanteStyle.defaultFont.pointSize : 10
    readonly property bool signed: glyph !== "" || icon.name !== "" || icon.source.toString() !== ""

    visible: shown
    checkable: false
    autoExclusive: false
    barColor: tier === KanteBentoTile.Tier.Good ? KanteStyle.positiveTextColor
        : tier === KanteBentoTile.Tier.Check ? KanteStyle.warningColor
        : tier === KanteBentoTile.Tier.Bad ? KanteStyle.negativeTextColor
        : "transparent"

    Accessible.description: (filled ? [figure, unit, hint] : [hint]).filter(part => part !== "").join(", ")

    component Line: QQC2.Label {
        Layout.fillWidth: true
        visible: text !== ""
        color: KanteStyle.strongTextColor
        elide: Text.ElideRight
    }

    component MutedLine: Line {
        font: KanteStyle.smallFont
        color: KanteStyle.mutedTextColor
    }

    contentItem: ColumnLayout {
        spacing: KanteStyle.unit(6)

        RowLayout {
            Layout.fillWidth: true
            // The free height is the body's.
            Layout.maximumHeight: implicitHeight
            visible: tile.signed || topColumn.implicitHeight > 0
            spacing: KanteStyle.unit(8)

            KanteIcon {
                Layout.alignment: Qt.AlignTop
                Layout.preferredWidth: Kirigami.Units.iconSizes.smallMedium
                Layout.preferredHeight: Kirigami.Units.iconSizes.smallMedium
                visible: tile.signed && tile.glyph === ""
                iconSource: tile.icon.name !== "" ? tile.icon.name : tile.icon.source
                color: KanteStyle.focusColor
            }
            Text {
                Layout.alignment: Qt.AlignTop
                visible: tile.glyph !== ""
                text: tile.glyph
                color: KanteStyle.focusColor
                font.family: KanteStyle.japaneseFamily
                font.bold: true
                font.pointSize: tile.base * (tile.rowSpan > 1 ? 6.5 : 1.8)
                Accessible.ignored: true
            }
            ColumnLayout {
                id: topColumn
                Layout.alignment: Qt.AlignTop
                Layout.fillWidth: true
                // Also with nothing but `aside` in it, which would hold the column to its own width.
                Layout.maximumWidth: Number.POSITIVE_INFINITY
                spacing: 0

                Line {
                    text: tile.titleOnTop ? tile.text : ""
                    font.bold: true
                    horizontalAlignment: Text.AlignRight
                    wrapMode: Text.Wrap
                    maximumLineCount: 2
                }
                MutedLine {
                    text: tile.subtitle
                    horizontalAlignment: Text.AlignRight
                }
                Line {
                    objectName: "bentoFigure"
                    text: tile.filled ? tile.figure : ""
                    font: KanteStyle.headingFont(tile.base * 2.6)
                    horizontalAlignment: Text.AlignRight
                }
                MutedLine {
                    text: tile.filled ? tile.unit : ""
                    horizontalAlignment: Text.AlignRight
                }
                ColumnLayout {
                    id: asideColumn
                    Layout.alignment: Qt.AlignRight
                    visible: tile.filled && children.length > 0
                    spacing: 0
                }
            }
        }

        // The body, in the middle of the free height unless it stretches: free room on both sides.
        Item {
            Layout.fillHeight: !tile.stretch || !tile.filled
            Layout.preferredHeight: 0
        }
        ColumnLayout {
            id: bodyColumn
            Layout.fillWidth: true
            Layout.fillHeight: tile.stretch
            visible: tile.filled && children.length > 0
            spacing: KanteStyle.unit(6)
        }

        // What stands until the values come.
        ColumnLayout {
            objectName: "bentoPlaceholder"
            Layout.fillWidth: true
            visible: !tile.filled
            spacing: KanteStyle.unit(6)

            Repeater {
                model: [1, 0.5]

                Rectangle {
                    required property real modelData
                    Layout.fillWidth: true
                    Layout.maximumWidth: tile.availableWidth * modelData
                    Layout.preferredHeight: KanteStyle.unit(8)
                    color: KanteStyle.ruleColor
                }
            }
        }

        Item {
            Layout.fillHeight: !tile.stretch || !tile.filled
            Layout.preferredHeight: 0
        }

        RowLayout {
            Layout.fillWidth: true
            Layout.maximumHeight: implicitHeight
            visible: !tile.titleOnTop || cornerColumn.visible
            spacing: KanteStyle.unit(8)

            ColumnLayout {
                Layout.fillWidth: true
                Layout.alignment: Qt.AlignBottom
                spacing: 0

                Line {
                    text: tile.titleOnTop ? "" : tile.text
                    font.bold: true
                    wrapMode: Text.Wrap
                    maximumLineCount: 2
                }
                MutedLine {
                    text: tile.showHint && !tile.titleOnTop ? tile.hint : ""
                    wrapMode: Text.Wrap
                    maximumLineCount: 2
                }
            }
            ColumnLayout {
                id: cornerColumn
                Layout.alignment: Qt.AlignBottom | Qt.AlignRight
                visible: tile.filled && children.length > 0
                spacing: 0
            }
        }
    }
}
