// Shadows from the one distant light some styles have. Include after common.glsl, and only in
// styles whose `Look` names a sun.

layout(set = 0, binding = 5) uniform sampler2DArrayShadow shadowTex;
layout(set = 0, binding = 6) uniform sampler2DArray shadowDepthTex;   // the same map, unfiltered

// Never return from inside a loop here: the software driver used for tests (llvmpipe, Mesa 25.2)
// then crashes on the next texture read.

// The sharpest cascade that covers a camera-relative position, or -1 if none does.
int cascadeAt(vec3 pos) {
    int found = -1;
    for (int i = 3; i >= 0; i--) {
        vec3 p = (F.shadowProj[i] * vec4(pos, 1.0)).xyz;
        if (all(lessThan(abs(p.xy), vec2(0.97)))) found = i;
    }
    return found;
}

// Where a position falls in a cascade. xy: in the map, z: depth, 0 to 1 over SUN_RANGE metres.
vec3 shadowCoord(vec3 pos, int cascade) {
    vec3 p = (F.shadowProj[cascade] * vec4(pos, 1.0)).xyz;
    return vec3(p.xy * 0.5 + 0.5, p.z);
}

// Depth 1.0 in the shadow map is this many metres.
const float SUN_RANGE = 60000.0;

// How much sun reaches a surface: 0 in shadow, 1 in light.
float sunlit(vec3 pos, vec3 N) {
    int i = cascadeAt(pos);
    if (i < 0) return 1.0;
    // Step off the surface by about a texel, or it shades itself.
    float slant = 1.0 - max(dot(N, F.sun), 0.0);
    vec3 p = shadowCoord(pos + (N * (0.6 + 1.6 * slant) + F.sun * 0.6) * F.shadowTexel[i], i);
    float t = 1.0 / float(textureSize(shadowTex, 0).x);
    float sum = 0.0;
    for (int y = -1; y <= 1; y++)
        for (int x = -1; x <= 1; x++)
            sum += texture(shadowTex, vec4(p.xy + vec2(x, y) * t, float(i), p.z));
    return sum / 9.0;
}

// The same for a point in the air, cheaply enough to call while marching through fog.
float sunlitAir(vec3 pos) {
    int i = cascadeAt(pos);
    if (i < 0) return 1.0;
    vec3 p = shadowCoord(pos, i);
    return texture(shadowTex, vec4(p.xy, float(i), p.z));
}

// How far light had to travel through solid matter to reach a position, in metres. For wax, bone
// and other things light soaks into.
float solidTowardsSun(vec3 pos) {
    int i = cascadeAt(pos);
    if (i < 0) return 0.0;
    vec3 p = shadowCoord(pos, i);
    return max(p.z - texture(shadowDepthTex, vec3(p.xy, float(i))).r, 0.0) * SUN_RANGE;
}

// How much light of your lamp reaches a surface, 0 to about 1.
float lampOn(vec3 pos, vec3 N) {
    vec3 to = F.lampAt - pos;
    float dist = length(to);
    vec3 L = to / dist;
    float facing = sat(dot(N, L));
    float cone = smoothstep(0.80, 0.97, dot(-L, F.lampAim));
    float much = F.lamp * cone * smoothstep(0.0, 0.15, facing) * (0.15 + 0.85 * facing)
               * 3000.0 / (dist * dist + 3000.0) * smoothstep(250.0, 110.0, dist);
    // Most of a picture is outside the cone, and need not ask what is in the way.
    if (much > 0.002) {
        // Step off the surface by about a texel, as above. Here a texel grows with the distance.
        float t = 1.0 / float(textureSize(shadowTex, 0).x);
        vec4 q = F.lampProj * vec4(pos + N * 1.6 * dist * t * (1.2 + 2.0 * (1.0 - facing)), 1.0);
        vec3 p = vec3(q.xy / q.w * 0.5 + 0.5, q.z / q.w);
        float sum = 0.0;
        for (int y = -1; y <= 1; y++)
            for (int x = -1; x <= 1; x++)
                sum += texture(shadowTex, vec4(p.xy + vec2(x, y) * t, 4.0, p.z));
        much *= sum / 9.0;
    }
    return much;
}
