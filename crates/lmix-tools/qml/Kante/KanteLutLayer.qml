import QtQuick

/**
 * A live picture through a colour chain on the graphics card (Klappe Companion's camera
 * monitor): the phone's picture to a camera's log space, then the show's look LUT.
 *
 *   picture ─decode→ linear ─matrix→ linear ─encode→ curve ─lut→ look ─strength→ mixed
 *
 *   source      the picture: an item such as a VideoOutput, copied by a ShaderEffectSource that
 *               hides it (the original is not drawn while this is visible); place this where
 *               the picture was
 *   decode      how the picture is encoded: "srgb" (default, the sRGB curve) or "linear"
 *   matrix      3x3 on linear RGB, such as phone gamut to target gamut: a matrix4x4 with the
 *               3x3 in its upper left, or a list of nine numbers, row-major. Default identity
 *   encode      the curve the LUT expects as input: "acescct" (default), "logc3" (ARRI LogC3,
 *               EI 800), "srgb" or "linear"
 *   lutSource   the 3D LUT as a strip picture, `lutSize` tiles of lutSize x lutSize side by
 *               side (width lutSize^2, height lutSize): tile = blue, x in the tile = red,
 *               y = green (row 0 = green 0). Empty, still loading or broken: no LUT, the rest
 *               of the chain still applies. A relative url is read against Kante's folder: give
 *               an absolute one (Qt.resolvedUrl in the app, or file://)
 *   lutSize     N of the LUT, 2 to 65 (default 33)
 *   strength    0 to 1: how much of the result is mixed into the picture (1: all)
 *
 * The result is clamped to 0 to 1, alpha 1. Curves: ACEScct is Academy S-2016-001; LogC3 is
 * ARRI's "Alexa Log C Curve" with the EI 800 parameters. `decodeAt` and `encodeAt` are the
 * CPU reference of the curves. The shader is KanteLutLayer.frag.qsb, built from the .frag file
 * next to it (tools/build-shaders.sh); an app copies both with the module.
 */
ShaderEffect {
    id: layer

    property Item source
    property string decode: "srgb"
    property var matrix: Qt.matrix4x4()
    property string encode: "acescct"
    property url lutSource
    property int lutSize: 33
    property real strength: 1

    // The copy of the source the shader reads; the source itself is not drawn any more.
    property Item picture: ShaderEffectSource {
        sourceItem: layer.source
        hideSource: layer.visible
        live: true
        smooth: true
        visible: false
    }

    // The LUT strip; linear filtering only inside a tile (the shader keeps to texel centres).
    property Item lutTexture: Image {
        source: layer.lutSource
        smooth: true
        mipmap: false
        visible: false
    }

    readonly property var _decodeModes: ({ linear: 0, srgb: 1 })
    readonly property var _encodeModes: ({ linear: 0, srgb: 1, acescct: 2, logc3: 3 })

    // The shader's uniforms (a property of the effect is the uniform of the same name).
    readonly property real decodeMode: _decodeModes[layer.decode] ?? _decodeModes.srgb
    readonly property real encodeMode: _encodeModes[layer.encode] ?? _encodeModes.acescct
    // Only a strip that has loaded: one still loading or broken would turn the picture black.
    readonly property real lutOn: layer.lutTexture.status === Image.Ready ? 1 : 0
    // The size as a float: an int property reaches the shader as integer bits (review #255).
    readonly property real steps: layer.lutSize
    readonly property matrix4x4 chain: {
        const m = layer.matrix
        if (m === undefined || m === null) {
            return Qt.matrix4x4()
        }
        if (m.length === 9) {
            return Qt.matrix4x4(m[0], m[1], m[2], 0, m[3], m[4], m[5], 0, m[6], m[7], m[8], 0, 0, 0, 0, 1)
        }
        return m
    }

    // The curves' numbers, as the shader names them.
    readonly property var _srgb: ({ slope: 12.92, offset: 0.055, gamma: 2.4, cutEncoded: 0.04045, cutLinear: 0.0031308 })
    readonly property var _cct: ({ a: 10.5402377416545, b: 0.0729055341958355, cut: 0.0078125, logOffset: 9.72, logScale: 17.52 })
    readonly property var _logc3: ({ cut: 0.010591, a: 5.555556, b: 0.052272, c: 0.247190, d: 0.385537, e: 5.367655, f: 0.092809 })

    /** The linear value of `v` (0 to 1) in the picture's encoding `name`: "srgb" or "linear". */
    function decodeAt(name, v) {
        const k = _srgb
        if (name === "srgb") {
            return v <= k.cutEncoded ? v / k.slope : Math.pow((v + k.offset) / (1 + k.offset), k.gamma)
        }
        return v
    }

    /** The LUT input value for linear `v`: "acescct", "logc3", "srgb" or "linear", unclamped. */
    function encodeAt(name, v) {
        if (name === "acescct") {
            const k = _cct
            return v <= k.cut ? k.a * v + k.b : (Math.log2(v) + k.logOffset) / k.logScale
        }
        if (name === "logc3") {
            const k = _logc3
            return v > k.cut ? k.c * Math.log10(k.a * v + k.b) + k.d : k.e * v + k.f
        }
        if (name === "srgb") {
            const k = _srgb
            return v <= k.cutLinear ? v * k.slope : (1 + k.offset) * Math.pow(v, 1 / k.gamma) - k.offset
        }
        return v
    }

    fragmentShader: Qt.resolvedUrl("KanteLutLayer.frag.qsb")
    Accessible.role: Accessible.Graphic
}
