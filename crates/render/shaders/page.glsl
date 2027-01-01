// What is laid over the picture: writing, boxes and lines. Mirrors `Quad` in page.rs.
#extension GL_EXT_buffer_reference : require
#extension GL_EXT_scalar_block_layout : require

struct Quad {
    vec4 box;      // left, top, right, bottom, in pixels
    vec4 color;    // as the screen shows it
    vec2 from;     // letters: where in the sheet. Fades: how strong it begins and ends, left to right
    float gap;     // slabs: how many pixels of it are shadow, on every side
    uint kind;     // 0 letter, 1 flat, 2 slab, 3 fade
};
layout(buffer_reference, scalar, buffer_reference_align = 16) readonly buffer Quads { Quad at[]; };
layout(buffer_reference, scalar, buffer_reference_align = 4) readonly buffer Sheet { uint at[]; };
layout(push_constant, scalar) uniform Push {
    Quads quads;
    vec2 size;      // of the picture, in pixels
    Sheet sheet;
} push;
const int SHEET = 1024;   // also in page.rs
