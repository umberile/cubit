# How to build a style

A style is one answer to "what does this city look like?". Every style dresses the same floor
plan, so they can be compared from the same spot, and swapped while you stand in it.

| File | What it decides |
|---|---|
| `crates/world/src/styles/<name>.rs` | Which pieces exist and where: `build_cell` |
| `crates/render/src/styles/<name>.rs` | `Look`: the sun, glass, and the style's own meshes |
| `crates/render/shaders/<name>/surface.frag` | Materials and light on surfaces |
| `crates/render/shaders/<name>/air.frag` | Fog, sky, post-processing, output |
| `crates/render/shaders/<name>/shafts.frag` | Optional: sunlight in the air, found before `air.frag` reads it |
| `crates/render/shaders/<name>/glass.frag` | Optional: see-through materials |

A style can build on another. Refined Engraving uses Engraving's pieces, meshes and shaders, with
`REFINED` defined where they part ways. Tenebrae uses its figures, streets and everything that can be
changed, and has walls, materials and light of its own. It is `Style::PLAYED`: the game starts in it, and
the tests about walking and changing things use it.

## The plan

`city.rs` says which cells are open, anywhere in the cube. A cell is 185 m. `build_cell` gets a `Spot`:
where the cell is, and what kind of place it belongs to.

* `spot.local` is the cell as seen from its own hall, and decides shapes. X runs along the hall, and
  inward is -X. Y is up; the street is at y = 0. Z runs across it, and the middle is z = 0. Cells with
  y >= 0 are the upper city, cells below are the underlayer.
* `spot.cell` is its place in the world. Ask `is_open` about neighbours with it, and take randomness
  from it. Mixing the two up gives no error, only wrong walls or the same numbers everywhere.

`is_outside` marks the outer face of the city.
`build.rs` has the tools: `for_walls`, `for_floors`, `free_frame`, and a `Frame` to place pieces.

These things stay the same in every style, because the player stands on them:

* the street: 46 m half-width, top at y = 0, along z = 0
* the walkways: 34 m out from the foot of each nave wall, top at y = 0
* the gates stay open, and nothing may block a nave or stand at the five viewpoints

## Pieces

A piece is a shape stretched to a box, with a rotation, a material number (0-255, yours to define;
Engraving keeps the upper four bits for `Frame::mark`, which tells its shader which way a wall faces) and a random seed. Slots 0-3 are shared shapes,
which a style may also replace for itself. Slots from `Shape::OWN` to `Shape::COUNT` are yours: fill them
in `Look::shapes` with `ShapeSet::define`. Meshes stay within -1..1, wind counter-clockwise seen from
outside, and can carry smooth or flat normals. `define_far` gives a cheaper one for the distance.
`masonry.rs` turns a profile into mouldings, plinths, balusters and arches. `define_carved` takes a figure
from `crates/render/carve`, which is carved while the game is built and has a third, finest version for
close by. The player collides with the near version, which is the middle one of a figure.

Large walls should be `Shape::BLOCK`. Only those hide what is behind them when hiding is on, so a block
must never have holes cut into it by its shader. Everything see-through is glass.

What can be changed is marked with `Frame::part`, and `build_cell` gets the changes. So far only the
engraved styles and Tenebrae have such parts (`styles/engraving/works.rs`). The others keep changes but do not show them.

Every style has the cages people travel with: call `cage::build` with a `Kit` that names your iron,
timber and stone. Its place must stay free, and `stops::stop_in` says where that is. If your ground is
higher or lower than usual there, say so in `Stop::rise`; a test checks it.

Tiers: 0 is visible for 12 km, 1 for 2.6 km, 2 for 650 m. Each adds to the one before.

Rules: no `sin`, `cos`, `powf` or other trigonometry in the world crate (`+ - * / sqrt` only), or
machines disagree about the city. Meshes and shaders may use anything. Randomness comes only from
`Frame::rng` or `Rng::at`.

Budgets, per view: under 600,000 pieces, under 15 million triangles including shadows.

## Shading

`common.glsl` has the frame data `F`, noise, `powerAt` and `insideAt`. `district.glsl` says how much light a district still has (`litAt`) and how it is doing. A style that leaves it out never goes dark. Positions
are metres relative to the camera. `F.inward`, `F.height` and `F.across` say where the camera is
in its hall. For patterns fixed to the world, start from `F.phase` instead: the same three, kept small, because a
shader can no longer tell neighbouring millimetres apart a thousand kilometres from the gate.
`surface.frag` writes linear HDR colour (alpha 1 exempts a surface from ambient occlusion) and the
normal. `shadow.glsl` gives `sunlit`, `lampOn` for the lamp in your hand, `sunlitAir` for shafts of light, and `solidTowardsSun` for light
soaking through thin walls. `tone.glsl` gives `toScreen`. `F.turn` and
`F.velocity` say how the camera moves, for fine patterns that should hide in motion. Shadow maps need `Look::sun`.

Glass shapes draw after everything else, and can read the opaque picture (binding 0) and its depth
(binding 1). Glass does not see other glass, and casts no shadow.
