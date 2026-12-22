import QtQuick
import "."

/**
 * The Kante colours for one Kirigami global toolbar (a page's bar, the page stack's bar):
 * a KanteScope with the page ground as the bar's ground, which gives the platform's Header
 * colours back when Kante is off. It watches the bar's items only while the bar is disabled
 * (`shallow`): a disabled item in an enabled bar is dressed by the window's scope on `contentItem`.
 * Used by KanteWindowScope; make it a child of the bar (`createObject(bar, { target: bar })`), so
 * both go together.
 *
 * `disabledDelay: 0`: a disabled bar is swept at once. A bar is small (27 to 53 items) and must
 * be dressed before the window's scope dresses its items with the window role.
 */
KanteScope {
    backgroundRole: "backgroundColor"
    restorePlatform: true
    shallow: true
    disabledDelay: 0
}
