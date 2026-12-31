#version 460
layout(set = 0, binding = 0) uniform sampler2D source;
layout(location = 0) in vec2 inUv;
layout(location = 0) out vec3 outColor;

void main() {
    vec2 t = 1.0 / vec2(textureSize(source, 0));
    vec3 c = textureLod(source, inUv, 0.0).rgb * 4.0;
    c += (textureLod(source, inUv + t * vec2(1, 0), 0.0).rgb + textureLod(source, inUv - t * vec2(1, 0), 0.0).rgb
        + textureLod(source, inUv + t * vec2(0, 1), 0.0).rgb + textureLod(source, inUv - t * vec2(0, 1), 0.0).rgb) * 2.0;
    c += textureLod(source, inUv + t, 0.0).rgb + textureLod(source, inUv - t, 0.0).rgb
       + textureLod(source, inUv + t * vec2(1, -1), 0.0).rgb + textureLod(source, inUv + t * vec2(-1, 1), 0.0).rgb;
    outColor = c / 16.0 * 0.85;
}
