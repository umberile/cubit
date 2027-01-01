#version 460
#include "common.glsl"
#include "shadow.glsl"
#include "monolith/light.glsl"

layout(location = 0) centroid in vec3 inPos;
layout(location = 1) centroid in vec3 inNormal;
layout(location = 2) centroid in vec3 inLocal;
layout(location = 3) centroid in vec3 inLocalNormal;
layout(location = 4) flat in vec3 inHalf;
layout(location = 5) flat in uint inTag;

// a: light bounced from nearby lit places. Noisy; the air pass smooths it.
layout(location = 0) out vec4 outColor;
layout(location = 1) out vec4 outNormal;

// Must match `Material` in crates/world/src/styles/monolith.rs.
const uint STONE = 0, EMBER = 1;

// Sixteen different values in every 4x4 block of pixels, so that averaging a block is exact.
float bayer(ivec2 p) {
    int x = p.x & 3, y = p.y & 3, d = x ^ y;
    return (float(((d & 1) << 3) | ((y & 1) << 2) | (d & 2) | (y >> 1)) + 0.5) / 16.0;
}

// Anti-aliased joint lines. They fade out before they would turn into moire.
float joint(float x, float period, float width, float pixel) {
    float d = abs(fract(x / period + 0.5) - 0.5) * period;
    return (1.0 - smoothstep(width - pixel * 0.5, width + pixel, d)) * (1.0 - smoothstep(0.08, 0.35, pixel / period))
           * min(1.0, width * 2.0 / max(pixel, 1e-5));
}

// How much of the surroundings is in sunlight. Dry stone looks all around; wet stone looks mostly
// where a mirror would.
float litAround(vec3 pos, vec3 N, vec3 mirror, float wet) {
    float turn = bayer(ivec2(gl_FragCoord.xy));
    vec3 axis = normalize(mix(N, mirror, wet * 0.8));
    vec3 T = normalize(abs(axis.y) < 0.9 ? cross(axis, vec3(0, 1, 0)) : cross(axis, vec3(1, 0, 0)));
    vec3 B = cross(axis, T);
    const int TAPS = 5;
    float sum = 0.0;
    for (int i = 0; i < TAPS; i++) {
        float angle = 6.2832 * fract(turn * 7.13 + float(i) * 0.618034);
        float r = sqrt((float(i) + turn) / float(TAPS)) * mix(0.95, 0.3, wet);
        vec3 dir = (T * cos(angle) + B * sin(angle)) * r + axis * sqrt(1.0 - r * r);
        float reach = mix(20.0, 460.0, fract(turn * 3.7 + float(i) * 0.381966));
        sum += sunlitAir(pos + N + dir * reach);
    }
    return sum / float(TAPS);
}

void main() {
    uint material = (inTag >> 8) & 0xffu;
    vec3 N = normalize(inNormal);
    float dist = length(inPos);
    vec3 V = -inPos / max(dist, 1e-3);
    // Metres inward from the gate, above the street, and across the nave. Shared by all pieces, so
    // that joints run on from one mass to the next.
    vec3 W = vec3(F.inward - inPos.x, F.height + inPos.y, F.across + inPos.z);

    vec3 a = abs(N);
    bool flatways = a.y > max(a.x, a.z);
    vec2 uv = flatways ? W.xz : (a.x > a.z ? W.zy : W.xy);
    vec2 px = max(fwidth(uv), vec2(1e-5));
    float pixel = max(px.x, px.y);

    // Stone poured in lifts of 80 by 40 cubits, and great joints every stadion.
    float tone = hash21(floor(uv / vec2(37.0, 18.5)) + a.zx * 31.0);
    float lines = max(joint(uv.x, 37.0, 0.16, px.x), joint(uv.y, 18.5, 0.16, px.y));
    lines = max(lines, max(joint(uv.x, 185.0, 0.55, px.x), joint(uv.y, 185.0, 0.55, px.y)));
    vec3 albedo = vec3(0.60, 0.585, 0.56) * (1.0 + (tone - 0.5) * 0.11 * (1.0 - smoothstep(2.0, 9.0, pixel)));
    // Clouding, and the streaks that water has left on upright faces.
    albedo *= 0.91 + 0.18 * fbm(vec3(uv * vec2(0.012, 0.005), 1.0), pixel * 0.012);
    if (!flatways) albedo *= 0.86 + 0.28 * fbm(vec3(uv.x * 0.9, uv.y * 0.012, 2.0), px.x * 0.9);
    if (pixel < 0.25) {
        // Measured on the piece itself: a long way from the gate, W is too coarse for this.
        vec3 b = abs(inLocalNormal);
        vec2 at = b.y > max(b.x, b.z) ? inLocal.xz : (b.x > b.z ? inLocal.zy : inLocal.xy);
        float near = 1.0 - smoothstep(0.06, 0.25, pixel);
        if (flatways) {
            // Underfoot: trowelled smooth, scuffed, and cut into slabs of 8 cubits.
            float scuff = 0.6 * fbm(vec3(at * 0.7, 4.0), pixel * 0.7) + fbm(vec3(at * 14.0, 8.0), pixel * 14.0) - 0.8;
            float slabs = hash21(floor(at / 3.7));
            albedo *= 1.0 + near * (scuff * 0.38 + (slabs - 0.5) * 0.12);
            lines = max(lines, near * 0.8 * max(joint(at.x, 3.7, 0.012, px.x), joint(at.y, 3.7, 0.012, px.y)));
        } else {
            // Close up: the grain of the boards, the seams between them, and the holes of the ties.
            float grain = fbm(vec3(at.x * 1.3, at.y * 22.0, tone * 50.0), px.y * 22.0);
            float board = hash21(vec2(floor(at.y / 0.2313), floor(at.x / 3.7)) + 5.0);
            vec2 tie = (fract(at / vec2(1.85, 0.925)) - 0.5) * vec2(1.85, 0.925);
            tie.x = abs(tie.x) - 0.46;
            float hole = 1.0 - smoothstep(0.022, 0.030 + pixel, length(tie));
            albedo *= 1.0 + near * ((grain - 0.5) * 0.30 + (board - 0.5) * 0.10);
            float seams = max(joint(at.x, 1.85, 0.005, px.x), joint(at.y, 0.925, 0.005, px.y));
            lines = max(lines, near * max(0.55 * seams, 0.9 * hole));
            // Air bubbles, where the pour met the boards.
            vec2 cell = at / 0.11;
            float which = hash21(floor(cell));
            float bubble = length(fract(cell) - 0.5 + 0.5 * (vec2(which, fract(which * 17.0)) - 0.5));
            float size = 0.11 * sat(which * 2.0 - 1.0);
            lines = max(lines, (1.0 - smoothstep(0.003, 0.012, pixel)) * 0.7 * (1.0 - smoothstep(size * 0.6, size + 0.01, bubble)));
        }
    }
    albedo *= 1.0 - 0.72 * lines;

    // Below the street the same stone has gone dark and wet.
    float inside = smoothstep(2.0, 40.0, W.x);
    float sunk = smoothstep(4.0, -120.0, W.y) * inside + smoothstep(-150.0, -1500.0, W.y) * (1.0 - inside);
    float stain = sunk > 0.0 ? smoothstep(0.35, 0.65, fbm(vec3(uv.x * 0.05, uv.y * 0.006, 7.0), px.x * 0.05)) * mix(0.45, 1.0, inside) : 0.0;
    albedo *= mix(vec3(1.0), mix(vec3(0.29, 0.285, 0.28), vec3(0.11, 0.105, 0.10), stain), sunk);
    float wet = sunk * inside * mix(0.45, 0.9, stain);

    float facing = max(dot(N, F.sun), 0.0);
    float sun = facing > 0.0 ? sunlit(inPos, N) : 0.0;
    vec3 color = albedo * SUN_COLOR * facing * sun;
    vec3 halfway = normalize(V + F.sun + vec3(0.0, 1e-4, 0.0));
    color += SUN_COLOR * sun * facing * wet * 0.7 * pow(sat(dot(N, halfway)), 60.0);
    color += albedo * COOL * mix(0.003, 0.017, inside) * (1.0 + 0.5 * N.y);
    // What falls through the gaps beside the street spends itself on the way down.
    color += (albedo + 0.1 * wet) * COOL * 0.13 * sunk * inside * sat(0.6 + 0.4 * N.y) * exp(min(W.y, 0.0) / 420.0);

    // A mirror takes more of a grazing view.
    float shine = wet * (0.05 + 0.5 * pow(1.0 - sat(dot(N, V)), 4.0));
    float bounce = litAround(inPos, N, reflect(-V, N), wet) * inside * (dot(albedo, vec3(0.33)) + shine);

    // The mains, as lines of light along both walls of the underlayer.
    if (inside > 0.0 && W.y < 0.0) {
        for (int i = 0; i < 2; i++) {
            vec2 to = vec2(-462.5 - W.y, (i == 0 ? -272.0 : 272.0) - W.z);
            float r = length(to) + 0.5;
            color += (albedo + 0.03 * wet) * GLOW * (0.25 + sat(dot(N.yz, to / r))) * 16.0 / (r + 6.0) * exp(-r / 220.0);
        }
    }
    if (F.lamp > 0.0) {
        float cone = smoothstep(0.72, 0.99, dot(-V, F.forward));
        color += (albedo * sat(dot(N, V)) + wet * 0.3 * pow(sat(dot(N, V)), 90.0)) * LAMP * cone
                 / (dist * dist + 16.0) * smoothstep(300.0, 60.0, dist);
    }
    if (material == EMBER) {
        color = GLOW * 7.0;
        bounce = 0.0;
    }
    // Outside there is no air to soften the distance, so the wall ends in the dark.
    if (F.inward < 0.0) {
        float seen = 1.0 - smoothstep(3500.0, 9000.0, dist);
        color *= seen;
        bounce *= seen;
    }
    outColor = vec4(color, bounce);
    outNormal = vec4(N * 0.5 + 0.5, 1.0);
}
