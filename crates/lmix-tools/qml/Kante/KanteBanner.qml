import QtQuick
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import "."

/**
 * Full-width status banner with marching warning stripes on its top and bottom
 * edge ("not finished yet", "archived"). Warning color by default, `danger`
 * for the negative color.
 *
 * `slim` is one line without stripes, for a state that is not a fault (a demo): `title` is a
 * bold word in front (`DEMO`), `text` follows, and `linkText` (optional) adds a link at its end
 * that fires `linkActivated()`: Tab, Return, Enter and Space, focus brackets, a screen reader
 * hears a link. The line wraps when it is too narrow.
 *
 *   KanteBanner { slim: true; title: "Demo"; text: "recorded answers ·"; linkText: "Choose a tutor →" }
 */
Item {
    id: banner

    property string title: ""
    property string text: ""
    property bool danger: false
    /** One line without stripes; see above. */
    property bool slim: false
    /** The link at the end of a slim banner; none when empty. */
    property string linkText: ""
    signal linkActivated()
    readonly property color tone: danger ? KanteStyle.negativeTextColor : KanteStyle.warningColor
    /** Ink on the banner: dark on the bright dark-theme colors, light on the darkened Leinen colors. */
    readonly property color ink: (danger || KanteStyle.light) ? KanteStyle.onStateColor : KanteStyle.accentForegroundColor

    implicitWidth: KanteStyle.unit(400)
    implicitHeight: slim ? Math.max(KanteStyle.heightLarge, line.implicitHeight + KanteStyle.unit(16))
                         : content.implicitHeight + KanteStyle.unit(40)

    Rectangle { anchors.fill: parent; color: banner.tone }

    KanteHazard {
        visible: !banner.slim
        anchors.top: parent.top
        width: parent.width
        height: KanteStyle.unit(8)
        color: banner.ink
        stripe: KanteStyle.unit(8)
    }
    KanteHazard {
        visible: !banner.slim
        anchors.bottom: parent.bottom
        width: parent.width
        height: KanteStyle.unit(8)
        color: banner.ink
        stripe: KanteStyle.unit(8)
    }

    Flow {
        id: line
        visible: banner.slim
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.verticalCenter: parent.verticalCenter
        anchors.leftMargin: KanteStyle.unit(14)
        anchors.rightMargin: KanteStyle.unit(14)
        spacing: KanteStyle.unit(8)
        Text {
            visible: banner.title.length > 0
            text: KanteStyle.caps(banner.title, font)
            Accessible.name: banner.title
            color: banner.ink
            font: KanteStyle.headingFont(KanteStyle.defaultFont.pointSize)
        }
        Text {
            visible: banner.text.length > 0
            width: Math.min(implicitWidth, line.width)
            text: banner.text
            Accessible.name: banner.text
            wrapMode: Text.Wrap
            color: banner.ink
            font: KanteStyle.defaultFont
        }
        // A text button, so keys, focus and a screen reader's press come with it.
        QQC2.AbstractButton {
            id: link
            objectName: "bannerLink"
            visible: banner.linkText.length > 0
            text: banner.linkText
            padding: 0
            Accessible.role: Accessible.Link
            Keys.onReturnPressed: function (event) { KanteStyle.pressByKey(link, event) }
            Keys.onEnterPressed: function (event) { KanteStyle.pressByKey(link, event) }
            onClicked: banner.linkActivated()
            contentItem: Text {
                text: link.text
                color: banner.ink
                font.family: KanteStyle.defaultFont.family
                font.pointSize: KanteStyle.defaultFont.pointSize
                font.bold: true
                font.underline: true
            }
            background: Item {
                KanteBrackets {
                    anchors.fill: parent
                    active: link.visualFocus
                    color: banner.ink
                }
            }
            HoverHandler { cursorShape: Qt.PointingHandCursor }
        }
    }

    ColumnLayout {
        id: content
        visible: !banner.slim
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.verticalCenter: parent.verticalCenter
        anchors.margins: KanteStyle.unit(20)
        spacing: KanteStyle.unit(4)
        Text {
            Layout.fillWidth: true
            text: KanteStyle.caps(banner.title, font)
            Accessible.name: banner.title
            color: banner.ink
            font: KanteStyle.headingFont(KanteStyle.defaultFont.pointSize * 2)
            wrapMode: Text.WordWrap
        }
        Text {
            visible: banner.text.length > 0
            Layout.fillWidth: true
            text: KanteStyle.caps(banner.text, font)
            Accessible.name: banner.text
            color: banner.ink
            font: KanteStyle.labelFont()
            wrapMode: Text.WordWrap
        }
    }
}
