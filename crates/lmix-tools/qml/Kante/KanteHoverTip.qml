import QtQuick
import QtQuick.Controls as QQC2
import "."

/**
 * A tooltip for any item (Kante 1.87, from klang): an area of a chart, a point on a map, a
 * house in a drawing, a band, a word. `KanteInfoTip` is a "?" button; this one has no look of its
 * own and sits on what is already there. Place it inside the item, or point `target` at one:
 *   Rectangle { id: band; KanteHoverTip { text: "Bass, 60 bis 250 Hz" } }
 *   KanteHoverTip { target: band; text: "Bass, 60 bis 250 Hz" }
 * The text shows while the pointer is over the target (after `delay`), next to the pointer, and
 * while the target has keyboard focus (then under the target; give it `activeFocusOnTab: true`
 * so Tab reaches it). Leaving or losing focus hides it.
 *   target    the item to describe; the parent when unset
 *   text      the tip, empty shows nothing
 *   delay     ms the pointer rests before the tip shows (default 300); focus shows it at once
 *   enabled   false shows nothing
 *   shown     the tip is on screen (read only); `popup` is its ToolTip, for tests
 * Kante: the dialog card with the cut corner and the focus bar (`KantePopupSkin`), as the menus
 * and popovers. Kante Light and System: the platform's ToolTip. The tip is not read to screen
 * readers: give the target `Accessible.description` the same text.
 */
Item {
    id: tip

    property Item target: null
    property string text: ""
    property int delay: 300
    readonly property bool shown: popup.visible
    readonly property QtObject popup: toolTip

    // The tip sits beside the pointer; keyboard focus puts it under the target.
    readonly property Item _host: target ? target : parent
    readonly property real _gap: KanteStyle.unit(12)

    visible: false

    HoverHandler {
        id: hover
        parent: tip._host
        enabled: tip.enabled
    }

    QQC2.ToolTip {
        id: toolTip
        parent: tip._host
        text: tip.text
        delay: hover.hovered ? tip.delay : 0
        visible: tip.enabled && tip.text.length > 0
                 && (hover.hovered || (tip._host !== null && tip._host.activeFocus))
        x: hover.hovered ? hover.point.position.x + tip._gap : 0
        y: hover.hovered ? hover.point.position.y + tip._gap : (tip._host ? tip._host.height + tip._gap / 2 : 0)

        KantePopupSkin { popup: toolTip }
    }

    // The platform's tip text colour is wrong on the Kante card.
    Binding {
        target: toolTip.contentItem
        property: "color"
        value: KanteStyle.textColor
        when: KanteStyle.themed
        restoreMode: Binding.RestoreBindingOrValue
    }
}
