#version 460
#include "common.glsl"
#include "shadow.glsl"
#include "tone.glsl"
#include "ossuary/light.glsl"

layout(set = 0, binding = 0) uniform sampler2D colorTex;
layout(set = 0, binding = 1) uniform sampler2D depthTex;
layout(set = 0, binding = 2) uniform sampler2D aoTex;
layout(set = 0, binding = 3) uniform sampler2D bloomTex;
layout(set = 0, binding = 4) uniform sampler2D normalTex;
layout(location = 0) in vec2 inUv;
layout(location = 0) out vec4 outColor;

float occlusionAt(ivec2 at, float depth) {
    // Averages exactly one period of the noise, without crossing edges.
    ivec2 limit = textureSize(aoTex, 0) - 1;
    float sum = 0.0, weight = 0.0;
    for (int y = -2; y < 2; y++) {
        for (int x = -2; x < 2; x++) {
            ivec2 q = clamp(at + ivec2(x, y), ivec2(0), limit);
            float d = texelFetch(depthTex, q, 0).r;
            float w = max(1e-3, 1.0 - 14.0 * abs(d - depth) / max(depth, 1e-9));
            sum += texelFetch(aoTex, q, 0).r * w;
            weight += w;
        }
    }
    return sum / weight;
}

// Past this distance shafts of light are too close together to tell apart, and only make noise.
const float SHAFTS = 1300.0;

// Wet air along a ray. Sunlight hangs in it wherever the vault lets some in. `near` steps look for
// shafts of light, and a few longer ones cover the distance.
// rgb: light added on the way, a: what is left of the light from behind.
vec4 airAlong(vec3 origin, vec3 dir, float dist, int near, float jitter) {
    const int FAR = 4;
    vec3 light = vec3(0.0);
    float through = 1.0;
    // There is no air outside, so do not spend steps there.
    float start = F.inward - origin.x;
    float from = 0.0, to = min(dist, 9000.0);
    if (dir.x > 1e-5) to = min(to, start / dir.x);
    if (start < 0.0) from = dir.x < -1e-5 ? start / dir.x : to;
    // Seen from outside, a ray that finds no wall has either gone in at the gate, or only run past
    // the loaded part of the city.
    vec3 entry = origin + dir * from + vec3(0.0, F.height - 250.0, F.across);
    bool past = start < 0.0 && dist > 1e8 && max(abs(entry.y), abs(entry.z)) > 260.0;
    if (to <= from || past) return vec4(light, through);

    float forward = 0.016 + 0.47 * pow(sat(dot(dir, F.sun) * 0.5 + 0.5), 7.0);
    // Towards the centre the air is warm. Towards the gate it is thin and cold.
    vec3 ambient = normalize(vec3(dir.x * 1.2 - 0.25, 0.35, 0.0));
    float turn = min(to, from + SHAFTS);
    float last = from;
    for (int i = 0; i < near + FAR; i++) {
        float s = float(i + 1 - near) / float(FAR);
        float next = i < near ? mix(from, turn, float(i + 1) / float(near)) : mix(turn, to, s * s);
        if (next <= last) continue;
        vec3 pos = origin + dir * mix(last, next, jitter);
        float height = F.height + pos.y;
        float inward = F.inward - pos.x;
        float density = mix(1.0 / 800.0, 1.0 / 1500.0, smoothstep(-200.0, 500.0, height)) * (1.0 - 0.5 * smoothstep(900.0, 1400.0, height)) * insideAt(inward);
        vec3 here = glowFrom(ambient, height, inward, 1.0) * 0.38;
        float mean = 0.25 + 0.25 * smoothstep(700.0, 1200.0, height);
        float sun = i < near ? mix(sunlitAir(pos), mean, smoothstep(0.3, 0.9, (last - from) / SHAFTS)) : mean;
        // Under the street the air is full of red dust.
        vec3 tint = mix(vec3(0.62, 0.20, 0.14), vec3(1.15, 0.76, 0.78), smoothstep(-260.0, 20.0, height));
        here += SUNLIGHT * tint * forward * sun;
        float keep = exp(-density * (next - last));
        light += through * (1.0 - keep) * here;
        through *= keep;
        last = next;
    }
    return vec4(light, through);
}

// Where a point shows up in the picture, and how far in front of what is drawn there it lies (in
// proportion to its distance; negative behind it).
vec3 inPicture(vec3 p) {
    float z = max(dot(p, F.forward), F.near);
    vec2 uv = vec2(dot(p, F.right) / F.tanX, -dot(p, F.up) / F.tanY) / z * 0.5 + 0.5;
    return vec3(uv, 1.0 - textureLod(depthTex, uv, 0.0).r * z / F.near);
}

// Follows a reflected ray across the picture until it passes behind something. Returns the colour
// found there, and the distance.
vec4 mirrored(vec3 from, vec3 dir) {
    float before = 0.0, reach = 4.0;
    bool going = true;
    for (int i = 0; i < 12; i++) {
        vec3 seen = inPicture(from + dir * reach);
        if (any(lessThan(seen.xy, vec2(0.0))) || any(greaterThan(seen.xy, vec2(1.0))) || seen.z < 0.0) going = false;
        if (going) {
            before = reach;
            reach *= 1.7;
        }
    }
    for (int i = 0; i < 5; i++) {
        float middle = (before + reach) * 0.5;
        if (inPicture(from + dir * middle).z < 0.0) reach = middle;
        else before = middle;
    }
    vec3 seen = inPicture(from + dir * reach);
    vec2 border = min(seen.xy, 1.0 - seen.xy);
    // Where the picture has no answer, guess something dark at the distance of the walls.
    vec4 guess = vec4(0.03, 0.018, 0.018, 260.0 / max(abs(dir.z), 0.1));
    vec4 found = vec4(min(textureLod(colorTex, seen.xy, 0.0).rgb, vec3(6.0)), reach);
    return mix(guess, found, smoothstep(0.0, 0.04, min(border.x, border.y)) * step(seen.z, 0.0) * step(-0.5, seen.z));
}

// Each pixel of a 2x2 block marches a quarter of a step apart, and they share what they find. This
// gives shafts of light four times the steps. Blocks that straddle an edge do not share.
vec4 averaged(vec4 own, float edge) {
    vec2 back = vec2(0.5) - vec2(ivec2(gl_FragCoord.xy) & 1);
    vec4 row = own + dFdxFine(own) * back.x;
    vec4 block = row + dFdyFine(row) * back.y;
    return mix(block, own, smoothstep(0.25, 0.8, edge));
}

// A soft shoulder. Very bright colours lose a little of their colour, as they do on film.
vec3 tonemap(vec3 x) {
    float peak = max(x.r, max(x.g, x.b));
    float mapped = 1.0 - exp(-peak * 1.15);
    vec3 c = x * (mapped / max(peak, 1e-5));
    c = mix(c, vec3(mapped), smoothstep(0.75, 1.0, mapped) * 0.35);
    // A little more weight in the shadows.
    return c * mix(0.60, 1.0, smoothstep(0.0, 0.42, mapped));
}

void main() {
    ivec2 at = ivec2(gl_FragCoord.xy);
    vec4 surface = texelFetch(colorTex, at, 0);
    float depth = texelFetch(depthTex, at, 0).r;
    vec2 s = inUv * 2.0 - 1.0;
    vec3 ray = F.forward + F.right * s.x * F.tanX - F.up * s.y * F.tanY;
    float dist = depth > 0.0 ? F.near / depth * length(ray) : 1e9;

    vec3 color = surface.rgb;
    // Nothing is left outside but a little cold light, and it is only seen through the gate.
    if (depth <= 0.0 && F.inward > 0.0) color = mix(vec3(0.001, 0.002, 0.006), vec3(0.010, 0.018, 0.042), exp(-abs(ray.y) * 6.0));
    if (depth > 0.0) color *= mix(occlusionAt(at, depth), 1.0, surface.a);

    vec3 dir = normalize(ray);
    vec4 normal = texelFetch(normalTex, at, 0);
    bool polished = depth > 0.0 && normal.a > 0.6;
    ivec2 odd = at & 1;
    float turn = fract(52.9829189 * fract(dot(vec2(at >> 1), vec2(0.06711056, 0.00583715))));
    float jitter = (float(odd.x ^ odd.y) * 2.0 + float(odd.y) + mix(0.38, 0.62, turn)) * 0.25;

    // Polished floors spend most of their steps on the air in the reflection.
    vec4 air = airAlong(vec3(0.0), dir, dist, polished ? 6 : 18, jitter);
    vec4 reflection = vec4(0.0);
    if (polished) {
        vec3 N = normalize(normal.xyz * 2.0 - 1.0);
        vec3 bounce = reflect(dir, N);
        bounce = normalize(vec3(bounce.x, max(bounce.y, 0.01), bounce.z));
        vec4 found = mirrored(dir * dist, bounce);
        vec4 between = airAlong(dir * dist, bounce, found.w, 10, jitter);
        reflection.rgb = found.rgb * between.a + between.rgb;
        reflection.a = mix(0.10, 0.85, pow(1.0 - sat(-dot(dir, N)), 4.0));
    }
    float rim = log2(clamp(dist, 1.0, 4000.0)) + reflection.a * 4.0;
    float edge = abs(dFdxFine(rim)) + abs(dFdyFine(rim));
    air = averaged(air, edge);
    reflection = averaged(reflection, edge);

    color = mix(color, reflection.rgb, reflection.a) * air.a + air.rgb;
    color += textureLod(bloomTex, inUv, 0.0).rgb * 0.15;
    outColor = vec4(toScreen(tonemap(color * F.exposure)), 1.0);
}
