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

// Ambient occlusion and bounced light, averaged over one period of their noise without crossing
// edges.
vec2 smoothed(ivec2 at, float depth) {
    ivec2 limit = textureSize(aoTex, 0) - 1;
    vec2 sum = vec2(0.0);
    float weight = 0.0;
    for (int y = -2; y < 2; y++) {
        for (int x = -2; x < 2; x++) {
            ivec2 q = clamp(at + ivec2(x, y), ivec2(0), limit);
            float d = texelFetch(depthTex, q, 0).r;
            float w = max(1e-3, 1.0 - 14.0 * abs(d - depth) / max(depth, 1e-9));
            sum += vec2(texelFetch(aoTex, q, 0).r, texelFetch(colorTex, q, 0).a) * w;
            weight += w;
        }
    }
    return sum / weight;
}

// Averages a value over each block of 2x2 pixels, which quadruples the samples of a march for free.
vec2 quadAverage(vec2 v) {
    v += dFdxFine(v) * ((int(gl_FragCoord.x) & 1) == 0 ? 0.5 : -0.5);
    return v + dFdyFine(v) * ((int(gl_FragCoord.y) & 1) == 0 ? 0.5 : -0.5);
}

// x: sunlight scattered towards the eye, y: how much of what lies behind still gets through.
vec2 march(vec3 dir, float dist) {
    const int STEPS = 24;
    const float DENSITY = 1.0 / 4200.0;
    const int THIN_STEPS = 9;
    float from = 0.0, to = min(dist, 8000.0);
    if (dir.x > 1e-5) to = min(to, F.inward / dir.x);
    if (F.inward < 0.0) from = dir.x < -1e-5 ? F.inward / dir.x : to;
    to = max(to, from);
    // Each pixel of a 2x2 block takes its own quarter of every step.
    ivec2 pixel = ivec2(gl_FragCoord.xy);
    float quarter = float(((pixel.x & 1) << 1) ^ ((pixel.y & 1) * 3));
    // From block to block the offset follows interleaved gradient noise, whose neighbours differ as
    // much as they can, so that what grain is left is fine and even.
    float jitter = (quarter + fract(52.9829189 * fract(dot(vec2(pixel >> 1), vec2(0.06711056, 0.00583715))))) / 4.0;
    // Looking in from the gate, the thin air of the first stretch gets only some of the steps.
    float thick = dir.x < -1e-3 && F.height > 0.0 ? clamp((1400.0 - F.inward) / -dir.x, from, to) : from;
    int thin = thick > from ? THIN_STEPS : 0;
    // The others would each scatter the same amount if the air were even.
    float clear = exp(-DENSITY * (to - thick));
    float lit = 0.0, through = 1.0, last = from;
    for (int i = 0; i < STEPS; i++) {
        float next = i < thin
            ? mix(from, thick, float(i + 1) / float(thin))
            : thick - log(max(1.0 - float(i + 1 - thin) / float(STEPS - thin) * (1.0 - clear), 1e-5)) / DENSITY;
        float t = mix(last, next, jitter);
        // Air leaks out through the gate. It is thin for a long way in, and freezes to mist on
        // the threshold. Under the street it is still, and damp.
        float x = F.inward - dir.x * t;
        float above = mix(0.06, 1.0, smoothstep(700.0, 2800.0, x)) + 0.12 * exp(-x * x / 90000.0);
        float density = DENSITY * mix(3.0, above, smoothstep(-160.0, 0.0, F.height + dir.y * t));
        float keep = exp(-density * (next - last));
        lit += through * (1.0 - keep) * sunlitAir(dir * t);
        through *= keep;
        last = next;
    }
    return vec2(lit, through);
}

// The air in front of a pixel. Edges in the picture are smooth, but depth is not: a dark mass against
// bright haze would get a jagged outline. So near an edge the air is taken at both depths, and mixed
// by how much of the neighbourhood lies at each. All four pixels of a block use the same two depths,
// or averaging them would smear one into the other.
vec2 airAt(ivec2 at, vec3 dir, float perDepth) {
    ivec2 limit = textureSize(depthTex, 0) - 1;
    ivec2 corner = (at & ~1) - 1;
    float nearest = 0.0, farthest = 1e9;
    for (int i = 0; i < 16; i++) {
        float d = texelFetch(depthTex, clamp(corner + ivec2(i & 3, i >> 2), ivec2(0), limit), 0).r;
        nearest = max(nearest, d);
        farthest = min(farthest, d);
    }
    float here = texelFetch(depthTex, at, 0).r;
    bool edge = nearest > farthest * 1.25;
    vec2 before = march(dir, perDepth / max(edge ? nearest : here, 1e-9));
    vec2 behind = before;
    float share = 0.0;
    if (edge) {
        behind = march(dir, perDepth / max(farthest, 1e-9));
        float middle = (nearest + farthest) * 0.5;
        share = here < middle ? 0.5 : 0.0;
        for (int i = 0; i < 4; i++) {
            ivec2 side = ivec2((i & 1) * 2 - 1, 0);
            ivec2 q = clamp(at + (i < 2 ? side : side.yx), ivec2(0), limit);
            share += texelFetch(depthTex, q, 0).r < middle ? 0.125 : 0.0;
        }
    }
    return mix(quadAverage(before), quadAverage(behind), share);
}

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
