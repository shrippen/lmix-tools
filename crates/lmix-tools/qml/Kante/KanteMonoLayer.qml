import QtQuick

/**
 * A live picture in black and white, on the graphics card (Klappe Companion's camera monitor):
 * to judge exposure and contrast without the distraction of colour, or one channel alone.
 *
 *   source    the picture: an item such as a VideoOutput, copied by a ShaderEffectSource that
 *             hides it (the original is not drawn while this is visible); place this where the
 *             picture was
 *   weights   how much of red, green and blue make the grey: a vector3d or a list of three
 *             numbers. Default Rec. 709 luma (0.2126, 0.7152, 0.0722); (1, 0, 0) shows only
 *             red, (0, 1, 0) only green, (0, 0, 1) only blue. The grey is clamped to 0 to 1
 *
 * The shader is KanteMonoLayer.frag.qsb, built from the .frag file next to it
 * (tools/build-shaders.sh); an app copies both with the module.
 */
ShaderEffect {
    id: layer

    property Item source
    property var weights: Qt.vector3d(0.2126, 0.7152, 0.0722)

    // The copy of the source the shader reads; the source itself is not drawn any more.
    property Item picture: ShaderEffectSource {
        sourceItem: layer.source
        hideSource: layer.visible
        live: true
        smooth: true
        visible: false
    }

    // The shader's uniform (a property of the effect is the uniform of the same name): `weights`
    // as a vector3d, whether it was given as a list or a vector.
    readonly property vector3d weightVector: {
        const w = layer.weights
        if (w === undefined || w === null) {
            return Qt.vector3d(0.2126, 0.7152, 0.0722)
        }
        if (w.length === 3) {
            return Qt.vector3d(Number(w[0]), Number(w[1]), Number(w[2]))
        }
        return Qt.vector3d(w.x, w.y, w.z)
    }

    /** The grey of a pixel (r, g, b 0 to 1), as the shader gives it. */
    function colorAt(r, g, b) {
        const w = layer.weightVector
        const grey = Math.max(0, Math.min(1, w.x * r + w.y * g + w.z * b))
        return Qt.rgba(grey, grey, grey, 1)
    }

    fragmentShader: Qt.resolvedUrl("KanteMonoLayer.frag.qsb")
    Accessible.role: Accessible.Graphic
}
