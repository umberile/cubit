# How to build a style

A style is one answer to "what does this city look like?". Every style dresses the same floor
plan, so they can be compared from the same spot, and swapped while you stand in it.

| File | What it decides |
|---|---|
| `crates/world/src/styles/<name>.rs` | Which pieces exist and where: `build_cell` |
| `crates/render/src/styles/<name>.rs` | `Look`: the sun, glass, and the style's own meshes |
| `crates/render/shaders/<name>/surface.frag` | Materials and light on surfaces |
| `crates/render/shaders/<name>/air.frag` | Fog, sky, post-processing, output |
| `crates/render/shaders/<name>/glass.frag` | Optional: see-through materials |

A style can build on another. Refined Engraving uses Engraving's pieces, meshes and shaders, with
`REFINED` defined where they part ways.

## The plan

`city.rs` says which cells are open. A cell is 185 m. X runs along the nave, and the gate is at
x = +1,110,000. Y is up; the street is at y = 0. Z runs across the nave. Cells with y >= 0 are the
upper city, cells below are the underlayer, and `is_outside` marks the outer face of the city.
`build.rs` has the tools: `for_walls`, `for_floors`, `free_frame`, and a `Frame` to place pieces.

These things stay the same in every style, because the player stands on them:

* the street: 46 m half-width, top at y = 0, along z = 0
* the walkways: 34 m out from the foot of each nave wall, top at y = 0
* the gate stays open, and nothing may block the nave or stand at the five viewpoints

## Pieces

A piece is a shape stretched to a box, with a rotation, a material number (0-255, yours to define)
and a random seed. Slots 0-3 are shared shapes,
which a style may also replace for itself. Slots from `Shape::OWN` to 15 are yours: fill them
in `Look::shapes` with `ShapeSet::define`. Meshes stay within -1..1, wind counter-clockwise seen from
outside, and can carry smooth or flat normals. `define_far` gives a cheaper one for the distance.

Tiers: 0 is visible for 12 km, 1 for 2.6 km, 2 for 650 m. Each adds to the one before.

Rules: no `sin`, `cos`, `powf` or other trigonometry in the world crate (`+ - * / sqrt` only), or
machines disagree about the city. Meshes and shaders may use anything. Randomness comes only from
`Frame::rng` or `Rng::at`.

Budgets, per view: under 600,000 pieces, under 15 million triangles including shadows.

## Shading

`common.glsl` has the frame data `F`, noise, and the simulation's `powerAt` and `insideAt`. Positions
are metres relative to the camera. For patterns fixed to the world, add `F.inward`, `F.height` and
`F.across`, which say where the camera is, or use the shape's own coordinates.
`surface.frag` writes linear HDR colour (alpha 1 exempts a surface from ambient occlusion) and the
normal. `shadow.glsl` gives `sunlit`, `lampOn` for the lamp in your hand, `sunlitAir` for shafts of light, and `solidTowardsSun` for light
soaking through thin walls. `tone.glsl` gives `toScreen`. `F.turn` and
`F.velocity` say how the camera moves, for fine patterns that should hide in motion. Shadow maps need `Look::sun`.

Glass shapes draw after everything else, and can read the opaque picture (binding 0) and its depth
(binding 1). Glass does not see other glass, and casts no shadow.
