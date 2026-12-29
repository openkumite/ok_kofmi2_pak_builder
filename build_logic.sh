#!/bin/sh
# Also run from build.rs. Use a separate target directory to avoid the parent Cargo process's lock.
set -eu
cd "$(dirname "$0")"
rustup target add wasm32-wasip1 >/dev/null 2>&1 || true
export CARGO_TARGET_DIR="$PWD/target/logic"
# vector instructions: the fighters are skinned in WASM
flags=$(printf '%s\037%s' "--remap-path-prefix=$HOME=~" "-Ctarget-feature=+simd128")
CARGO_ENCODED_RUSTFLAGS="$flags" cargo build --locked --profile dist --target wasm32-wasip1 -p kofmi2_pak
built="$CARGO_TARGET_DIR/wasm32-wasip1/dist/kofmi2_pak.wasm"
mkdir -p logic
cmp -s "$built" logic/kofmi2.wasm || cp "$built" logic/kofmi2.wasm
