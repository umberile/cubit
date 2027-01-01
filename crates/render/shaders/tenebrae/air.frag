#version 460
#include "common.glsl"
#include "shadow.glsl"
#include "tone.glsl"
#include "district.glsl"
#include "tenebrae/light.glsl"

layout(set = 0, binding = 0) uniform sampler2D colorTex;
layout(set = 0, binding = 1) uniform sampler2D depthTex;
layout(set = 0, binding = 2) uniform sampler2D aoTex;
layout(set = 0, binding = 3) uniform sampler2D bloomTex;
layout(location = 0) in vec2 inUv;
layout(location = 0) out vec4 outColor;

// How thick the air is, metres inward and above the street. Thinner near the gate, where it leaks.
float thickness(float x, float y) {
    return mix(1.8, mix(0.10, 0.70, smoothstep(500.0, 3200.0, x)), smoothstep(-160.0, 0.0, y));
}
float lightAt(float x) { return litAt(x); }
#include "monolith/march.glsl"

// Keeps its colours up into the lights, and its darks open.
vec3 tonemap(vec3 x) {
    // A short toe. What is dark may be dark, as long as it can be read.
    float y = dot(x, vec3(0.30, 0.55, 0.15));
    x *= (y + 0.018) / (y + 0.085) * 1.12;
    float peak = max(x.r, max(x.g, x.b));
    float mapped = peak * (1.0 + peak / 9.0) / (0.62 + peak);
    vec3 c = x * (mapped / max(peak, 1e-5));
    return min(mix(c, vec3(mapped), smoothstep(0.80, 1.20, mapped) * 0.6), 1.0);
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
        color = color * mix(0.30, 1.0, v.x) + v.y * v.x * 0.30 * vec3(1.0, 0.94, 0.85);
    }
    vec2 air = airAt(at, dir, F.near * length(ray));
    float west = sat(-dir.x * 0.5 + 0.5), toSun = dot(dir, F.sun);
    float phase = 0.30 * (1.0 + 0.3 * toSun + 0.3 * toSun * toSun);
    // Air that no sun reaches still holds the glow from the heart of the city.
    vec3 haze = HEART * (0.02 + 0.40 * pow(west, 4.0) + 1.3 * pow(west, 40.0)) + SKY * 0.07;
    haze = mix(SKY * 0.05, haze, smoothstep(-160.0, 0.0, F.height + dir.y * 200.0));
    if (F.worn > 0.0) {
        // And it is only as bright as the districts it lies in.
        float reach = min(depth > 0.0 ? F.near * length(ray) / depth : 8000.0, 8000.0), sum = 0.0, all = 0.0;
        for (int i = 0; i < 6; i++) {
            float t = reach * (float(i) + 0.5) / 6.0, w = exp(-t / 4200.0);
            sum += w * districtAround(F.inward - dir.x * t).x;
            all += w;
        }
        haze *= mix(0.06, 1.0, sum / all);
    }
    color = color * air.y + (SUN_COLOR * phase * air.x + haze * (1.0 - air.y)) * mix(1.0, 0.35, centreAt(F.inward));
    color += textureLod(bloomTex, inUv, 0.0).rgb * 0.08;
    outColor = vec4(toScreen(tonemap(color * F.exposure)), 1.0);
}
