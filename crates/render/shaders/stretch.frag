#version 460
#include "common.glsl"
// Shows a picture that was drawn smaller than the window. Catmull-Rom, which keeps lines crisp where
// plain blending would turn them grey.
layout(binding = 0) uniform sampler2D pictureTex;
layout(location = 0) in vec2 inUv;
layout(location = 0) out vec4 outColor;

void main() {
    vec2 size = vec2(textureSize(pictureTex, 0));
    vec2 p = inUv * size, middle = floor(p - 0.5) + 0.5, f = p - middle;
    vec2 w0 = f * (-0.5 + f * (1.0 - 0.5 * f));
    vec2 w1 = 1.0 + f * f * (-2.5 + 1.5 * f);
    vec2 w2 = f * (0.5 + f * (2.0 - 1.5 * f));
    vec2 w3 = f * f * (-0.5 + 0.5 * f);
    // The two in the middle are one look between them.
    vec2 w12 = w1 + w2;
    vec2 at[3] = vec2[3]((middle - 1.0) / size, (middle + w2 / w12) / size, (middle + 2.0) / size);
    vec2 w[3] = vec2[3](w0, w12, w3);
    vec3 sum = vec3(0.0);
    for (int y = 0; y < 3; y++)
        for (int x = 0; x < 3; x++)
            sum += textureLod(pictureTex, vec2(at[x].x, at[y].y), 0.0).rgb * w[x].x * w[y].y;
    outColor = vec4(clamp(sum, 0.0, 1.0), 1.0);
}
