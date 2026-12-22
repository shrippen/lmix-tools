pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Controls as QQC2
import "."

/**
 * Table header (Kante 1.43, from lmix): the column titles over a list of `KanteListRow`s or
 * own rows, lined up with them. The header computes the columns; the rows take their x and
 * width from it (`columnX(i)`, `columnWidth(i)`), so title and value always sit on one line.
 *   columns   [{ title, width, align }]: width in px (> 0) or 0 for a column that shares
 *             the rest; align Text.AlignLeft (default) or Text.AlignRight (figures)
 *   spacing   gap between columns
 * Titles in label style (`KanteSectionLabel`), a 1 px rule under them. Screen readers get
 * each title as a column header.
 *
 * Sorting (Kante 1.86, for Klappe): with `sortable` the titles are buttons that ask to sort.
 * The header shows the sort, the app owns it.
 *   sortable      titles ask to sort; a column opts out with `sortable: false` in `columns`.
 *                 Default false: the header looks and acts as before
 *   sortColumn    the sorted column, -1 for none: it shows an arrow (up ascending, down descending)
 *   sortOrder     Qt.AscendingOrder or Qt.DescendingOrder
 *   sortRequested(column)   a click, Enter, Return or Space on a title. The app sets the
 *                 three steps itself, e.g. ascending, descending, none, and writes
 *                 `sortColumn` and `sortOrder`
 *   ascendingText, descendingText   the app's words for the screen reader's column name
 * Hover shades the title, Tab reaches each sortable title (a focus frame shows). A title not
 * sortable is no focus stop. Screen readers get a button named "Title, ascending".
 */
Item {
    id: header

    property var columns: []
    property real spacing: KanteStyle.unit(10)
    property bool sortable: false
    property int sortColumn: -1
    property int sortOrder: Qt.AscendingOrder
    property string ascendingText: "aufsteigend"
    property string descendingText: "absteigend"
    signal sortRequested(int column)

    readonly property real arrowSize: KanteStyle.unit(12)
    readonly property real arrowGap: KanteStyle.unit(4)
    readonly property int focusWidth: 2

    function canSort(i) {
        return sortable && columns[i] !== undefined && columns[i].sortable !== false
    }

    readonly property var widths: {
        let fixed = 0
        let fills = 0
        for (const c of columns) {
            if (c.width > 0) {
                fixed += c.width
            } else {
                fills++
            }
        }
        const gaps = Math.max(0, columns.length - 1) * spacing
        const rest = Math.max(0, width - fixed - gaps)
        return columns.map(c => c.width > 0 ? c.width : (fills > 0 ? rest / fills : 0))
    }

    function columnWidth(i) {
        return widths[i] || 0
    }
    function columnX(i) {
        let x = 0
        for (let k = 0; k < i && k < widths.length; k++) {
            x += widths[k] + spacing
        }
        return x
    }

    implicitWidth: KanteStyle.unit(320)
    implicitHeight: KanteStyle.unit(24)

    Repeater {
        model: header.columns.length

        // A Control for its visualFocus: the frame shows for Tab, not for a click (as KanteButton).
        QQC2.Control {
            id: cell
            required property int index
            // Empty while the repeater still holds a cell of a column list that just got shorter.
            readonly property var column: header.columns[cell.index] || ({})
            readonly property bool sortOn: header.canSort(cell.index)
            readonly property bool sorted: header.sortColumn === cell.index
            readonly property bool alignRight: column.align === Text.AlignRight
            // What the ColumnHeader children offered before sorting (Klappe reads them).
            readonly property alias text: label.text
            readonly property alias truncated: label.truncated
            readonly property alias contentWidth: label.contentWidth
            readonly property real arrowRoom: sortOn ? header.arrowSize + header.arrowGap : 0
            readonly property string direction: !sorted ? "" : (header.sortOrder === Qt.DescendingOrder ? header.descendingText : header.ascendingText)

            objectName: "head." + cell.index
            x: header.columnX(cell.index)
            width: header.columnWidth(cell.index)
            height: header.height
            padding: 0
            focusPolicy: sortOn ? Qt.StrongFocus : Qt.NoFocus

            Accessible.role: sortOn ? Accessible.Button : Accessible.ColumnHeader
            Accessible.name: cell.text + (direction !== "" ? ", " + direction : "")
            Accessible.focusable: sortOn
            Accessible.onPressAction: {
                if (cell.sortOn) {
                    header.sortRequested(cell.index)
                }
            }

            Keys.onPressed: function (event) {
                const keys = [Qt.Key_Return, Qt.Key_Enter, Qt.Key_Space]
                if (!cell.sortOn || !keys.includes(event.key)) {
                    return
                }
                header.sortRequested(cell.index)
                event.accepted = true
            }

            Rectangle {
                visible: cell.sortOn && hover.hovered
                anchors.fill: parent
                color: KanteStyle.sunkenColor
            }

            // The arrow sits at the title's outer edge. Its room (arrow and gap) is kept while
            // unsorted, so the title does not jump when the sort moves.
            KanteIcon {
                id: arrow
                objectName: "arrow." + cell.index
                visible: cell.sorted
                anchors.verticalCenter: parent.verticalCenter
                x: cell.alignRight ? 0 : cell.width - width
                width: header.arrowSize
                height: width
                iconSource: header.sortOrder === Qt.DescendingOrder ? "arrow-down" : "arrow-up"
                color: KanteStyle.strongTextColor
            }

            KanteSectionLabel {
                id: label
                objectName: "title." + cell.index
                x: cell.alignRight ? cell.arrowRoom : 0
                width: Math.max(0, cell.width - cell.arrowRoom)
                Accessible.ignored: true
                anchors.verticalCenter: parent.verticalCenter
                text: cell.column.title || ""
                horizontalAlignment: cell.alignRight ? Text.AlignRight : Text.AlignLeft
            }
            // Sortable titles light up on hover and when sorted; otherwise the label's own colour.
            Binding {
                target: label
                property: "color"
                value: KanteStyle.strongTextColor
                when: cell.sortOn && (hover.hovered || cell.sorted)
            }

            HoverHandler {
                id: hover
                enabled: cell.sortOn
                cursorShape: Qt.PointingHandCursor
            }
            TapHandler {
                enabled: cell.sortOn
                onTapped: {
                    cell.forceActiveFocus(Qt.MouseFocusReason)
                    header.sortRequested(cell.index)
                }
            }

            Rectangle {
                visible: cell.visualFocus
                anchors.fill: parent
                color: "transparent"
                border.width: header.focusWidth
                border.color: KanteStyle.focusColor
            }
        }
    }

    Rectangle {
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.bottom: parent.bottom
        height: 1
        color: KanteStyle.ruleColor
    }
}
