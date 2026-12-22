import QtQuick
import Kante

/** A popover of the control bar that changes options. */
KantePopover {
    required property var options

    signal change(var edit)

    // Its texts wrap only once it is open; without this it would lie over
    // its button.
    onImplicitHeightChanged: if (opened) {
        openAt(anchorItem)
    }
}
