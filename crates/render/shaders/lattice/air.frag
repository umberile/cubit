#version 460
#include "common.glsl"
#include "tone.glsl"

layout(set = 0, binding = 0) uniform sampler2D colorTex;
layout(set = 0, binding = 1) uniform sampler2D depthTex;
layout(set = 0, binding = 2) uniform sampler2D aoTex;
layout(set = 0, binding = 3) uniform sampler2D bloomTex;
layout(set = 0, binding = 4) uniform sampler2D normalTex;
layout(location = 0) in vec2 inUv;
layout(location = 0) out vec4 outColor;

void main() {
    vec3 color = texelFetch(colorTex, ivec2(gl_FragCoord.xy), 0).rgb * texture(aoTex, inUv).r;
    outColor = vec4(toScreen(color * F.exposure), 1.0);
}
