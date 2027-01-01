// Sunlight on great flat walls, and what it does to everything around. Include after shadow.glsl.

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

// How much sun reaches a surface, through one cascade. Shadows here fall across kilometres of flat wall,
// where the usual step off the surface would move their edges by tens of metres. So each texel is
// compared with the exact height of the surface's own plane above it, and no step is needed.
float sunThrough(int cascade, vec3 pos, vec3 N, float facing) {
    mat4 m = F.shadowProj[cascade];
    vec3 across = normalize(vec3(m[0][0], m[1][0], m[2][0]));
    vec3 up = normalize(vec3(m[0][1], m[1][1], m[2][1]));
    float texel = F.shadowTexel[cascade];
    vec3 p = shadowCoord(pos, cascade);
    vec2 slope = vec2(dot(N, across), dot(N, up)) / max(facing, 0.05) * texel / SUN_RANGE;
    float bias = (0.25 * texel + 0.03) / SUN_RANGE;
    ivec2 size = textureSize(shadowDepthTex, 0).xy;
    vec2 at = p.xy * vec2(size) - 0.5;
    ivec2 corner = ivec2(floor(at));
    vec2 f = at - vec2(corner);
    // A box three texels wide, sliding smoothly over four.
    float sum = 0.0;
    for (int y = -1; y <= 2; y++) {
        for (int x = -1; x <= 2; x++) {
            vec2 w = mix(vec2(1.0), vec2(1.0) - f, equal(ivec2(x, y), ivec2(-1)));
            w = mix(w, f, equal(ivec2(x, y), ivec2(2)));
            ivec2 q = clamp(corner + ivec2(x, y), ivec2(0), size - 1);
            float plane = p.z + dot(slope, vec2(x, y) - f) - bias;
            sum += w.x * w.y * step(plane, texelFetch(shadowDepthTex, ivec3(q, cascade), 0).r);
        }
    }
    return sum / 9.0;
}

float sunOn(vec3 pos, vec3 N, float facing) {
    int i = cascadeAt(pos);
    if (i < 0) return 1.0;
    float sun = sunThrough(i, pos, N, facing);
    // Towards its rim each cascade hands over to the next, or the edges would show a step.
    vec2 rim = abs(shadowCoord(pos, i).xy * 2.0 - 1.0);
    float share = smoothstep(0.82, 0.96, max(rim.x, rim.y));
    if (i < 3 && share > 0.0) sun = mix(sun, sunThrough(i + 1, pos, N, facing), share);
    return sun;
}
