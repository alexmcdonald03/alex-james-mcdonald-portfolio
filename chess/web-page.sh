#!/usr/bin/env bash
# Build brasswing.html: the app and engine in one file, no server needed.
# Needs: rustup target add wasm32-unknown-unknown
set -euo pipefail
cd "$(dirname "$0")"
# The default 1 MB WebAssembly stack is too small for a deep search.
RUSTFLAGS="-C link-arg=-zstack-size=8388608" \
    cargo build --release -q -p brasswing-wasm --target wasm32-unknown-unknown
cargo run --release -q -p brasswing-tools --bin page -- \
    target/wasm32-unknown-unknown/release/brasswing_wasm.wasm crates/web/static brasswing.html
