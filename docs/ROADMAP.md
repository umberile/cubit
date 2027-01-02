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
- [x] Hiding what cannot be seen, on the GPU. It is switched off: on an RTX 4060 laptop it takes as long as it saves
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

Moved on: feeding a district from the reserve, and lighting a dark one again. They need something to do them with (M7).

**Done when** you can kill a district by living in it, and see it happen.

## M5: The loop · done

Needs, finds, two kinds of angels, likeness, something to fetch and two endings. It took the smallest useful part of M5 and M6 as they were planned before, so that there is a game to judge.

- [x] Warmth and food, and things to find only where the city fails
- [x] Measurers and Menders, following disorder to its source
- [x] Being mended: each time a trade, and another golden seam
- [x] Another way to heal, without gold
- [x] A fire to carry out, notes that lead to it, a way to win and a way to lose
- [ ] Tune all of it, after people have played it

**Done when** you can win or lose, and know why.

## M6: The archangel

One appearance, built by hand, which changes the city for good.

**Done when** nobody who met it wants to meet it again, and everybody tells somebody about it.

## M7: Jasper

The first foundation, complete from the street to its floor. A few hand-built landmarks, a reason to stay longer, and feeding or relighting a district from the reserve. This is the first version for strangers to play.

## Later

The other foundations, all twelve steps of likeness, the Choir, the endings.
