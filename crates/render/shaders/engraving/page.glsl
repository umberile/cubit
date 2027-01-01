// What the last pass of Engraving is made of. Include after shadow.glsl.

layout(set = 0, binding = 0) uniform sampler2D colorTex;
layout(set = 0, binding = 1) uniform sampler2D depthTex;
layout(set = 0, binding = 2) uniform sampler2D aoTex;
layout(set = 0, binding = 3) uniform sampler2D bloomTex;
layout(set = 0, binding = 4) uniform sampler2D normalTex;
layout(location = 0) in vec2 inUv;
layout(location = 0) out vec4 outColor;

float depthAt(ivec2 at) {
    return texelFetch(depthTex, clamp(at, ivec2(0), textureSize(depthTex, 0) - 1), 0).r;
}

vec3 normalAt(ivec2 at) {
    return texelFetch(normalTex, clamp(at, ivec2(0), textureSize(normalTex, 0) - 1), 0).xyz * 2.0 - 1.0;
}

#ifdef REFINED
// How light a surface is over a few pixels around here. Far away, where a window is a few pixels
// wide, this is what lets a wall be one tone.
float lightAround(ivec2 at, float depth, float here) {
    ivec2 limit = textureSize(colorTex, 0) - 1;
    float sum = here, weight = 1.0;
    for (int i = 0; i < 12; i++) {
        float turn = float(i) * 2.39996, r = F.size.y / 110.0 * sqrt((float(i) + 0.5) / 12.0);
        ivec2 q = clamp(at + ivec2(round(vec2(cos(turn), sin(turn)) * r)), ivec2(0), limit);
        float w = max(0.0, 1.0 - 9.0 * abs(texelFetch(depthTex, q, 0).r - depth) / max(depth, 1e-9));
        sum += min(texelFetch(colorTex, q, 0).r, 1.5) * w;
        weight += w;
    }
    return sum / weight;
}
#endif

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

// Share of the first stretch of air that the sun reaches: beams between the piers. Not jittered,
// because noise in the light would fray the lines.
float beams(vec3 dir, float dist) {
    const int STEPS = 20;
    float reach = min(dist, 3600.0);
    float sum = 0.0, last = 0.0;
    for (int i = 0; i < STEPS; i++) {
        float s = (float(i) + 1.0) / float(STEPS);
        float next = reach * s * s;
        float t = mix(last, next, 0.5);
        sum += sunlitAir(dir * t) * insideAt(F.inward - dir.x * t) * (next - last);
        last = next;
    }
    return sum / 3600.0;
}

// A hand-inked contour where surfaces part or meet.
#ifdef REFINED
const float CREASE_END = 1800.0;   // metres; beyond, only silhouettes are drawn
#else
const float CREASE_END = 3000.0;
#endif

struct Outline {
    float contour;   // 0 to 1
    float reach;     // distance of the nearest surface around here
    float hidden;    // depth of the nearest surface a few pixels away
};

Outline outlineAt(ivec2 at, float depth, vec3 dir, float light) {
    // Depth is linear across a flat surface here, so a second difference finds only edges.
    int r = max(1, int(round(F.size.y / 1000.0)));
    float crease = 0.0, step = 0.0, before = depth, hidden = depth;
    vec3 n = normalAt(at);
    const ivec2 WAYS[4] = ivec2[](ivec2(1, 0), ivec2(0, 1), ivec2(1, 1), ivec2(1, -1));
    for (int i = 0; i < 4; i++) {
        float p = depthAt(at + WAYS[i] * r), q = depthAt(at - WAYS[i] * r);
        step = max(step, abs(p + q - 2.0 * depth) / max(max(max(p, q), depth), 1e-9));
        before = max(before, max(p, q));
        hidden = max(hidden, max(depthAt(at + WAYS[i] * r * 3), depthAt(at - WAYS[i] * r * 3)));
        // At a crease one side still agrees. Where neither does, the steps are finer than a pixel.
        float turnP = 1.0 - dot(normalAt(at + WAYS[i] * r), n), turnQ = 1.0 - dot(normalAt(at - WAYS[i] * r), n);
        crease = max(crease, turnP - turnQ * 3.0);
    }
    // An outline belongs to the nearer of the two things it parts, and thins with distance: first
    // only its outer half is left, then that goes too.
    float reach = F.near / max(before, 1e-9);
    float outer = before > depth * 1.02 ? 1.0 : smoothstep(700.0, 150.0, reach);
    float contour = smoothstep(0.015, 0.045, step * max(abs(dot(n, dir)), 0.1)) * outer;
    contour = max(contour, 0.8 * smoothstep(0.15, 0.5, crease) * smoothstep(1.1, 0.75, light) * smoothstep(CREASE_END, CREASE_END * 0.1, reach));
    return Outline(contour, reach, hidden);
}

// The light at the heart of the city, as seen in one direction.
struct Heart {
    float away;     // angle from it
    float around;   // direction around it
    float ray;      // uneven from ray to ray, around zero
    float glow;
};

Heart heartAt(vec3 dir, bool outside) {
    // The heart of the city is bare paper, and lines stream out of it. Seen from outside, all its
    // light comes through the gate.
    vec3 source = outside ? normalize(vec3(F.inward, 230.0 - F.height, -F.across)) : vec3(-1.0, 0.0, 0.0);
    vec3 side = normalize(vec3(-source.z, 0.0, source.x));
    float away = acos(clamp(dot(dir, source), -1.0, 1.0));
    float around = atan(dot(dir, cross(side, source)), dot(dir, side));
    float ray1 = hand2(vec2(around * 9.0, 1.0)).x + hand2(vec2(around * 31.0, 5.0)).x * 0.7;
    // From outside the wall already carries the glow, and more would drown the arch.
    float heart = outside ? exp(-away * 3.4) * (1.0 + ray1 * 1.1) : exp(-away * 2.8) * (1.0 + ray1 * 1.9);
    return Heart(away, around, ray1, heart);
}
