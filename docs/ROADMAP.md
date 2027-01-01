# Roadmap

Each milestone ends in something you can run and judge. No dates: the order matters more, and each step can change the ones after it.

## M0: First light · done

A window, a free camera and one slice of the city.

- [x] 64-bit world positions, camera-relative rendering, unlimited view depth
- [x] Deterministic generation in three tiers of detail
- [x] Background streaming
- [x] White upper city, red underlayer, one open gate, and nothing beyond it
- [x] Pictures without a window (`--shot`), for checking changes automatically
- [ ] Frame rate measured on a real graphics card

## M1: Style lab · done

One scene and seven 3D styles you can switch between while standing in it: Basilica, Monolith, Engraving, Lattice, Ossuary, Refined Engraving, and Tenebrae, which is the one the game is played in. See [the design doc](DESIGN.md#art-direction--decided).

- [x] A style can replace shapes, materials, light and air
- [x] Shadows from a distant light, and glass that bends what is behind it
- [x] Seven styles, the same viewpoints, switching in place
- [x] Frame rate and GPU time in the title bar
- [x] A direction: **Tenebrae**, after Refined Engraving turned out to tire the eyes, and a palette of four colors that each mean something
- [x] Statues, arches, columns and paving that look cut from stone, after a first version that looked like clay
- [ ] Measured on a real graphics card

## M2: A body

- ~~Walking, falling, climbing and colliding, at any distance from the origin~~ Done
- ~~Hands you can see, in the same light as the city, with scars that can turn to gold~~ Done
- ~~A log with measurements that players can send~~ Done
- Measured on real graphics cards, and made fast enough on the slowest one we support
- ~~The lamp casts shadows~~ Done
- ~~First sound: breath, footsteps, the chord~~ Done. These are stand-ins, good enough to build with, and will be replaced
- ~~Settings: brightness, field of view, resolution, mouse, keys, volume~~ Done

**Done when** walking from the street down into the dark is frightening without any enemies.

## M3: The whole city · done

- [x] A plan of the entire cube, from large to small. Any point inside can be visited
- [x] All twelve gates and the outlines of the twelve foundations
- [x] Travel by cage between any two halls
- [x] Hiding what cannot be seen, on the GPU. It is switched off until a log from a real graphics card shows that it helps
- [x] Modular edits: break, seal, reroute, rebuild. Saving and loading them
- [x] A versioned generator

**Done when** you can travel from a gate to anywhere, change something, quit, and find it changed.

## M4: Power and entropy

- [x] Districts with disorder, and a reserve that only falls
- [x] Light, material and sound all follow a district's state. In the other styles only the sound does
- [x] An orb goes dark when its share of the reserve is spent
- [x] You add disorder just by being there, and more when you run, bleed or break things
- [x] The whole city simulated exactly, because perfect districts cost nothing
- [x] Sounds for the cage, and for what you change
- [ ] Tune how long it takes, after people have played it

Moved on: feeding a district from the reserve, and lighting a dark one again. They need something to do them with (M6).

**Done when** you can kill a district by living in it, and see it happen.

## M5: Angels and likeness

- Measurers and Menders, following disorder to its source
- Being mended: a first three steps of likeness, each a real trade, each another golden seam
- The slower way to heal, which leaves black scars
- The archangel: one appearance, which changes the city for good

**Done when** a tester hesitates before accepting help.

## M6: Jasper

The first foundation, complete from the street to its floor. Survival needs, a few hand-built landmarks, and a beginning and an end. This is the first version for strangers to play.

## Later

The other foundations, all twelve steps of likeness, the Choir, the endings.
