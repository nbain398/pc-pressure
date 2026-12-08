# PC Pressure

A free, open-source GPU and CPU benchmark for Windows and the web.
No ads, no accounts, no tracking.

Scores are given in **PSI (Performance Strength Index)**: higher means a stronger PC.
It's a score, not a physical measurement. [SCORING.md](SCORING.md) explains exactly how
each one is calculated.

> **Status:** early development. The GPU and CPU tests work, but scores aren't saved
> between runs yet, and the tests may still be tuned, so don't compare today's scores
> with future versions.

## Ground rules

- **Nothing leaves your PC** unless you choose to share a result, and you see exactly what gets sent first.
- **Open scoring.** Raw numbers are always shown, and every formula is documented.
- **Safe to run.** One portable file. No installer, no admin rights. The only file it writes is
  its settings, next to the exe.
- **Built in public.** Every download is built by GitHub Actions from the code in this repository.

## Run it

- **Web:** open the [web version](https://nbain398.github.io/pc-pressure/) in a recent version of
  Chrome or Edge (it needs WebGPU). The web version runs the GPU test and the single-core CPU test.
- **Windows:** download `pc-pressure.exe` from the latest build and run it. Windows warns about new
  apps that aren't code-signed: choose **More info → Run anyway**.

### What it tests

| Test | What runs | Score |
| --- | --- | --- |
| GPU | A 3D scene at 1920 × 1080: 25,600 animated pistons, 24 moving lights, ray-marched haze | GPU PSI, average fps, 1% low fps |
| CPU single-core | Sorting, physics and compression work on one thread | CPU PSI, work units per second |
| CPU multi-core | The same work on every thread at once (download version only) | CPU PSI, work units per second |

A Quick run takes about a minute; a Full run takes about three and gives steadier numbers.

### Controls

| | Keyboard | Controller | Mouse |
| --- | --- | --- | --- |
| Move | Arrow keys or WASD | D-pad or left stick | Hover |
| Select | Enter or Space | A | Click |
| Back / stop a test | Esc | B | |

## Build from source

Requires [Rust](https://rustup.rs). On Linux, controller support also needs `libudev-dev`.

```sh
cargo run --release                     # desktop
./scripts/build-web.sh                  # web version, output in dist/
cargo test                              # unit tests, including a check of every shader
cargo run --release --example snapshot  # renders every screen to snapshots/*.png
```

## Build plan

1. Project setup *(done)*
2. Startup screen and menu *(done)*
3. GPU test *(done; being tuned)*
4. CPU tests and system info *(done; being tuned)*
5. Run history
6. Release 1.0
7. Share button
8. Comparison pages

## Credits

- Font: [Exo 2](https://github.com/google/fonts/tree/main/ofl/exo2), under the SIL Open Font License
  ([assets/fonts/OFL.txt](assets/fonts/OFL.txt)).
- Built with AI assistance (Claude), directed and tested by the maintainer.

## License

[MIT](LICENSE)
