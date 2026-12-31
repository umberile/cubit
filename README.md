# cubit

A first-person game inside the last city: a cube 2,220 km on a side, still perfect after the end of the universe, and paying for it. You are the first dirty thing to walk in.

It runs on its own engine, written in Rust and Vulkan for this game alone.

![The nave behind the eastern gate, looking toward the centre of the city](docs/images/arrival.jpg)

| | |
|---|---|
| ![The gate, with nothing beyond it](docs/images/gate.jpg) | ![Under the street](docs/images/below.jpg) |

**Status: very early.** There is a window, a free camera and one slice of the city. There is no gameplay yet. The art style is a placeholder.

- [Design](docs/DESIGN.md): what the game is, and why the engine is built the way it is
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
| Click / Esc | Take / release the mouse |
| W A S D | Move |
| Space / Ctrl | Up / down |
| Shift | Ten times faster |
| Mouse wheel | Change speed |
| F | Lamp |
| 1 to 5 | Jump to a view: arrival, gate, nave, below, outside |
| F11 | Full screen |

Frame rate and position are in the title bar.

`cubit --shot picture.png --view below` draws a single picture without opening a window. `cubit --help` lists the rest.

## Working on it

```
cargo test --release
```

It also builds and runs on Linux, which is used for testing. Set `CUBIT_VALIDATE=1` to turn on Vulkan's validation layer if it is installed.

The city is generated, and it has to be identical for everyone. One test fingerprints it. If you change the generator on purpose, update the number in `crates/world/tests/city.rs`.

## License

The code is free software under the [GNU GPL, version 3](LICENSE). The story, writing, pictures and audio are not: see [LICENSE-CONTENT.md](LICENSE-CONTENT.md).
