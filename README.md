# cubit

A first-person game inside the last city: a cube 2,220 km on a side, still perfect after the end of the universe, and paying for it. You are the first dirty thing to walk in.

It runs on its own engine, written in Rust and Vulkan for this game alone.

![Six styles seen from the same places](docs/images/styles.jpg)

**Status: very early.** You can walk, climb and fall through one slice of the city, look at your hands, and hear yourself breathe. The game will look like an antique engraving: ink on parchment, with gold and crimson where they mean something. That is style 6, and it starts there. The five other styles it was chosen from are on keys 1 to 5. There is nothing to do there yet.

![Two engraved hands held up in the street of the city. One wound is half black ink and half gold](docs/images/hands.jpg)

- [Design](docs/DESIGN.md): what the game is, and why the engine is built the way it is
- [Styles](docs/STYLES.md): how a style is put together
- [Roadmap](docs/ROADMAP.md): what comes next

## Run it on Windows

You need a graphics card from about 2019 or later (GTX 1660, RX 5600 or better) with an up-to-date driver.

**Download:** open the [latest successful build](https://github.com/umberile/cubit/actions/workflows/build.yml?query=branch%3Amain+is%3Asuccess), then get `cubit-windows` under *Artifacts*. You have to be signed in to GitHub. Unzip it and run `cubit.exe`. The program is unsigned, so Windows may ask you to confirm.

**Or build it.** Install [Rust](https://rustup.rs) and the Visual Studio C++ build tools it asks for, then:

```
cargo run --release
```

The first build takes a few minutes.

## Controls

| | |
|---|---|
| Click | Start looking around |
| Esc | Menu and settings. The game stands still while it is open |
| W A S D | Walk |
| Shift | Run, or climb faster |
| Space | Jump. Hold it against a wall to climb |
| H | Look at your hands |
| G | Be mended: a black scar turns to gold. It stands in for an angel until there are angels |
| F | Lamp |
| M | Sound on / off. It is also silent while another window is in front |
| V | Leave your body and fly, or come back to it. In flight, Space and Ctrl go up and down, Shift is ten times faster and the mouse wheel changes the speed |
| 1 to 6 | Style: Basilica, Monolith, Engraving, Lattice, Ossuary, Refined Engraving |
| F1 to F5 | Jump to a view: arrival, gate, nave, below, outside. All but the first are in mid-air, so you fly there |
| F11 | Full screen |
| F12 | Measure how fast it runs, for about a minute |

A fall of more than about seven meters breaks you. You wake up where you landed, with one more black scar. Hands are drawn only in style 6.

In the menu, use the mouse, or the arrow keys and Enter. Your choices are kept in `settings.txt` next to the program. Delete it to start over. If the game runs slowly, lower the resolution first.

The style, frame rate, GPU time and position are in the title bar. A new style takes a moment to load, and the old one stays until it is ready.

## Telling us how it runs

The program writes `log.txt` next to itself: your graphics card and processor, the frame rate, how long each part of a picture takes, and anything that goes wrong. To get comparable numbers, press F12 and wait until it gives the controls back. Then close the game and send the file.

It holds no names, no folders and nothing else about your computer. It is plain text, so you can check. The log of the time before is kept as `log-previous.txt`.

## Working on it

`cubit --shot picture.png --style lattice --view below` draws a single picture without opening a window. `cubit --sound walk.wav` writes down what a walk into the dark sounds like. `cubit --help` lists the rest.

```
cargo test --release
```

It also builds and runs on Linux, without sound, which is used for testing. Set `CUBIT_VALIDATE=1` to turn on Vulkan's validation layer if it is installed.

The city is generated, and it has to be identical for everyone. One test fingerprints it. If you change the generator on purpose, update the number in `crates/world/tests/city.rs`.

## License

The code is free software under the [GNU GPL, version 3](LICENSE). The letters are the [Fell types](LICENSE-FONTS.txt), digitized by Igino Marini, under the SIL Open Font License. The story, writing, pictures and audio are not: see [LICENSE-CONTENT.md](LICENSE-CONTENT.md).
