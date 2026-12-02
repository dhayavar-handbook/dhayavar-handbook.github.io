# Dhayavar Handbook

Unofficial fan site for Andor's Trail: a Rust/WASM single-page app (Leptos, client-side rendered)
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

Build the app (emits `crates/app/dist/index.html`) and project automation:

```sh
cd crates/app && trunk build --release
cargo xtask
```
