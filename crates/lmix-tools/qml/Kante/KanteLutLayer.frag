#version 440

// A colour chain with a 3D LUT (KanteLutLayer). Compile: tools/build-shaders.sh.
// ACEScct: Academy S-2016-001. LogC3 EI 800: ARRI "Alexa Log C Curve" white paper.
layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;

layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    mat4 chain;
    float decodeMode;
    float encodeMode;
    float steps;
    float lutOn;
    float strength;
};

layout(binding = 1) uniform sampler2D picture;
layout(binding = 2) uniform sampler2D lutTexture;

const float MODE_LINEAR = 0.0;
const float MODE_SRGB = 1.0;
const float MODE_ACESCCT = 2.0;

// sRGB (IEC 61966-2-1).
const float SRGB_SLOPE = 12.92;
const float SRGB_OFFSET = 0.055;
const float SRGB_GAMMA = 2.4;
const float SRGB_CUT_ENCODED = 0.04045;
const float SRGB_CUT_LINEAR = 0.0031308;

// ACEScct (S-2016-001): straight below the cut, log2 above.
const float CCT_A = 10.5402377416545;
const float CCT_B = 0.0729055341958355;
const float CCT_CUT = 0.0078125;
const float CCT_LOG_OFFSET = 9.72;
const float CCT_LOG_SCALE = 17.52;

vec3 srgbToLinear(vec3 v) {
    return mix(v / SRGB_SLOPE, pow((v + SRGB_OFFSET) / (1.0 + SRGB_OFFSET), vec3(SRGB_GAMMA)), step(SRGB_CUT_ENCODED, v));
}

vec3 linearToSrgb(vec3 v) {
    return mix(v * SRGB_SLOPE, (1.0 + SRGB_OFFSET) * pow(v, vec3(1.0 / SRGB_GAMMA)) - SRGB_OFFSET, step(SRGB_CUT_LINEAR, v));
}

vec3 linearToAcescct(vec3 v) {
    vec3 lo = CCT_A * v + CCT_B;
    vec3 hi = (log2(max(v, vec3(1e-9))) + CCT_LOG_OFFSET) / CCT_LOG_SCALE;
    return mix(lo, hi, step(CCT_CUT, v));
}

vec3 linearToLogC3(vec3 v) {
    const float cut = 0.010591;
    const float a = 5.555556;
    const float b = 0.052272;
    const float c = 0.247190;
    const float d = 0.385537;
    const float e = 5.367655;
    const float f = 0.092809;
    vec3 lo = e * v + f;
    vec3 hi = c * log2(max(a * v + b, vec3(1e-9))) / log2(10.0) + d;
    return mix(lo, hi, step(cut, v));
}

// One bilinear lookup in the tile of blue index `tile`, red and green in 0 to 1.
vec3 tileAt(float tile, vec2 rg) {
    float n = steps;
    float x = (tile * n + rg.x * (n - 1.0) + 0.5) / (n * n);
    float y = (rg.y * (n - 1.0) + 0.5) / n;
    return texture(lutTexture, vec2(x, y)).rgb;
}

vec3 lookup(vec3 c) {
    float blue = clamp(c.b, 0.0, 1.0) * (steps - 1.0);
    float lo = floor(blue);
    float hi = min(lo + 1.0, steps - 1.0);
    vec2 rg = clamp(c.rg, 0.0, 1.0);
    return mix(tileAt(lo, rg), tileAt(hi, rg), blue - lo);
}

void main() {
    vec4 pixel = texture(picture, qt_TexCoord0);
    vec3 v = pixel.rgb;

    if (decodeMode == MODE_SRGB) {
        v = srgbToLinear(v);
    }
    v = max(mat3(chain) * v, vec3(0.0));

    if (encodeMode == MODE_SRGB) {
        v = linearToSrgb(v);
    } else if (encodeMode == MODE_ACESCCT) {
        v = linearToAcescct(v);
    } else if (encodeMode > MODE_ACESCCT) {
        v = linearToLogC3(v);
    }
    v = clamp(v, 0.0, 1.0);

    if (lutOn > 0.5) {
        v = lookup(v);
    }
    v = mix(pixel.rgb, v, strength);

    fragColor = vec4(clamp(v, 0.0, 1.0), 1.0) * qt_Opacity;
}
