import QtQuick

/**
 * False colour of a live picture, per pixel, by bands of its brightness (Klappe Companion's
 * camera monitor), on the graphics card. KanteFalseColor colours a coarse grid in stops against
 * a reference; this one colours every pixel of the picture itself.
 *
 *   luma 0 ┤░░ grey ░░┤▓▓ blue ▓▓┤░░ grey ░░┤▓▓ red ▓▓┤ 1
 *                     0.05      0.20       0.95
 *
 *   source     the picture: an item such as a VideoOutput, copied by a ShaderEffectSource that
 *              hides it (the original is not drawn while this is visible); place this where the
 *              picture was
 *   bands      { from, to, color }: from and to are 0 to 1 of the picture's Rec. 709 luma
 *              (0.2126 R + 0.7152 G + 0.0722 B of the picture as shown, gamma included), the
 *              first band that holds a pixel colours it; at most ten (RED's video mode uses nine),
 *              more are ignored. A pixel in no band shows as grey luma
 *   strength   0 to 1: how much of the false colour is mixed into the picture (1: all)
 *
 * Name the colours, such as KanteStyle.falseColor(level), and put a legend beside it (a
 * KanteLegend of the bands, or KanteFalseColorScale for the stops of KanteFalseColor): without
 * one the colours say nothing. The shader is KanteFalseColorLayer.frag.qsb, built from the
 * .frag file next to it (tools/build-shaders.sh); an app copies both with the module.
 */
ShaderEffect {
    id: layer

    property Item source
    property var bands: []
    property real strength: 1

    // The copy of the source the shader reads; the source itself is not drawn any more.
    property Item picture: ShaderEffectSource {
        sourceItem: layer.source
        hideSource: layer.visible
        live: true
        smooth: true
        visible: false
    }

    readonly property int maxBands: 10
    readonly property var _bands: (bands ?? []).slice(0, maxBands)

    /** The colour of a pixel of `luma` (0 to 1), as the shader gives it at strength 1: the band's, else grey. */
    function colorAt(luma) {
        for (const band of layer._bands) {
            if (luma >= band.from && luma <= band.to) {
                return Qt.alpha(band.color, 1)
            }
        }
        return Qt.rgba(luma, luma, luma, 1)
    }

    /** A band's range for the shader: an empty one that no pixel holds where there is no band. */
    function _range(i) {
        const band = layer._bands[i]
        return band ? Qt.vector4d(band.from, band.to, 0, 0) : Qt.vector4d(2, -1, 0, 0)
    }
    function _tone(i) {
        const band = layer._bands[i]
        const c = band ? Qt.alpha(band.color, 1) : "black"
        return Qt.vector4d(c.r, c.g, c.b, 1)
    }

    // The names are the shader's: a property of the effect is the uniform of the same name.
    property vector4d range0: _range(0)
    property vector4d range1: _range(1)
    property vector4d range2: _range(2)
    property vector4d range3: _range(3)
    property vector4d range4: _range(4)
    property vector4d range5: _range(5)
    property vector4d range6: _range(6)
    property vector4d range7: _range(7)
    property vector4d range8: _range(8)
    property vector4d range9: _range(9)
    property vector4d tone0: _tone(0)
    property vector4d tone1: _tone(1)
    property vector4d tone2: _tone(2)
    property vector4d tone3: _tone(3)
    property vector4d tone4: _tone(4)
    property vector4d tone5: _tone(5)
    property vector4d tone6: _tone(6)
    property vector4d tone7: _tone(7)
    property vector4d tone8: _tone(8)
    property vector4d tone9: _tone(9)

    fragmentShader: Qt.resolvedUrl("KanteFalseColorLayer.frag.qsb")
    Accessible.role: Accessible.Graphic
}
