#version 460
#include "common.glsl"

// `centroid`: multisampled edges would otherwise be shaded at points outside the surface, which on
// long thin faces can be many metres away.
layout(location = 0) centroid out vec3 outPos;
layout(location = 1) centroid out vec3 outNormal;
layout(location = 2) centroid out vec3 outLocal;
layout(location = 3) centroid out vec3 outLocalNormal;
layout(location = 4) flat out vec3 outHalf;
layout(location = 5) flat out uint outTag;
// How open a place on carved stone is, and whether it is a crease or an edge.
layout(location = 6) centroid out vec2 outWorn;

vec3 rotate(vec4 q, vec3 v) { return v + 2.0 * cross(q.xyz, cross(q.xyz, v) + q.w * v); }

// The walls are drawn twice when what is behind them is hidden, and have to come out the same.
invariant gl_Position;

void main() {
    Vertex v = F.vertices.at[gl_VertexIndex];
    uint number = gl_DrawID + uint(push.params.y), who = gl_InstanceIndex;
    Draw draw;
    if (push.params.z > 0.5) {
        Batch batch = F.batches.at[number];
        draw = Draw(batch.origin, batch.radius);
        who = F.visible.at[who];
    } else {
        draw = F.draws.at[number];
    }
    Instance inst = F.instances.at[who];
    vec3 centre = draw.origin + inst.pos;

    // Near the limit of its tier a piece sinks into whatever it is attached to, so detail
    // arrives without popping.
    float reach = max(inst.halfSize.x, max(inst.halfSize.y, inst.halfSize.z));
    float grow = 1.0 - smoothstep(draw.radius * 0.8, draw.radius * 0.98, length(centre) - reach);
    vec3 halfSize = inst.halfSize * grow;

    float bevel = min(0.45, 0.22 * min(halfSize.x, min(halfSize.y, halfSize.z)));
    vec3 local = v.pos * halfSize - sign(v.pos) * v.inset * bevel;
    vec3 normal = normalize(v.normal / max(inst.halfSize, vec3(1e-3)));

    vec4 q = normalize(vec4(unpackSnorm2x16(inst.rot0), unpackSnorm2x16(inst.rot1)));
    outPos = centre + rotate(q, local);
    outNormal = rotate(q, normal);
    outLocal = local;
    outLocalNormal = normal;
    outHalf = inst.halfSize;
    outTag = inst.tag;
    outWorn = v.worn;
    int camera = int(push.params.x);
    mat4 proj = camera == 0 ? F.viewProj : camera == 5 ? F.lampProj : F.shadowProj[min(camera - 1, 3)];
    gl_Position = proj * vec4(outPos, 1.0);
}
