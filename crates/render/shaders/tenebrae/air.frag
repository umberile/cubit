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
layout(set = 0, binding = 4) uniform sampler2D shaftsTex;
layout(location = 0) in vec2 inUv;
layout(location = 0) out vec4 outColor;

#include "tenebrae/thickness.glsl"
#include "monolith/march.glsl"

// What `shafts.frag` found, averaged over one period of its pattern, so that nothing is left of it. Where
// something stands in front of something far away, each has air of its own, and they are mixed by how much
// of the neighbourhood lies at each.
vec2 shaftsAt(ivec2 at, float here, vec3 dir, float perDepth) {
    ivec2 limit = textureSize(depthTex, 0) - 1, most = textureSize(shaftsTex, 0) - 1;
    float d[16], nearest = here, farthest = here;
    vec2 v[16];
    for (int i = 0; i < 16; i++) {
        ivec2 q = clamp(((at - 3) >> 1) + ivec2(i & 3, i >> 2), ivec2(0), most);
        d[i] = texelFetch(depthTex, min(q * 2, limit), 0).r;
        v[i] = texelFetch(shaftsTex, q, 0).rg;
        nearest = max(nearest, d[i]);
        farthest = min(farthest, d[i]);
    }
    if (nearest <= farthest * 1.25) {
        vec2 sum = vec2(0.0);
        for (int i = 0; i < 16; i++) sum += v[i];
        return sum / 16.0;
    }
    float middle = (nearest + farthest) * 0.5;
    vec3 front = vec3(0.0), behind = vec3(0.0);
    for (int i = 0; i < 16; i++) {
        if (d[i] < middle) behind += vec3(v[i], 1.0); else front += vec3(v[i], 1.0);
    }
    float share = here < middle ? 0.5 : 0.0;
    for (int i = 0; i < 4; i++) {
        ivec2 side = ivec2((i & 1) * 2 - 1, 0);
        ivec2 q = clamp(at + (i < 2 ? side : side.yx), ivec2(0), limit);
        share += texelFetch(depthTex, q, 0).r < middle ? 0.125 : 0.0;
    }
    // Something so thin that none of them met it.
    if (front.z == 0.0) front = vec3(march(dir, perDepth / max(nearest, 1e-9), 0.5), 1.0);
    if (behind.z == 0.0) behind = vec3(march(dir, perDepth / max(farthest, 1e-9), 0.5), 1.0);
    return mix(front.xy / front.z, behind.xy / behind.z, share);
}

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
    vec2 air = shaftsAt(at, depth, dir, F.near * length(ray));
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
    if (F.faded > 0.0) {
        // Red is the first thing you lose. What is gold or the colour of stone stays as it is.
        float red = color.r - max(color.g, color.b) * 1.25;
        color.r -= max(red, 0.0) * F.faded;
    }
    outColor = vec4(toScreen(tonemap(color * F.exposure)), 1.0);
}
