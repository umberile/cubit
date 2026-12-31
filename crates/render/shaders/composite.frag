#version 460
#include "common.glsl"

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

// The air. Marched so that a single ray can pass from the lit city into the dark below it.
void march(vec3 dir, float from, float to, float jitter, inout vec3 light, inout float through) {
    const int STEPS = 10;
    if (to <= from) return;
    float west = sat(-dir.x * 0.5 + 0.5);
    float last = from;
    for (int i = 0; i < STEPS; i++) {
        // Steps lengthen with distance.
        float s = (float(i) + 1.0) / float(STEPS);
        float next = from + (to - from) * s * s * s;
        float t = mix(last, next, jitter);
        float height = F.height + dir.y * t;
        float inside = insideAt(F.inward - dir.x * t);
        float p = powerAt(height);

        vec3 bright = mix(vec3(0.05, 0.055, 0.07), vec3(1.05, 1.04, 1.02), smoothstep(0.0, 0.42, west));
        bright += vec3(0.75, 0.62, 0.36) * west * west;
        bright += vec3(1.5, 1.15, 0.62) * pow(west, 24.0);
        bright *= 1.0 + 0.25 * smoothstep(0.0, 4000.0, height);
        vec3 dim = vec3(0.034, 0.0055, 0.0045) + vec3(0.26, 0.17, 0.09) * exp(min(height, 0.0) / 80.0);
        float density = mix(1.0 / 1500.0, 1.0 / 5600.0, p) * inside;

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
    // Soft shoulder that lets white stay white and gold stay gold.
    float peak = max(x.r, max(x.g, x.b));
    float mapped = peak * (1.0 + peak / 11.0) / (0.52 + peak);
    vec3 c = x * (mapped / max(peak, 1e-5));
    return mix(c, vec3(mapped), smoothstep(0.75, 1.25, mapped) * 0.75);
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
    color += textureLod(bloomTex, inUv, 0.0).rgb * 0.22;

    color = tonemap(color * F.exposure);
    color = mix(color * 12.92, 1.055 * pow(max(color, vec3(1e-6)), vec3(1.0 / 2.4)) - 0.055, step(0.0031308, color));
    // Dither, or the long fog gradients band.
    float n = hash21(gl_FragCoord.xy) + hash21(gl_FragCoord.xy + 71.0) - 1.0;
    outColor = vec4(color + n / 255.0, 1.0);
}
