#version 460
#include "common.glsl"
#include "shadow.glsl"
#include "tone.glsl"
#include "monolith/light.glsl"

layout(set = 0, binding = 0) uniform sampler2D colorTex;
layout(set = 0, binding = 1) uniform sampler2D depthTex;
layout(set = 0, binding = 2) uniform sampler2D aoTex;
layout(set = 0, binding = 3) uniform sampler2D bloomTex;
layout(location = 0) in vec2 inUv;
layout(location = 0) out vec4 outColor;

// How thick the air is, metres inward and above the street. It leaks out through the gate: it is thin
// for a long way in, and freezes to mist on the threshold. Under the street it is still, and damp.
float thickness(float x, float y) {
    float above = mix(0.06, 1.0, smoothstep(700.0, 2800.0, x)) + 0.12 * exp(-x * x / 90000.0);
    return mix(3.0, above, smoothstep(-160.0, 0.0, y));
}
float lightAt(float x) { return 1.0; }
#include "monolith/march.glsl"

// A filmic curve with a long black toe.
vec3 tonemap(vec3 x) {
    x = max(x - 0.004, 0.0);
    return clamp(x * (2.51 * x + 0.02) / (x * (2.43 * x + 0.62) + 0.16), 0.0, 1.0);
}

void main() {
    ivec2 at = ivec2(gl_FragCoord.xy);
    vec3 color = texelFetch(colorTex, at, 0).rgb;
    float depth = texelFetch(depthTex, at, 0).r;
    vec2 s = inUv * 2.0 - 1.0;
    vec3 ray = F.forward + F.right * s.x * F.tanX - F.up * s.y * F.tanY;
    vec3 dir = normalize(ray);

    if (depth > 0.0) {
        vec2 v = smoothed(at, depth);
        color = color * mix(0.6, 1.0, v.x) + v.y * v.x * 0.25 * vec3(1.0, 0.97, 0.93);
    }
    vec2 air = airAt(at, dir, F.near * length(ray));
    float toSun = dot(dir, F.sun);
    float phase = 0.46 * (1.0 + 0.3 * toSun + 0.3 * toSun * toSun);
    // Even unlit air gives back a little, more so below, where it parts one dark mass from the next.
    vec3 dim = mix(DEEP * 0.016, COOL * 0.006, smoothstep(-160.0, 0.0, F.height));
    color = color * air.y + SUN_COLOR * phase * air.x + dim * (1.0 - air.y);
    color += textureLod(bloomTex, inUv, 0.0).rgb * 0.05;
    outColor = vec4(toScreen(tonemap(color * 0.8 * F.exposure)), 1.0);
}
