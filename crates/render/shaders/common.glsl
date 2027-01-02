#extension GL_EXT_buffer_reference : require
#extension GL_EXT_scalar_block_layout : require

// All positions are relative to the camera, in metres. See docs/DESIGN.md, "Scale".

struct Vertex { vec3 pos; vec3 inset; vec3 normal; vec2 worn; };
struct Instance { vec3 pos; vec3 halfSize; uint rot0; uint rot1; uint tag; };
struct Draw { vec3 origin; float radius; };
// Up to 64 pieces of one shape and one chunk, when what is hidden is left out. See crates/render/src/cull.rs.
struct Batch { vec3 origin; float radius; uint first; uint count; uint slot; uint indexCount; uint firstIndex; };
struct HandVertex { vec3 pos; vec3 normal; vec3 rest; vec2 way; vec3 mark; float open; uint kind; };

layout(buffer_reference, scalar, buffer_reference_align = 4) readonly buffer Vertices { Vertex at[]; };
layout(buffer_reference, scalar, buffer_reference_align = 4) readonly buffer Instances { Instance at[]; };
layout(buffer_reference, scalar, buffer_reference_align = 4) readonly buffer Draws { Draw at[]; };
layout(buffer_reference, scalar, buffer_reference_align = 4) readonly buffer Batches { Batch at[]; };
layout(buffer_reference, scalar, buffer_reference_align = 4) buffer Places { uint at[]; };
layout(buffer_reference, scalar, buffer_reference_align = 4) readonly buffer HandVertices { HandVertex at[]; };

// Your hands are drawn this much smaller and nearer than they are. That looks the same, and keeps
// them in front of a wall you stand against.
const float HAND_SCALE = 0.3;
// Whatever is nearer than this is a hand. The body keeps its eyes further from everything else.
const float HAND_REACH = 0.25;
const uint SEAM_COUNT = 6, SEAM_POINTS = 24;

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
    HandVertices hands;
    vec3 sun;     float hasSun;    // direction towards the sun, for styles that have one
    vec4 shadowTexel;              // metres per shadow texel, for each cascade
    mat4 shadowProj[4];
    vec3 turn;                     // how fast the camera turns, radians per second around each axis
    vec3 velocity;                 // and moves, metres per second
    float closed;                  // 1 when your eyes are shut
    vec2 seamState[SEAM_COUNT];    // how much of each seam is open, and how much of that is gold
    vec4 seams[SEAM_COUNT * SEAM_POINTS];   // places on the hand at rest, and how far along
    vec3 lampAt;                   // where your lamp hangs, and which way it shines
    vec3 lampAim;
    mat4 lampProj;                 // from there to its layer of the shadow map
    vec3 phase;                    // like inward, height and across, but small anywhere: for patterns
    Batches batches;
    Places visible;                // where the pieces are that are left of each batch
    vec4 districts[24];            // light, disorder, what is left in the orb, work: see `Near` in power.rs
    float firstDistrict;           // the number of the first one
    float worn;                    // 1 if any of them is not as it was made
    vec4 glows[8];                 // small lights: where one is and how far it reaches, and then its colour
    float faded;                   // how much of the colour red is gone
};

#ifndef OWN_PUSH
layout(push_constant, scalar) uniform Push {
    Frame frame;
    vec4 params;   // scene passes: x = which camera (0 the player, 1-4 a shadow cascade, 5 the lamp), y = first draw,
                   // z = 1 if draws are batches and only `visible` pieces are drawn
} push;
#endif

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

// How much power reaches a height. What a district gets is in district.glsl.
float powerAt(float height) { return smoothstep(-110.0, 4.0, height); }

// 1 inside the city, falling to 0 through the thickness of the gate.
float insideAt(float inward) { return smoothstep(5.0, 200.0, inward); }

