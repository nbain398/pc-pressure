# PC Pressure

A free, open-source GPU and CPU benchmark for Windows and the web.
No ads, no accounts, no tracking.

Scores are given in **PSI (Performance Strength Index)**: higher means a stronger PC.
It's a score, not a physical measurement; how it's calculated will be documented in full.

> **Status:** early development. The app currently opens a window and nothing else.
> See the [build plan](#build-plan) for what comes next.

## Ground rules

- **Nothing leaves your PC** unless you choose to share a result, and you see exactly what gets sent first.
- **Open scoring.** Raw numbers are always shown, and every formula is documented.
- **Safe to run.** One portable file. No installer, no admin rights, no changes to your system.
- **Built in public.** Every download is built by GitHub Actions from the code in this repository.

## Run it

- **Web:** open the project's GitHub Pages site in a recent version of Chrome or Edge (needs WebGPU).
- **Windows:** download `pc-pressure.exe` from the latest build and run it.

## Build from source

Requires [Rust](https://rustup.rs).

```sh
cargo run --release            # desktop
./scripts/build-web.sh         # web version, output in dist/
```

## Build plan

1. Project setup *(in progress)*
2. Startup screen and menu
3. GPU test
4. CPU tests and system info
5. Run history
6. Release 1.0
7. Share button
8. Comparison pages

## How it's made

Built with AI assistance (Claude), directed and tested by the maintainer.

## License

[MIT](LICENSE)
