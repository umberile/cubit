// Light in the air. Include after shadow.glsl, the textures of an air pass, a `thickness` and a `lightAt`,
// which says how much of the light there is at all, that many metres inward.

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

// Where in its step each pixel looks, from 0 to 1.
float grain(ivec2 pixel) {
    // Each pixel of a 2x2 block takes its own quarter of every step.
    float quarter = float(((pixel.x & 1) << 1) ^ ((pixel.y & 1) * 3));
    // From block to block the offset follows interleaved gradient noise, whose neighbours differ as
    // much as they can, so that what grain is left is fine and even.
    return (quarter + fract(52.9829189 * fract(dot(vec2(pixel >> 1), vec2(0.06711056, 0.00583715))))) / 4.0;
}

// x: sunlight scattered towards the eye, y: how much of what lies behind still gets through.
vec2 march(vec3 dir, float dist, float jitter) {
    const int STEPS = 24;
    const float DENSITY = 1.0 / 4200.0;
    const int THIN_STEPS = 9;
    float from = 0.0, to = min(dist, 8000.0);
    if (dir.x > 1e-5) to = min(to, F.inward / dir.x);
    if (F.inward < 0.0) from = dir.x < -1e-5 ? F.inward / dir.x : to;
    to = max(to, from);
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
        float density = DENSITY * thickness(F.inward - dir.x * t, F.height + dir.y * t);
        float keep = exp(-density * (next - last));
        lit += through * (1.0 - keep) * sunlitAir(dir * t) * lightAt(F.inward - dir.x * t);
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
    vec2 before = march(dir, perDepth / max(edge ? nearest : here, 1e-9), grain(at));
    vec2 behind = before;
    float share = 0.0;
    if (edge) {
        behind = march(dir, perDepth / max(farthest, 1e-9), grain(at));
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
