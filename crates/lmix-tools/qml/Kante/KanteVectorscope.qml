pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Shapes
import "."

/**
 * Vectorscope of a picture (Klappe Companion's camera monitor): where its colours lie around the
 * circle of hue, further out the more saturated. Square, sized by its parent; the picture's
 * trace (an image the app draws, e.g. through an image provider) lies under the graticule.
 *
 *            Mg   R
 *        B ╭──────╮ Yl      outer circle: 100 % saturation, inner: 50 %
 *          │  ┼   │         boxes: the six 75 % colour bar targets
 *        Cy╰──────╯ G       dashed boxes: own `targets`
 *
 * Angles run counter-clockwise from the right in Rec. 709 Cb/Cr (Cb to the right, Cr up). Each of
 * the six targets has its own angle and radius, worked out from the 75 % bars: R 103°, Mg 50°,
 * B 355°, Cy 283°, G 230°, Yl 175°; the outer circle is Cb/Cr 0.5.
 *
 *   traceSource   url of the trace image, drawn over the circle's square (side 2 × radius100, centred: the picture's edge circle is the outer circle, chroma 0.5); empty: no trace
 *   skinLine      the line of skin tones at 123°
 *   barsShown     false hides the six 75 % targets (the person's switch); own `targets` stay
 *   targets       extra targets of the app: { name, angle, radius, color }, drawn as dashed boxes
 *                 with their name; radius is a part of the circle at gain 1
 *   gain          1 or 2: the radii are enlarged; a target that then leaves the circle is hidden,
 *                 the gain stands in the top right corner ("2×"). The trace image is not
 *                 scaled: the app draws it at that gain
 *   title         the scope's name, in the top left corner
 *   accessibleName, accessibleDescription   for screen readers
 *
 * It lies on the dark stage in every theme, like the picture it belongs to.
 */
Rectangle {
    id: scope

    property url traceSource: ""
    property bool skinLine: false
    property bool barsShown: true
    property var targets: []
    property int gain: 1
    property string title: "Vektorskop"
    property string accessibleName: title
    property string accessibleDescription: ""

    // The 75 % colour bars (components 0 or 0.75) in Rec. 709 Cb/Cr: angle of (Cb, Cr), radius
    // as a part of the circle, which ends at 0.5 (full saturation).
    readonly property real skinAngle: 123
    readonly property var bars: [["R", 1, 0, 0], ["Mg", 1, 0, 1], ["B", 0, 0, 1],
                                 ["Cy", 0, 1, 1], ["G", 0, 1, 0], ["Yl", 1, 1, 0]].map(b => {
        const kr = 0.2126
        const kb = 0.0722
        const level = 0.75
        const y = level * (kr * b[1] + (1 - kr - kb) * b[2] + kb * b[3])
        const cb = (level * b[3] - y) / 1.8556
        const cr = (level * b[1] - y) / 1.5748
        const angle = Math.atan2(cr, cb) * 180 / Math.PI
        return { name: b[0], angle: (angle + 360) % 360, radius: Math.hypot(cb, cr) / 0.5, color: KanteStyle.scopeColor(b[0]) }
    })

    readonly property real side: Math.min(width, height)
    readonly property real _margin: KanteStyle.unit(20)
    readonly property real radius100: Math.max(0, side / 2 - _margin)
    readonly property point center: Qt.point(width / 2, height / 2)
    readonly property real _boxSize: KanteStyle.unit(12)
    readonly property font _font: KanteStyle.monoFont(KanteStyle.smallFont.pointSize, false)
    readonly property color _ink: KanteStyle.stageTextColor
    readonly property real _gain: gain >= 2 ? 2 : 1
    readonly property var _targets: (targets ?? []).filter(t => t.radius * _gain <= 1)
    readonly property var _bars: barsShown ? bars.filter(b => b.radius * _gain <= 1) : []

    /** Where a target of `angle` degrees and `radius` (a part of the circle at gain 1) lies. */
    function pointOf(angle, radius) {
        const rad = angle * Math.PI / 180
        const r = radius * scope._gain * scope.radius100
        return Qt.point(scope.center.x + r * Math.cos(rad), scope.center.y - r * Math.sin(rad))
    }

    implicitWidth: KanteStyle.unit(240)
    implicitHeight: KanteStyle.unit(240)
    color: KanteStyle.stageColor
    Accessible.role: Accessible.Graphic
    Accessible.name: scope.accessibleName
    Accessible.description: [scope.accessibleDescription, scope.gain >= 2 ? "2×" : ""].filter(t => t !== "").join(", ")

    Image {
        objectName: "kanteVectorscopeTrace"
        visible: scope.traceSource.toString() !== ""
        source: scope.traceSource
        x: scope.center.x - scope.radius100
        y: scope.center.y - scope.radius100
        width: scope.radius100 * 2
        height: width
        fillMode: Image.Stretch
        cache: false
    }

    // Circles and cross.
    Rectangle {
        x: scope.center.x - scope.radius100
        y: scope.center.y - scope.radius100
        width: scope.radius100 * 2
        height: width
        radius: width / 2
        color: "transparent"
        border.width: KanteStyle.borderWidth
        border.color: Qt.alpha(scope._ink, 0.5)
    }
    Rectangle {
        x: scope.center.x - scope.radius100 / 2
        y: scope.center.y - scope.radius100 / 2
        width: scope.radius100
        height: width
        radius: width / 2
        color: "transparent"
        border.width: KanteStyle.borderWidth
        border.color: Qt.alpha(scope._ink, 0.3)
    }
    Rectangle {
        x: scope.center.x - scope.radius100
        y: scope.center.y
        width: scope.radius100 * 2
        height: KanteStyle.borderWidth
        color: Qt.alpha(scope._ink, 0.3)
    }
    Rectangle {
        x: scope.center.x
        y: scope.center.y - scope.radius100
        width: KanteStyle.borderWidth
        height: scope.radius100 * 2
        color: Qt.alpha(scope._ink, 0.3)
    }

    // The line of skin tones, out to the outer circle.
    Rectangle {
        objectName: "kanteVectorscopeSkin"
        visible: scope.skinLine
        x: scope.center.x
        y: scope.center.y - height / 2
        width: scope.radius100
        height: KanteStyle.lineWidth
        color: KanteStyle.scopeColor("skin")
        transformOrigin: Item.Left
        rotation: -scope.skinAngle
    }

    Repeater {
        model: scope._bars

        Item {
            id: bar

            required property var modelData
            readonly property point at: scope.pointOf(modelData.angle, modelData.radius)

            objectName: "kanteVectorscopeTarget"
            x: at.x
            y: at.y

            Rectangle {
                x: -scope._boxSize / 2
                y: -scope._boxSize / 2
                width: scope._boxSize
                height: width
                color: "transparent"
                border.width: KanteStyle.lineWidth
                border.color: bar.modelData.color
            }
            Text {
                x: scope._boxSize / 2 + KanteStyle.unit(2)
                y: -height / 2
                text: bar.modelData.name
                color: bar.modelData.color
                font: scope._font
            }
        }
    }

    // Own targets: dashed boxes with their name.
    Repeater {
        model: scope._targets

        Item {
            id: own

            required property var modelData
            readonly property point at: scope.pointOf(modelData.angle, modelData.radius)

            objectName: "kanteVectorscopeOwn"
            x: at.x
            y: at.y

            Shape {
                x: -scope._boxSize / 2
                y: -scope._boxSize / 2
                ShapePath {
                    strokeColor: own.modelData.color
                    strokeWidth: KanteStyle.lineWidth
                    strokeStyle: ShapePath.DashLine
                    dashPattern: [3, 2]
                    fillColor: "transparent"
                    startX: 0
                    startY: 0
                    PathLine { x: scope._boxSize; y: 0 }
                    PathLine { x: scope._boxSize; y: scope._boxSize }
                    PathLine { x: 0; y: scope._boxSize }
                    PathLine { x: 0; y: 0 }
                }
            }
            Text {
                x: scope._boxSize / 2 + KanteStyle.unit(2)
                y: -height / 2
                text: own.modelData.name
                color: own.modelData.color
                font: scope._font
            }
        }
    }

    Text {
        x: KanteStyle.unit(8)
        y: KanteStyle.unit(6)
        visible: text !== ""
        text: scope.title
        color: scope._ink
        font: scope._font
    }
    Text {
        objectName: "kanteVectorscopeGain"
        anchors.right: parent.right
        anchors.rightMargin: KanteStyle.unit(8)
        y: KanteStyle.unit(6)
        visible: scope.gain >= 2
        text: "2×"
        color: KanteStyle.accentColor
        font: KanteStyle.monoFont(KanteStyle.smallFont.pointSize, true)
    }
}
