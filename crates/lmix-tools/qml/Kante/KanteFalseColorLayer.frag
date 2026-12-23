#version 440

// False colour by luma bands (KanteFalseColorLayer). Compile: tools/build-shaders.sh.
// Up to ten bands: range = (from, to, 0, 0) in Rec. 709 luma, tone = (r, g, b, 1).
layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;

layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    float strength;
    vec4 range0;
    vec4 range1;
    vec4 range2;
    vec4 range3;
    vec4 range4;
    vec4 range5;
    vec4 range6;
    vec4 range7;
    vec4 range8;
    vec4 range9;
    vec4 tone0;
    vec4 tone1;
    vec4 tone2;
    vec4 tone3;
    vec4 tone4;
    vec4 tone5;
    vec4 tone6;
    vec4 tone7;
    vec4 tone8;
    vec4 tone9;
};

layout(binding = 1) uniform sampler2D picture;

bool inside(vec4 range, float luma) {
    return luma >= range.x && luma <= range.y;
}

void main() {
    vec4 pixel = texture(picture, qt_TexCoord0);
    float luma = dot(pixel.rgb, vec3(0.2126, 0.7152, 0.0722));

    // Outside every band: the luma as grey. The first band that holds the pixel wins.
    vec3 shown = vec3(luma);
    if (inside(range0, luma)) {
        shown = tone0.rgb;
    } else if (inside(range1, luma)) {
        shown = tone1.rgb;
    } else if (inside(range2, luma)) {
        shown = tone2.rgb;
    } else if (inside(range3, luma)) {
        shown = tone3.rgb;
    } else if (inside(range4, luma)) {
        shown = tone4.rgb;
    } else if (inside(range5, luma)) {
        shown = tone5.rgb;
    } else if (inside(range6, luma)) {
        shown = tone6.rgb;
    } else if (inside(range7, luma)) {
        shown = tone7.rgb;
    } else if (inside(range8, luma)) {
        shown = tone8.rgb;
    } else if (inside(range9, luma)) {
        shown = tone9.rgb;
    }

    fragColor = vec4(mix(pixel.rgb, shown, strength), pixel.a) * qt_Opacity;
}
