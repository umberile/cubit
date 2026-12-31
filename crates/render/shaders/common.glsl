#extension GL_EXT_buffer_reference : require
#extension GL_EXT_scalar_block_layout : require

// All positions are relative to the camera, in metres. See docs/DESIGN.md, "Scale".

struct Vertex { vec3 pos; vec3 inset; vec3 normal; };
struct Instance { vec3 pos; vec3 halfSize; uint rot0; uint rot1; uint tag; };
struct Draw { vec3 origin; float radius; };

layout(buffer_reference, scalar, buffer_reference_align = 4) readonly buffer Vertices { Vertex at[]; };
layout(buffer_reference, scalar, buffer_reference_align = 4) readonly buffer Instances { Instance at[]; };
layout(buffer_reference, scalar, buffer_reference_align = 4) readonly buffer Draws { Draw at[]; };

layout(buffer_reference, scalar, buffer_reference_align = 16) readonly buffer Frame {
    mat4 viewProj;
    vec3 right;   float tanX;      // camera axes, and the half-angles of the view
    vec3 up;      float tanY;
    vec3 forward; float near;
    float height;                  // camera height above street level
    float inward;                  // camera distance inside the eastern wall
    float across;                  // camera distance from the middle of the nave
    float time;
    vec2 size;                     // render size in pixels
    float exposure;
    float lamp;                    // 0 or 1
    Vertices vertices;
    Instances instances;
    Draws draws;
};

layout(push_constant, scalar) uniform Push {
    Frame frame;
    vec4 params;
} push;

#define F push.frame

float sat(float x) { return clamp(x, 0.0, 1.0); }

float hash21(vec2 p) {
    vec3 q = fract(vec3(p.xyx) * 0.1031);
    q += dot(q, q.yzx + 33.33);
    return fract((q.x + q.y) * q.z);
}

float hash31(vec3 p) {
    p = fract(p * 0.1031);
    p += dot(p, p.zyx + 31.32);
    return fract((p.x + p.y) * p.z);
}

float noise3(vec3 p) {
    vec3 i = floor(p), f = fract(p);
    f = f * f * (3.0 - 2.0 * f);
    return mix(
        mix(mix(hash31(i), hash31(i + vec3(1, 0, 0)), f.x),
            mix(hash31(i + vec3(0, 1, 0)), hash31(i + vec3(1, 1, 0)), f.x), f.y),
        mix(mix(hash31(i + vec3(0, 0, 1)), hash31(i + vec3(1, 0, 1)), f.x),
            mix(hash31(i + vec3(0, 1, 1)), hash31(i + vec3(1, 1, 1)), f.x), f.y), f.z);
}

// Layered noise. `footprint` is the size of a pixel in the units of `p`: layers finer than a pixel
// fade to their average instead of shimmering.
float fbm(vec3 p, float footprint) {
    vec3 keep = 1.0 - smoothstep(vec3(0.35), vec3(1.0), footprint * vec3(1.0, 2.17, 4.71));
    float n = 0.5;
    if (keep.x > 0.0) n += (noise3(p) - 0.5) * 0.55 * keep.x;
    if (keep.y > 0.0) n += (noise3(p * 2.17 + 7.1) - 0.5) * 0.28 * keep.y;
    if (keep.z > 0.0) n += (noise3(p * 4.71 + 3.7) - 0.5) * 0.17 * keep.z;
    return n;
}

// How much power reaches a height. A stand-in until the district simulation exists (roadmap M4).
float powerAt(float height) { return smoothstep(-110.0, 4.0, height); }

// 1 inside the city, falling to 0 through the thickness of the gate.
float insideAt(float inward) { return smoothstep(5.0, 200.0, inward); }

// Light arriving from a direction. The city has no sun: light comes from its centre, which is
// always west of this gate, and from every powered surface. `soft` is 1 for diffuse light and 0
// for a mirror.
vec3 lightFrom(vec3 dir, float height, float inward, float soft) {
    float p = powerAt(height) * insideAt(inward);
    float west = sat(-dir.x * 0.5 + 0.5);
    vec3 above = mix(vec3(0.74, 0.78, 0.86), vec3(1.42, 1.38, 1.30), smoothstep(-0.3, 1.0, dir.y));
    vec3 below = vec3(0.95, 0.66, 0.30);
    vec3 upper = mix(below, above, smoothstep(-0.55 - soft * 0.4, 0.15 + soft * 0.4, dir.y));
    upper *= mix(0.42, 1.0, west);
    upper += vec3(1.75, 1.42, 0.92) * pow(west, mix(14.0, 3.0, soft)) * mix(1.4, 0.6, soft);

    // Below the street there is only what falls through the gaps.
    vec3 lower = vec3(0.010, 0.0045, 0.0055);
    lower += vec3(0.62, 0.50, 0.34) * pow(sat(dir.y * 0.9 + 0.1), mix(6.0, 2.0, soft))
             * exp(min(height, 0.0) / 210.0) * insideAt(inward);
    return mix(lower, upper, p);
}
