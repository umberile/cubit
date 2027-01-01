#version 460
#include "page.glsl"
layout(location = 0) out flat int outQuad;
void main() {
    vec2 corner = vec2(gl_VertexIndex % 6 == 1 || gl_VertexIndex % 6 == 2 || gl_VertexIndex % 6 == 4,
                       gl_VertexIndex % 6 == 2 || gl_VertexIndex % 6 == 4 || gl_VertexIndex % 6 == 5);
    outQuad = gl_VertexIndex / 6;
    vec4 box = push.quads.at[outQuad].box;
    gl_Position = vec4(mix(box.xy, box.zw, corner) / push.size * 2.0 - 1.0, 0.0, 1.0);
}
