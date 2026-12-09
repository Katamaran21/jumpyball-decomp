#!/bin/sh
set -eu

root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
out=${1:-"$root/dist/web"}
target_dir=${CARGO_TARGET_DIR:-"$root/rust/target"}

CARGO_TARGET_DIR="$target_dir" cargo build --manifest-path "$root/rust/Cargo.toml" \
    --locked --release -p jumpyball-3d --lib --no-default-features --features web \
    --target wasm32-unknown-unknown
mkdir -p "$out"
cp "$root/web/index.html" "$root/web/game.js" "$root/web/style.css" \
    "$target_dir/wasm32-unknown-unknown/release/jumpyball_3d.wasm" \
    "$root/Sounds/sblam.wav" "$root/Sounds/smenu.wav" "$out/"
printf '%s\n' "Web build: $out"
