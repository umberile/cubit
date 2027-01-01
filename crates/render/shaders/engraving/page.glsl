// What the last pass of Engraving and of Illumination have in common. Include after shadow.glsl.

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

// How much depth or direction has to change before it is drawn as an edge. Between lines a broken
// contour goes unnoticed, but on plain wash it does not, so Illumination draws only the clear ones.
#ifdef ILLUMINATED
const float CONTOUR_FROM = 0.030, CREASE_FROM = 0.34;
#else
const float CONTOUR_FROM = 0.015, CREASE_FROM = 0.15;
#endif

// A hand-inked contour where surfaces part or meet.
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
#ifdef ILLUMINATED
        // Seen from both sides, because on plain wash a line with gaps would show.
        crease = max(crease, max(turnP, turnQ) - min(turnP, turnQ) * 3.0);
#else
        crease = max(crease, turnP - turnQ * 3.0);
#endif
    }
    // An outline belongs to the nearer of the two things it parts, and thins with distance: first
    // only its outer half is left, then that goes too.
    float reach = F.near / max(before, 1e-9);
    float outer = before > depth * 1.02 ? 1.0 : smoothstep(700.0, 150.0, reach);
    float contour = smoothstep(CONTOUR_FROM, CONTOUR_FROM + 0.03, step * max(abs(dot(n, dir)), 0.1)) * outer;
    contour = max(contour, 0.8 * smoothstep(CREASE_FROM, CREASE_FROM + 0.35, crease) * smoothstep(1.1, 0.75, light) * smoothstep(3000.0, 300.0, reach));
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
