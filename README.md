# Dhayavar Handbook

[Dhayavar Handbook](https://dhayavar-handbook.github.io/) is an unofficial fan site for Andor's Trail: a Rust/WASM single-page app (Leptos, client-side rendered)
backed by a build-time Rust data pipeline. Contact: t7vjbfsa@anonaddy.com

Workspace layout: `crates/{model,data-build,game-logic,app}` and `xtask/`
(packages `dhayavar-model`, `dhayavar-data-build`, `dhayavar-game-logic`, `dhayavar-app`, `xtask`).

## Pinned tool versions

| Tool | Version |
| --- | --- |
| Rust toolchain | stable (1.97.1 when scaffolded), target `wasm32-unknown-unknown` |
| Leptos (feature `csr`) | `=0.8.23` |
| wasm-bindgen / wasm-bindgen-test | `0.2.130` / `=0.3.80` |
| wasm-bindgen-cli (provides `wasm-bindgen-test-runner`) | `0.2.130` (must equal the `wasm-bindgen` crate version in `Cargo.lock`) |
| Trunk | `0.22.2` |
| wasm-opt (binaryen) | `version_133`, pinned in `crates/app/Trunk.toml`; Trunk downloads it, except on Windows ARM64 (see Setup) |
| Browser tests | Microsoft Edge 158.0.4370.45 + msedgedriver 158.0.4370.45 (arm64) |

## Setup (Windows ARM64)

```sh
rustup target add wasm32-unknown-unknown
# `ring` (the default TLS backend) needs clang on aarch64-pc-windows-msvc, so use native-tls (schannel):
cargo install --locked trunk --version 0.22.2 --no-default-features --features native-tls
cargo install --locked wasm-bindgen-cli --version 0.2.130 --no-default-features --features native-tls
```

Trunk cannot download wasm-opt on Windows ARM64 (404), so fetch `binaryen-version_133-arm64-windows.tar.gz` from
https://github.com/WebAssembly/binaryen/releases/tag/version_133, extract it and put its `bin` directory on `PATH`.

Download `msedgedriver.exe` whose version matches your installed Edge
(`https://msedgedriver.microsoft.com/<edge-version>/edgedriver_arm64.zip`; use `edgedriver_win64.zip` on x64)
and point `MSEDGEDRIVER` at it. On Linux/CI use `CHROMEDRIVER` for Chrome instead.

## Commands

Native tests (all crates):

```sh
cargo test --workspace
```

Browser tests (`wasm-bindgen-test`, headless Edge; the runner is configured in `.cargo/config.toml`):

```sh
# bash
MSEDGEDRIVER="C:/path/to/msedgedriver.exe" cargo test -p dhayavar-app --target wasm32-unknown-unknown
# PowerShell
$env:MSEDGEDRIVER = "C:\path\to\msedgedriver.exe"; cargo test -p dhayavar-app --target wasm32-unknown-unknown
```

Build the app alone (emits `crates/app/dist/index.html`):

```sh
cd crates/app && trunk build --release
```

## Building the site (`cargo xtask`)

```sh
cargo xtask data  --fetch                # site data (blobs, search, icon atlas) -> dist/data (emptied first)
cargo xtask maps  --game-dir <checkout>  # map images + previews + maps.json -> dist/maps
cargo xtask site  --fetch                # data + maps + `trunk build --release`, then a size report
cargo xtask serve [--fetch]              # `trunk serve` for crates/app (data + maps first if a game source is given)
```

- Game source: `--game-dir <path>` (a checkout holding `AndorsTrail/res` or `res`; `DHAYAVAR_GAME_DIR` works too)
  or `--fetch`, which resolves `--game-ref <branch|tag|commit>` (default `master`) to a commit, prints it, downloads
  that commit into `.cache/game/<commit>` once and records it as `game_commit` in `dist/data/manifest.json` and
  `dist/maps/maps.json`. When that commit is a tagged release, its version (`0.8.19`) is recorded as `game_version`
  in `manifest.json` and shown in the footer and on the credits page. `GITHUB_TOKEN`, when set, is sent to the GitHub API
  (rate limit). Beware that the game repo also has a branch named `v0.8.19`: `--game-ref v0.8.19` picks the branch,
  not the tag (use `refs/tags/v0.8.19`).
- Maps are cached in `.cache/maps` by the content of each map and of the tilesheets it draws from, so an unchanged
  map is copied, not drawn again; deleting `dist/` is cheap. Delete `.cache/maps` to force a full render.
- `cargo xtask` uses the `xtask` cargo profile (optimized native build; see `Cargo.toml`).
- The size report lists raw and transferred bytes per group and the first visit (app, core blob, atlas) against
  the 1 MB budget. Data warnings are printed as `warning:` lines; they do not fail the build.

## The app shell

`crates/app` renders the shell (nav, footer, spoiler gate, search palette, credits page); the one stylesheet is
`style/app.css`, linked from `crates/app/index.html`. At start-up the app fetches `/data/manifest.json` and the
core blob from `/data/` (absolute paths, so they work from any page URL).

`trunk serve` serves only what `trunk build` puts into `crates/app/dist`, which does not include `dist/data`
(task 24 wires the real site layout). Until then the shell shows a "game data could not be loaded" banner under
`trunk serve`; to see it with real data, serve `crates/app/dist` and the repository's `dist/` from one static server
with a fallback to `index.html` for unknown paths.
