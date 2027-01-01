#version 460
#include "common.glsl"
#include "tone.glsl"

layout(set = 0, binding = 0) uniform sampler2D colorTex;
layout(set = 0, binding = 1) uniform sampler2D depthTex;
layout(set = 0, binding = 2) uniform sampler2D aoTex;
layout(set = 0, binding = 3) uniform sampler2D bloomTex;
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

// The air is clean, so near things stay dark and sharp. It only fills with light over kilometres,
// and mostly in the direction of the heart of the city.
void march(vec3 dir, float from, float to, float jitter, inout vec3 light, inout float through) {
    const int STEPS = 7;
    if (to <= from) return;
    float west = sat(-dir.x * 0.5 + 0.5);
    // The heart of the city is a blade of light as tall as the nave, hottest at street level.
    float aside = abs(dir.z) / max(-dir.x, 1e-3), above = max(dir.y, 0.0) / max(-dir.x, 1e-3);
    float blade = dir.x < 0.0 ? exp(-above * 2.2) / (1.0 + pow(aside / (0.006 + 0.01 * above), 2.0)) : 0.0;
    float halo = dir.x < 0.0 ? exp(-above * 4.0) / (1.0 + pow(aside / 0.07, 2.0)) : 0.0;
    // It stands on the horizon. Below that the street has its own reflection of it.
    float risen = exp(min(dir.y, 0.0) * 30.0);
    blade *= risen;
    halo *= risen;
    vec3 bright = vec3(0.006, 0.009, 0.014);
    bright += vec3(0.05, 0.065, 0.085) * pow(west, 14.0);
    bright += vec3(1.20, 1.50, 1.80) * blade + vec3(0.20, 0.30, 0.42) * halo;
    bright += vec3(2.9, 2.85, 2.75) * pow(west, 1800.0);
    float last = from;
    for (int i = 0; i < STEPS; i++) {
        float s = (float(i) + 1.0) / float(STEPS);
        float next = from + (to - from) * s * s * s;
        float t = mix(last, next, jitter);
        float height = F.height + dir.y * t;
        float p = powerAt(height);
        vec3 dim = vec3(0.011, 0.0012, 0.0010) + vec3(0.040, 0.036, 0.046) * exp(min(height, 0.0) / 90.0);
        // Light falls through the gaps on either side of the street, and the street casts a shadow.
        float off = abs(F.across + dir.z * t), blur = 12.0 - min(height, 0.0) * 0.12;
        dim += vec3(0.040, 0.046, 0.062) * exp(min(height, 0.0) / 260.0)
               * smoothstep(46.0 - blur * 0.4, 46.0 + blur, off) * smoothstep(243.0 + blur * 0.4, 243.0 - blur, off);
        float density = mix(1.0 / 1700.0, 1.0 / 5600.0, p) * insideAt(F.inward - dir.x * t);
        float keep = exp(-density * (next - last));
        light += through * (1.0 - keep) * mix(dim, bright, p);
        through *= keep;
        last = next;
    }
}

void airAlong(vec3 dir, float dist, out vec3 light, out float through) {
    light = vec3(0.0);
    through = 1.0;
    // There is no air outside, so do not spend steps there.
    float from = 0.0, to = min(dist, 60000.0);
    if (dir.x > 1e-5) to = min(to, F.inward / dir.x);
    if (F.inward < 0.0) from = dir.x < -1e-5 ? F.inward / dir.x : to;
    // Seen from outside, a ray that finds no wall has only run past the loaded part of the city.
    if (F.inward < 0.0 && dist > 1e8) return;

    float jitter = fract(52.9829189 * fract(dot(gl_FragCoord.xy, vec2(0.06711056, 0.00583715))));
    // The layer where power gives out gets its own steps, because light changes abruptly there.
    float enter = to, leave = to;
    if (abs(dir.y) > 1e-5) {
        float a = (-110.0 - F.height) / dir.y, b = (4.0 - F.height) / dir.y;
        enter = clamp(min(a, b), from, to);
        leave = clamp(max(a, b), from, to);
    }
    march(dir, from, enter, jitter, light, through);
    march(dir, enter, leave, jitter, light, through);
    march(dir, leave, to, jitter, light, through);
}

vec3 tonemap(vec3 x) {
    // Blacks stay black, and bright light turns white before its colour turns to neon.
    float peak = max(x.r, max(x.g, x.b));
    float mapped = peak * (1.0 + peak / 16.0) / (0.62 + peak);
    mapped = pow(mapped, 1.32) * 1.16;   // deeper shadows
    vec3 c = x * (mapped / max(peak, 1e-5));
    return mix(c, vec3(mapped), smoothstep(0.45, 1.15, mapped) * 0.85);
}

void main() {
    ivec2 at = ivec2(gl_FragCoord.xy);
    vec4 surface = texelFetch(colorTex, at, 0);
    float depth = texelFetch(depthTex, at, 0).r;
    vec2 s = inUv * 2.0 - 1.0;
    vec3 ray = F.forward + F.right * s.x * F.tanX - F.up * s.y * F.tanY;
    float dist = depth > 0.0 ? F.near / depth * length(ray) : 1e9;

    vec3 color = surface.rgb;
    if (depth > 0.0) color *= mix(occlusionAt(at, depth), 1.0, surface.a);

    vec3 light; float through;
    airAlong(normalize(ray), dist, light, through);
    color = color * through + light;
    color += textureLod(bloomTex, inUv, 0.0).rgb * 0.34;
    outColor = vec4(toScreen(tonemap(color * F.exposure)), 1.0);
}
