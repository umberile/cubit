// Looks at the pieces of one batch, and lists those worth drawing in their old order. Whoever
// includes this says with `skips` what is not. See crates/render/src/cull.rs.

#define OWN_PUSH
#include "common.glsl"

layout(local_size_x = 64) in;   // one for each piece a batch can have

struct Command { uint indexCount; uint instanceCount; uint firstIndex; int vertexOffset; uint firstInstance; };

layout(buffer_reference, scalar, buffer_reference_align = 4) writeonly buffer Commands { Command at[]; };
layout(buffer_reference, scalar, buffer_reference_align = 4) buffer Counts {
    uint drawn;   uint triangles;
    uint hidden;  uint outside;
    uint walls;   uint wallTriangles;
};

layout(push_constant, scalar) uniform Push {
    Frame frame;
    Commands commands;
    Counts counts;
    uint first;     // the batch that the first group looks at
    float margin;   // how much nearer than a wall something must be not to count as behind it
} push;

// A piece as it is seen. All of it lies between `low` and `high`, in pixels, and no nearer than
// `nearest`, in depth. Neither is known if it is `close` to the camera.
struct Seen {
    vec3 centre;
    vec3 halfSize;
    vec2 low;
    vec2 high;
    float nearest;
    bool close;
};

bool skips(Seen piece);

shared uint keptBits[2];
shared uint hiddenBits[2];

vec3 rotate(vec4 q, vec3 v) { return v + 2.0 * cross(q.xyz, cross(q.xyz, v) + q.w * v); }

const uint KEPT = 0, HIDDEN = 1, OUTSIDE = 2;

uint look(vec3 origin, float radius, Instance inst) {
    Seen piece;
    piece.centre = origin + inst.pos;
    piece.halfSize = inst.halfSize;

    // Where scene.vert has shrunk it to nothing.
    float reach = max(inst.halfSize.x, max(inst.halfSize.y, inst.halfSize.z));
    if (length(piece.centre) - reach >= radius * 0.98) return OUTSIDE;

    // Shapes may reach a little over the edge of their box.
    vec4 q = normalize(vec4(unpackSnorm2x16(inst.rot0), unpackSnorm2x16(inst.rot1)));
    vec3 h = inst.halfSize * 1.002;
    vec3 x = rotate(q, vec3(h.x, 0, 0)), y = rotate(q, vec3(0, h.y, 0)), z = rotate(q, vec3(0, 0, h.z));

    // For each side of the view, and for the near plane, whether all corners are beyond it.
    bvec4 beside = bvec4(true);
    bool behind = true;
    piece.low = vec2(1e9);
    piece.high = vec2(-1e9);
    piece.nearest = 0.0;
    piece.close = false;
    for (int i = 0; i < 8; i++) {
        vec3 corner = piece.centre + ((i & 1) != 0 ? x : -x) + ((i & 2) != 0 ? y : -y) + ((i & 4) != 0 ? z : -z);
        vec4 p = F.viewProj * vec4(corner, 1.0);
        beside = bvec4(beside.x && p.x > p.w, beside.y && p.x < -p.w, beside.z && p.y > p.w, beside.w && p.y < -p.w);
        behind = behind && p.w < F.near;
        piece.close = piece.close || p.w <= F.near;
        float w = max(p.w, F.near);
        // Pictures are stored from the top down.
        vec2 at = (0.5 + vec2(0.5, -0.5) * p.xy / w) * F.size;
        piece.low = min(piece.low, at);
        piece.high = max(piece.high, at);
        piece.nearest = max(piece.nearest, p.z / w);
    }
    if (behind || any(beside)) return OUTSIDE;
    return skips(piece) ? HIDDEN : KEPT;
}

void sift(bool walls) {
    uint i = gl_LocalInvocationIndex;
    if (i == 0) {
        keptBits[0] = 0;
        keptBits[1] = 0;
        hiddenBits[0] = 0;
        hiddenBits[1] = 0;
    }
    barrier();

    uint number = push.first + gl_WorkGroupID.x;
    Batch batch = F.batches.at[number];
    uint fate = OUTSIDE;
    if (i < batch.count) fate = look(batch.origin, batch.radius, F.instances.at[batch.first + i]);
    if (fate == KEPT) atomicOr(keptBits[i >> 5], 1u << (i & 31));
    if (fate == HIDDEN) atomicOr(hiddenBits[i >> 5], 1u << (i & 31));
    barrier();

    if (fate == KEPT) {
        // After everything that was kept before it, so that the order stays as it was. Where two
        // surfaces touch, the order decides which one is seen.
        uint before = bitCount(keptBits[i >> 5] & ((1u << (i & 31)) - 1)) + (i >= 32 ? bitCount(keptBits[0]) : 0);
        F.visible.at[batch.slot + before] = batch.first + i;
    }
    if (i == 0) {
        uint kept = bitCount(keptBits[0]) + bitCount(keptBits[1]);
        uint hidden = bitCount(hiddenBits[0]) + bitCount(hiddenBits[1]);
        push.commands.at[number] = Command(batch.indexCount, kept, batch.firstIndex, 0, batch.slot);
        uint triangles = kept * (batch.indexCount / 3);
        if (walls) {
            atomicAdd(push.counts.walls, kept);
            atomicAdd(push.counts.wallTriangles, triangles);
        } else {
            atomicAdd(push.counts.drawn, kept);
            atomicAdd(push.counts.triangles, triangles);
            atomicAdd(push.counts.hidden, hidden);
            atomicAdd(push.counts.outside, batch.count - kept - hidden);
        }
    }
}
