# cubit

A first-person game inside the last city: a cube 2,220 km on a side, still perfect after the end of the universe, and paying for it. You are the first dirty thing to walk in.

It runs on its own engine, written in Rust and Vulkan for this game alone.

![The street with an orb hanging over it, the gate with the dark outside, the prison under the street, and the orb that was left outside](docs/images/city.jpg)

**Status: very early.** You can go anywhere in the city, by foot, by falling, or asleep in an iron cage. You can break statues, let down drawbridges and wall up gatehouses, and find all of it as you left it when you come back. The city is bare stone in one hard light, with arch behind arch, and gold and crimson only where they mean something. That is style 7, and the game starts there. The styles that came before it are on keys 1 to 6.

Something burns under the street, and it does not belong there. **Carry it out through a gate.** You will be cold and hungry on the way, and a perfect street has nothing for you, so go where the city fails. If you are found, you are helped.

![Four scenes: a veiled angel with a golden rod in the white street, rings and six wings around a light in a dark one, a fire on red stone under the street, and a torch carried towards the gate](docs/images/angels.jpg)

**Wherever you stay falls apart.**

![The same street four times: as it was made, strained with thin crimson cracks, failing with half of its lights out, and dark](docs/images/power.jpg)

The city mends what you disturb, and pays for it from the orbs that hang in its halls. Stay in one place for a quarter of an hour and it goes dark for good. What an orb has spent never comes back.

![The same drawbridge twice: drawn up at the edge of the street, and let down, with a walled-up gatehouse behind it](docs/images/changes.jpg)

![Two hands held up in the street of the city. Some of their wounds are black and stitched, others have been closed with gold](docs/images/hands.jpg)

- [Design](docs/DESIGN.md): what the game is, and why the engine is built the way it is
- [Styles](docs/STYLES.md): how a style is put together
- [Roadmap](docs/ROADMAP.md): what comes next
- [Changes](CHANGELOG.md): what is new in each version

## Run it on Windows

You need a graphics card from about 2019 or later (GTX 1660, RX 5600 or better) with an up-to-date driver.

**Download:** open the [latest successful build](https://github.com/umberile/cubit/actions/workflows/build.yml?query=branch%3Amain+is%3Asuccess), then get `cubit-<version>-windows` under *Artifacts*. You have to be signed in to GitHub. Unzip it and run `cubit.exe`. The program is unsigned, so Windows may ask you to confirm.

**Or build it.** Install [Rust](https://rustup.rs) and the Visual Studio C++ build tools it asks for, then:

```
cargo run --release
```

The first build takes a few minutes. Part of that is carving the statues.

## Controls

These are the usual keys. Those for walking, hands, lamp, aiming, sound and flying can be changed in the menu, under *Keys*.

| | |
|---|---|
| Click | Start looking around |
| Esc | Menu and settings. The game stands still while it is open |
| W A S D | Walk |
| Shift | Run, or climb faster |
| Space | Jump. Hold it against a wall to climb |
| H | Look at your hands, at what you need and carry, and at what you are after |
| E | Use what is in front of you: take it, read it, or sleep in an iron cage on the way to somewhere else. There is a cage near every gate |
| Q | Eat a grey cap |
| X | Warm yourself with a warm cell |
| G | Bind a wound with linen. It closes without gold |
| F | Lamp |
| Hold the right mouse button | Aim. If what you aim at can be changed, it says how: B breaks, C walls up, R lets down, T rebuilds |
| M | Sound on / off. It is also silent while another window is in front |
| V | Leave your body and fly, or come back to it. In flight, Space and Ctrl go up and down, Shift is ten times faster and the mouse wheel changes the speed |
| 1 to 7 | Style: Basilica, Monolith, Engraving, Lattice, Ossuary, Refined Engraving, Tenebrae |
| F1 to F5 | Jump to a view: arrival, gate, nave, below, outside. All but the first are in mid-air, so you fly there |
| F11 | Full screen |
| F10 | Leave out what is hidden behind walls. The picture stays the same. It is off, because on the one card we have measured it takes as long as it saves |
| F12 | Measure how fast it runs, for about two minutes |

A fall of more than about seven meters breaks you. You wake up where you landed, with one more black scar. Hands, angels and everything there is to find are only in style 7, and hands also in style 6.

If you fall out of the city, you wake at the last cage you used.

In the menu, use the mouse, or the arrow keys and Enter. Your choices, keys included, are kept in `settings.txt` next to the program. Delete it to start over.

To change a key, choose its line under *Keys* and press the new one, which can also be a button of the mouse. If it already does something else, the two change places. Esc leaves it as it was. Keys are named as they are on an English keyboard: what counts is where a key is, and not what is printed on it. Esc, the numbers and the F keys always do the same.

If the game runs slowly, lower the resolution first.

The style, frame rate, GPU time, position, the state of the district and what is left in its orb are in the title bar. A new style takes a moment to load, and the old one stays until it is ready. If it has a wall or nothing at all where you stand, you wake at your last cage.

## Your save

What you changed, where you stand, your wounds and how the city's districts and orbs are doing are kept in `city.txt` next to the program, on their own. When you get a new version, copy `city.txt` and `settings.txt` into its folder and go on.

When your story is over, whichever way, somebody new walks in, and the city is as you left it.

*Begin again* in the menu puts the city back as it was made. The old save is kept as `city-copy-1.txt`, and the same happens to a save that was damaged or that comes from an older city. The program never deletes those copies. To return to one, close the game and rename it to `city.txt`.

## How to last

- The first lamp is a few steps inward from where you start. Read what lies there.
- You have about ten minutes of warmth and food when you arrive. Food, warm cells and linen lie where it is dark.
- A Measurer sees what moves and what is lit. A line at the top of the screen shows how sure it is. Stand still and put out your lamp, or go around a corner.
- A Mender chimes when it gathers itself, and then it cannot turn. Step aside. It gives up when it has lost sight of you for a few seconds.
- It is not the end when it has you. You are warm, fed and whole. You are also slower, food gives you less, and the color red begins to leave. After enough of that you are one of them.

## Telling us how it runs

The program writes `log.txt` next to itself: your graphics card and processor, the frame rate, how long each part of a picture takes, and anything that goes wrong. To get comparable numbers, press F12 and wait until it gives the controls back. Then close the game and send the file.

It holds no names, no folders and nothing else about your computer. It is plain text, so you can check. The log of the time before is kept as `log-previous.txt`.

## Working on it

`cubit --shot picture.png --style lattice --view below` draws a single picture without opening a window. `cubit --sound walk.wav` writes down what a walk into the dark sounds like. `cubit --to 1,40,12,308` starts in front of a cage somewhere else. `cubit --help` lists the rest.

```
cargo test --release
```

It also builds and runs on Linux, without sound, which is used for testing. Set `CUBIT_VALIDATE=1` to turn on Vulkan's validation layer if it is installed.

The city is generated, and it has to be identical for everyone. Tests fingerprint it, and say what to do if you changed the generator on purpose.

## License

The code is free software under the [GNU GPL, version 3](LICENSE). The letters are [Cinzel and Marcellus](LICENSE-FONTS.txt), both under the SIL Open Font License. The story, writing, pictures and audio are not: see [LICENSE-CONTENT.md](LICENSE-CONTENT.md).
