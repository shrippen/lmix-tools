#version 440

// Black and white from weights (KanteMonoLayer). Compile: tools/build-shaders.sh.
layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;

layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    vec3 weightVector;
};

layout(binding = 1) uniform sampler2D picture;

void main() {
    vec4 pixel = texture(picture, qt_TexCoord0);
    float grey = clamp(dot(pixel.rgb, weightVector), 0.0, 1.0);

    fragColor = vec4(vec3(grey), pixel.a) * qt_Opacity;
}
