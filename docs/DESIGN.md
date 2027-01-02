# cubit: design

*cubit* is a working title. The angel in Revelation 21 measures the city in cubits, and so does this engine.

Every section is marked so that ideas are not mistaken for decisions:

- **Decided**: agreed, and the engine relies on it.
- **Proposed**: my recommendation, open to change.
- **Open**: needs an answer before the milestone that uses it.

---

## 1. The game in a paragraph · Proposed

The universe has ended. One structure is left: a cube more than two thousand kilometres on a side, built so that nothing inside it would ever decay. It has kept that promise for longer than there were stars, by spending a reserve that cannot be refilled. Its twelve gates have never shut. You walk in through one of them: a ragged, ordinary human being, warm, shedding and unclassifiable. The city does not hate you. It has simply never had to spend this much on anyone.

## 2. Pillars · Proposed

Use these to settle arguments. A feature that serves none of them is cut.

1. **You are the leak.** Your body is the central mechanic. Warmth, breath and dirt cost the city something, and you can watch the bill.
2. **Perfection is the threat.** The bright places are dangerous because they are flawless. The dark ones are dangerous because nobody is paying for them.
3. **Scale you can feel.** What you can see, you can reach. Distance is real, and nothing is a painted backdrop.
4. **Mercy with a cost.** The angels are sincere. Every kindness they do you makes you less yourself.

## 3. The city

### Measurements · Decided

| | Revelation | In the engine |
|---|---|---|
| Edge of the cube | 12,000 stadia | 2,220 km |
| One stadion | 400 cubits | 185 m, one grid cell |
| One cubit | | 0.4625 m |
| Gates | 12, never shut | three in each side wall |
| Foundations | 12, each a gemstone | the lowest 144 stadia |

There is **one city**, the same for every player, generated from a fixed seed. Landmarks will be built by hand and set into it. Players can compare notes, and a secret found by one person exists for everyone.

### The plan · Decided, built

`crates/world/src/city.rs` answers what is at any place in the cube, from that place alone.

- **Four wedges**, one behind each side wall, meeting at the centre. Each is the eastern one turned.
- **156 storeys** in each, 14 km apart. Everything a storey does happens around its street.
- **Halls** run inward on every storey, 93 side by side. Halls -33, 0 and 33 of the lowest storey begin at a gate. That makes twelve. Smaller streets cross them and lead to the next hall, 22 km away.
- **A hall changes every 9 km.** Its vault can come down low, its walls can step back into a court with four giants, or the ground can fall away on both sides of the street. Here and there a pair of giants is not as it should be.
- **Higher is barer.** At the street everyone is there, carved in ranks. At the top there is hardly a figure left, and the architecture goes on without them.
- **The open centre.** The middle halls end at an edge. Beyond it there is nothing but light, and the front of the city behind you. Every other hall ends at a wall, where the light seemed to be.
- **Below the lowest storey** lie the twelve foundations, each a gallery under every hall, with its own height and width, joined by pits. For now they are outlines: the same dark masonry in twelve proportions.

*The case against:* 58,032 halls come from one pattern with a handful of variations. The plan gives rhythm and not meaning. Hand-built places, and the state of each district (M4), have to bring that.

### Getting about · Decided, first version built

The city is too large to cross on foot: at a run, from a gate to the centre takes a day and a half. In every hall, on every storey and in every foundation, iron cages hang from their gallows, a few kilometres apart. There are 15 million of them. You step up to one, choose where to go on a printed sheet, and fall asleep.

- **You sleep as long as the way is far**, from two seconds to about twelve, and until everything there is loaded. You wake facing the light.
- **The last cage you used is home.** Whoever falls out of the city wakes up there.
- Only places that exist can be chosen. The sheet says in plain words where that is, and how far.

A ride is paid for by the orb over the hall you leave, and the city goes on while you sleep: a minute for a short way, up to an hour for a long one.

*The case against:* going anywhere at once makes a vast place small. Someone should also notice that a cage moved. So far nobody does, but a cage will not take fire to a gate.

### Three layers · Proposed

- **The Upper City.** White stone, gold and stillness. There is no sun and no night: light comes from the centre of the city, so the way inward is always brighter and the way out is always darker. That makes the light itself a compass.
- **The Street.** Pure gold, like transparent glass. It is a floor for those who belong and a lid for everyone else. It is drawn as bare pale stone with gold only in its rims, so that gold stays rare.
- **The Foundations.** Everything below the street that is no longer worth powering. Red jasper, rot, dead mains and cables. This is where you can live, because nothing here is watching closely.

### The twelve foundations as deep biomes · Proposed

In Revelation's order, from the top down. Each is about 2.2 km thick, and each stone does a job that has started to fail.

| # | Stone | What it did | What it is like now |
|---|---|---|---|
| 1 | Jasper | Carried weight | Red caverns, slow collapse, crystal growing back through the machinery |
| 2 | Sapphire | Remembered | Archives that replay the past in light |
| 3 | Chalcedony | Moved air | Endless wind through banded halls |
| 4 | Emerald | Grew things | The last garden, and it is not doing well |
| 5 | Sardonyx | Sorted | Conveyors and layers, still sorting |
| 6 | Carnelian | Made bodies | Where citizens were finished |
| 7 | Chrysolite | Caught light | Blinding mirrored shafts |
| 8 | Beryl | Held water | A drowned layer |
| 9 | Topaz | Kept heat | The only warm place, and so a crowded one |
| 10 | Chrysoprase | Dissolved waste | Where unclean things were sent |
| 11 | Jacinth | Kept time | Seconds have different lengths here |
| 12 | Amethyst | Holds the reserve | The bottom of everything |

The first release should fully build **one** foundation (jasper) and hint at the rest.

## 4. Playing it

### The loop · First version built

1. **Survive below.** Warmth, water and food, found in places that are failing.
2. **Climb.** The upper city holds what you need: power cells, medicine, keys, answers.
3. **Leave a trail.** Everything you touch is disturbed, and the disturbance spreads.
4. **Choose.** Clean up after yourself, let a district fail, or feed it from the reserve.
5. **Get out before you are corrected.**

*Built:* you start with about ten minutes of warmth and food. Grey caps, warm cells and linen lie in districts that fail, in the dark, and on the floor of jasper, and nowhere else. A district that was lost before you came lies 20 stadia in. Three notes lead from the gate to there, and down to a fire under the street. Three strips of linen wrap a brand, and whoever carries the fire out through a gate has won. Cages will not take it closer than 8 stadia, and Menders come for it, so the last stretch is a run.

There is one thing to want, and it is small: one fire, in a city that could light a sky. What to do with the reserve comes later. The numbers are first guesses. A test plays the last run again and again: who steps aside half a second after the chime gets through, and who never does is caught.

### Power and entropy · Built

A **district** is a stretch of one hall, eight cells or about 1.5 km long. Each has its **disorder**: how far it has slipped from perfect, from 0 to 1.

The city pushes disorder back down, and every bit of that is paid for by the nearest **orb** in the same hall. What an orb has spent never comes back, so the **reserve** is exactly what all orbs still hold, and it only falls.

- **Living somewhere makes disorder faster than the city can mend it.** Walk about in a perfect district for a quarter of an hour and it is lost.
- **Go away in time and it heals.** In twenty minutes it looks untouched. The orb stays poorer.
- **At full disorder it goes dark for good**, one light after the other. Nothing in the game lights it again yet.
- **A dark district leaks into the two beside it.** As long as an orb pays, they hold, and it costs a little for ever. So every loss is also a debt.
- **An orb that is empty pays for nobody.** Ten minutes later everything it paid for is dark, and the next orb has to hold the line.

The numbers are at the top of `power.rs`. They are guesses until people have played with them.

*The case against:* a quarter of an hour may be too generous to be felt in one sitting, or a punishment for anyone who likes to stand and look. Standing still counts half for that reason.

| State | What you see | What it means |
|---|---|---|
| Kept | White, silent, symmetrical | No shelter, no food, every trace shows |
| Strained | Hairline cracks with a little crimson in them, a chord that is slightly out of tune | Doors hesitate and angels hurry |
| Failing | Stains, wide cracks that burn, lights that go out one by one | Things to eat, places to hide, things that fall |
| Dark | Black cracks, and your lamp. Light only from next door | No angels, and no help |

The middle column is built, in style 7. The right one is still to come, apart from what angels and finds already do.

The important consequence is that **decay is where life is**. A perfect district has nothing in it for you.

There are about 22 million districts, and nearly all of them are perfect. Perfect costs nothing and needs no memory. Only those that something happened to are simulated, near or far, so nothing has to be estimated and the reserve is always exact.

*Still to do:* feeding a district from the reserve on purpose, and lighting a dark one again. Both are decisions, and need somebody to take them from.

### You are a leak · Begun

*Built:* walking, running, climbing and open wounds make more disorder, and standing still makes less. Gold in your wounds makes less too: the more you are like them, the less you disturb. Under the street it counts for less than half. Breaking a statue or walling up a gatehouse disturbs a district at once, and putting it right takes back only half of that.

There is no meter for how much you disturb. You add disorder to the district you stand in: more when you are warm, bleeding, running or carrying something rotten, and less when you are cold, washed and still. Angels follow disorder uphill to its source. Hiding means not being the untidiest thing in the room, which makes a filthy room the best place to hide.

### Angels · Measurers and Menders built

Maintenance intelligences. They speak gently and never lie. One mind stands above them, and is described below.

- **Measurers** find you. They hold a gold rod to things and record how far off they are.
  *Built:* one comes after about four minutes of walking through clean streets, sooner if you run or break things. It looks like one of the statues. It sees what moves, what is lit and what does not belong, and needs a while to be sure. Standing still without a lamp, or being somewhere filthy, makes you a part of the city. A line at the top of the screen shows how sure it is, because in first person you cannot see yourself as it does.
- **Menders** fix you.
  *Built:* rings within rings, six wings and a light. It follows, gathers itself with a chime, and rushes. From a quarter of a second before that it cannot turn. It gives up when it has lost you for a few seconds, or longer if you carry fire.
- **Keepers** stand at the gates. They have not moved for a very long time.
- **The Choir** decides what the reserve is spent on. It is asking itself whether you are worth it.

Violence is possible but self-defeating, because a broken angel is a large, bright spill of disorder and more will come.

### The archangel · Decided, details proposed

The main mind of the city is a figure like Michael. You meet it rarely. It is terrifying, and the world is different afterwards.

*Proposed:*

- **It has no routine.** It does not patrol, and it cannot be farmed or fought. It comes for reasons that belong to the whole city: a district lost, the reserve touched, a gate threatened, or you at a turning point.
- **Every appearance changes the city for good.** A district sealed, a foundation relit, a hall unmade. The change is saved like any other, and other players will have different ones.
- **It may break the rules of the picture.** It alone can flood a whole district with gold, or take every shadow out of it. You know what has arrived before you see it.
- **It does not hate you.** Like the other angels it is sincere, which is what makes it frightening.
- A handful of appearances in a whole playthrough, each built by hand.

*Open:* its name, and whether the Choir advises it or is part of it.

### Healing makes you like them · First version built

You cannot die here, because death is untidy. If you fall over from cold or hunger, they find you. A hard landing leaves a black scar.

Each repair raises your **likeness**, from 0 to 12. Each step gives something and takes something, permanently, and shows on your body as [gold](#golden-seams--proposed):

- You stop feeling cold, and you stop leaving footprints.
- Doors begin to open for you, and moss dies where you walk.
- You no longer need to eat, and you can no longer taste.
- You can read their writing, and you lose the colour red. The underlayer becomes nearly invisible to you.

*Built:* a repair closes every open wound with gold, makes you warm and full, and raises likeness by one, and by one more for each wound up to three. So about six to ten of them are the end. You feel the cold less and disturb less. You also run a little slower each time, food gives you less, and from the fourth step on the color red goes, until fire is only pale. The abilities above are still to come.

At 12 you are a citizen: perfect, content, and no longer a player. That is the losing state, and it is presented as a happy ending.

There is another way. Linen binds a wound, and it closes without gold and without likeness. *Built.*

### Endings · Proposed

- **Seal it.** Shut the gates that never shut. The city lasts almost forever, unchanging, with nobody in it who would mind.
- **Spend it.** Put the whole reserve into one new beginning. The city goes dark, and something else starts.
- **Be mended.** Reach 12.
- **Walk out.** The gate is open. It always was.

*Built:* being mended to the end, and walking out with the fire. After either, somebody new walks into the city as you left it, with what you broke and what you darkened. So losing costs a person and not the world.

---

## 5. Look and sound

### Art direction · Decided

The style is **Tenebrae**, after the service that puts out its candles one by one. It is a mix of two earlier ones: the scale, the silence and the single hard light of Monolith, and the arches and gold of Basilica.

Before this the game looked like an antique engraving, in the style Refined Engraving. It was beautiful in a picture and hard on the eyes after a while of playing: every surface was lines, so nowhere on the screen was quiet. That is the lesson to keep.

- **The eye gets somewhere to rest.** Most of every picture is plain stone or plain dark. Detail is where something matters: a figure, a door, a machine.
- **One thing at a time.** Each bay of wall is three cells of arch and one of bare mass, at three sizes one above the other.
- **One light.** It falls from above and far away. You arrive in shade and walk towards brightness, and masses under the vault throw bands of shadow across the street.
- **No glare.** Sunlit stone stays below white, so that a bright hall can be looked at for an hour.
- **Below is dark, and readable.** The lamp matters there, but shapes can be told apart without it.
- **Figures are the main ornament.** They are cut from one block with their wings: some pray, some weep, and some wear a veil over the face.
- **Stone is cut, never poured.** Walls are laid in courses, arches are built of wedges, edges carry mouldings, and every surface shows the tool that made it. Without that the city looked like a model in clay. Large walls stay calm all the same: joints are thin, and fade out with distance.

*Still to do:* a way to mark what you can use or should fear, without lines.

### The orbs · Built

Spheres hang in the halls, held by nothing. One is behind every gate, they are rare after that, and one was left outside, where it fills the gate for anyone who looks back.

They are what the city has left. Each holds a share of the reserve and pays for the part of the hall around it. The line of light around it is that share: it grows thinner and turns from gold to crimson as it is spent, and then it goes out. So the one number the game is about can be seen from the street, with no meter.

### The palette · Decided

Four colors, and each one means something. Nothing is colored because it looks nice there.

| | Means | Where it is |
|---|---|---|
| **Pale stone** | Creation, purity and physical existence | Everything that is. The more perfect a place, the barer the stone |
| **Black** | Shadow and the unknowable | Darkness, open wounds, and the void outside the gate |
| **Gold** | Divine authority, salvation and angelic intervention | Halos, the ring over the gate, a line on every third arch, the line around an orb |
| **Crimson** | Machinery, expenditure and mortality | The jasper and the mains below. *Proposed:* a dead machine is black, and one that is being paid for shows crimson |

What follows from it:

- Gold never marks loot, goals or buttons, and crimson is never decoration. Menus and signs obey the same table.
- No other color enters the city without a reason as strong as these four. The gemstone foundations will each need an answer to this.
- Gold on your hands is a little brighter than the light on it, and so is the line around an orb.
- Gold stays rare. If a place has a lot of it, something has happened there.

### Golden seams · Built

When an angel mends you, the wound closes as a fine seam of gold. A black scar you already had can turn to gold too. Every repair adds more, so you read your likeness on your own hands, and the city's offer of salvation needs no dialogue and no meter.

- Wounds you treat yourself stay black. They are ugly, and they are yours.
- Crimson is what you bleed. At the step where you lose the color red, you can no longer see that you are mortal.
- At 12 there is no black left on you, only gold.
- **You can try it.** `G` mends you and `H` holds up your hands. There are six wounds, and the gold runs along each one from end to end.
- The seams must be beautiful. If they look like a disease, nobody will be tempted.

### The style lab

Six styles came first, and stay on keys 1 to 6 for comparison. Tenebrae is on 7. They share the floor plan and the viewpoints. [STYLES.md](STYLES.md) explains how one is built.

![Six styles seen from the same places](images/styles.jpg)

| Style | Shapes | Materials | Light |
|---|---|---|---|
| **Basilica** | Arches, piers, ornament at every scale | White stone, polished gold | Soft light from the centre, haze |
| **Monolith** | Sheer masses, no ornament, impossible overhangs, two spheres held by nothing | One matte material | One hard light, shafts, true black shadow |
| **Engraving** | Heavy masonry in deep relief, ranks of angels, prison machinery below | Ink and paper: hatching that follows the surface, after Doré | Light is where the lines stop |
| **Lattice** | Faceted crystal, everything built from prisms. Each region has its own foundation gem | Translucent, refracting, lit from within | The structure is the lamp |
| **Ossuary** | Grown and not built: ribs, sockets, stretched skin, no straight lines | Pearl, wax, bone, wet jasper | Dim, close, light passing through thin walls |
| **Refined Engraving** | Engraving's | Ink lines on parchment, open on paths and far away, with gold for what is sacred | Engraving's |
| **Tenebrae** | Sheer walls with great round arches, carved figures, orbs, Engraving's prison below | Pale stone, black, a little gold and crimson | One hard light, long shade, warm haze far away |

The original Engraving tired the eye over hours and flickered in motion. A first answer moved the tones from lines to ink wash. It was calm, and no longer an engraving, so it was dropped.

### Sound · Proposed, first version built

The upper city should be nearly silent, with one very low chord that gets purer as a district gets more perfect. Your own breathing is the loudest thing there. The underlayer drips, ticks and groans.

These sounds are stand-ins for the internal version. Whoever replaces them needs to change only `crates/sound`: the game tells it where you are and how you are (`Scene`), and what just happened (`Cue`), and nothing else. Keep those two, and recordings or a better synthesizer fit in their place.

For now there are no recordings. `crates/sound` calculates every sample while it plays, so a sound can follow the city's state as closely as the light does.

| You hear | It follows |
|---|---|
| Breath | How hard you have been working. It shakes in the dark, and stops for a moment when you break |
| Footsteps, hand holds | The same count of steps as your hands and lamp. Below, the floor rings back |
| The chord | In tune near the centre, out of tune at the gate. Going down it loses its high notes, and two wrong ones join it |
| Below | Drips, cooling metal, a slow hum, something heavy giving way. Three knocks, far off and seldom |
| One more step | Sometimes, when you stop in the dark |
| A break | You hear it through your own bones, then your heart, then a gasp |
| Gold | Eight notes of the city's own chord, climbing. Being mended has to sound better than being whole |

---

## 6. Engine

### Decided

| Question | Choice | Why | The case against |
|---|---|---|---|
| Platform | Windows | Your decision | Rules out Steam Deck and Mac for now |
| Hardware floor | GTX 1660 / RX 5600 class | Your decision | No ray tracing to lean on for gems and gold |
| Players | One | Your decision. It suits the premise and simplifies everything | Co-op would be very hard to add later |
| World changes | State, plus modular edits | Your decision | Players cannot dig through walls |
| City | One fixed seed | Your decision | Less replay value |
| Language | Rust | The engine is mostly concurrent streaming over shared data, where Rust rules out whole classes of crash | C++ has more graphics sample code and more people who know it |
| Graphics API | Vulkan 1.3 | Explicit control. The same renderer also runs without a GPU on a build machine, so every change can be checked from a picture | Direct3D 12 has better tools on Windows |
| Shaders | GLSL, compiled into the program at build time | Nothing extra to install | Slang and HLSL are nicer for large shader sets |

Libraries in use: `ash` (Vulkan bindings), `gpu-allocator` (memory), `winit` (window and input), `glam` (maths), `png`, and `glslang` (shader compiler, build only).

### Scale

A 32-bit float can only place things to within about 12 cm at the edge of the city, which would make everything shake. So:

- World positions are 64-bit. Generation and rendering work in 32-bit **relative to a nearby origin**. The camera is subtracted exactly once, in `Renderer::prepare`.
- Depth is stored reversed with no far limit, so a doorknob and a wall 12 km away both sort correctly.
- A test checks that a one-millimetre step survives at the far corner of the city.

### Generation

- The city is built from a few **shapes** placed as instances. Each piece is 36 bytes on the GPU.
- Detail comes in three **tiers** that only ever add to each other. Distant views use the first tier, so there is no separate simplification step.
- Most shapes are calculated when the game starts. Mouldings, plinths, balusters and arches are made as a mason makes them, by drawing a template along a line, around a corner, an axis or an arch (`masonry.rs`).
- Statues are **carved while the game is built** (`crates/render/carve`). A figure is described as a distance field, covered with triangles in a way that keeps sharp creases, and then simplified to three versions. Each statue picks its version by how large it looks. How deep in a fold a place lies, and whether it is an edge, is worked out at the same time, so the shader can darken the one and wear down the other.
- Generation uses integer hashing and basic arithmetic only. Functions such as `sin` give slightly different answers on different machines, and everyone must get the same city. A test fingerprints the result.

- The plan works from large to small: wedge, storey, hall, reach, cell. Any place can be generated without its surroundings.
- The engine never turns anything. It lays the four wedges side by side, 3,000 km apart, so that inward is west in all of them and light, shaders and styles only know one direction. `truth` gives the real place, for distances and for telling people.
- Only the storey you are on is loaded. The light falls from so high that the ones above would block it.

### Streaming

Worker threads generate the nearest missing chunks first. Uploads to the GPU are capped per frame, so arriving at a new place cannot cause a hitch. New detail grows out of the surface it belongs to, and so does not pop in.

### Hiding what cannot be seen

Most of the city in view stands behind a wall. Just before the city is drawn, its large blocks are drawn as depth only and made into a pyramid of depths. A compute shader then leaves out every piece that is wholly behind them, outside the view, or shrunk away (`cull.rs`). It looks at nothing but the picture being drawn and keeps the order of drawing, so the result is the same to the last bit, and tests check that.

On arrival it leaves 1.5 of 4.6 million triangles, and adds 0.2 million for the walls. On an RTX 4060 laptop a frame takes 9.45 ms without it and 9.46 ms with it, so it is off (F10). That may change on a slower card, or when more is going on: the measuring tour looks at every place twice, without and with it.

What falls into the lamp's map and the two nearest shadow maps is chosen piece by piece too, on the processor, and always. For the lamp that leaves 0.09 of 0.77 million triangles. It costs a copy of every loaded piece in main memory, 40 bytes each.

### Changes and saves · Decided, built

- **Parts.** Some things in the city can be changed: statues, drawbridges and gatehouses so far. Each is a named part of its cell, and a change belongs to that name and not to the *n*-th piece. Shapes can be drawn anew without breaking a save.
- **The generator takes the changes as an input.** The same style, place and changes give the same pieces. Everything a changed part does uses random numbers of its own, so nothing beside it moves.
- **At once.** A change is checked against your body and then applied in the same frame, for your feet and for the picture. It is refused if you stand on the thing, hold on to it or are in its way.
- **The save** is `city.txt`, plain text with one line for each change. A line that cannot be read costs only itself. So is every district and every orb that is not as it was made. A program from before there were any says that the file is newer and leaves it alone.
- **Nothing is ever lost.** A file that cannot be read, or is from a newer version, is never written over. A file is copied before it is replaced by one that holds less. Writing goes to a second file, which then takes the place of the first.
- **No two faces share a place.** Large pieces of neighbouring cells overlap so that no light leaks between them, and where they do, `settle` in `tenebrae.rs` keeps their faces at least half a centimetre apart. Otherwise the graphics card picks another one in every pixel, and they flicker. `clash.rs` in `crates/render` looks for it in everything from a gate to 40 stadia inward.
- **The generator has a version**, `GENERATOR` in `edits.rs`. Tests fingerprint the city. When parts move or disappear the version goes up, and a save from before keeps every change whose part still exists.

### Light

The city has no sun. Its light falls from the centre, as one distant light with real shadows. The city does not move, so its shadow maps are kept between frames (`shadows.rs`). Angels do, and cast a shadow only in the light of the lamp. The renderer works out how light a surface is, and the last pass turns that into the width of its lines.

- *Now*: the distant light and its shadows, ambient light, screen-space occlusion, haze, and the player's lamp, which casts shadows of its own. Its map is drawn anew in every frame, because the lamp is carried.
- *In the air*: sunlight in the haze is found in a pass of its own (`shafts.frag`), at half the resolution, where every pixel of a 4x4 block looks at other depths, and then averaged over the block. A pattern that stays on the screen while the city moves behind it makes solid stone seem to crawl.
- *Now, too*: every light belongs to a cell of a district, and goes out with it (`district.glsl`). A dark district gets a little light from its neighbours.
- *Small lights*: up to four without shadows (`Glow`), for flames, the lamps people left, and Menders.
- *Later*: a volume of light probes, so that light comes around corners; fog that responds to local lights; real refraction in gems. Ray tracing only as an option.

### Menu and writing

The menu is a slab of dark stone in front of the city, lettered like an inscription: Cinzel for titles, Marcellus for the rest, pale on black. Gold shows where you are and how far a slider is, and crimson is not used at all, because it means something. The city stays visible beside it, because the best way to judge brightness is to look at it. `page.rs` in `crates/render` draws writing, slabs and lines, and is meant for all later writing too.

What a key does is decided in `keys.rs` in `crates/game`, and everything that names a key on the screen asks there, so a changed key is never called by its old name. No two actions share one.

A resolution below 100% draws the whole picture smaller and stretches it. Writing is laid over it afterwards and stays sharp.

### Layout

```
crates/world    the city: measurements, generation, streaming decisions. No graphics.
crates/render   Vulkan. Knows about pieces and light, not about the game.
crates/sound    everything you hear, calculated as it plays. Knows nothing about the city.
crates/game     window, input, the player's body and hands, what they need, angels, the story and the log.
```

---

## 7. Risks

| Risk | What to do about it |
|---|---|
| **Vast but boring.** The usual failure of procedural worlds. | One foundation done well before a second. Landmarks by hand. Scale is a mood and needs events inside it. |
| **Custom engine swallows the game.** | Every milestone ends in something playable. No engine feature without a use in the current milestone. |
| **Blinding white hurts to look at.** | Exposure is a setting from the start. Kept districts get visual rest. Test with real people. |
| **Performance on the slowest card we support.** An RTX 4060 laptop draws 71 to 190 frames a second at 1600x900 on the measuring tour, but only 45 to 69 while somebody plays. A GTX 1660 is expected to reach about half of that, which is not enough. The city itself is the largest part, then occlusion, haze and glow. | Shadow maps are now kept until you move or turn away from them, and at most one is drawn again per frame. Players can send a log with measurements from a fixed tour (F12). Hiding what is behind walls is built, and saves nothing on that card. |
| **Losing abilities feels like punishment.** | Every step must be tempting. Prototype likeness early, with only three steps. |
| **Religious source material.** | Take it seriously. The city is sincere, never a joke about faith. |

## 8. Open questions

1. What is the archangel called, and what makes it come?
2. Are there other people, or signs that there were? The premise is lonelier without them.
3. How much does the game say in text? There are notes, and an ending of three paragraphs. More than that may be too much.
4. How long should one playthrough last?
5. Is there any combat, or only consequences? So far there is none.
