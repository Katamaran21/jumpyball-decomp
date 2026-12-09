#!/bin/sh
set -eu

root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
N64_INST=${N64_INST:-/opt/libdragon}
out=${OUT:-"$root/build-n64"}
python=${PYTHON:-python3}

if [ ! -f "$N64_INST/include/n64.mk" ] || [ ! -x "$N64_INST/bin/n64tool" ]; then
    echo 'Install libdragon and its host tools or set N64_INST.' >&2
    exit 1
fi

mkdir -p "$out"
"$python" "$root/tools/gen_embed.py" --root "$root" --audio-only --out "$out/jb_embed_data.c"
"$python" "$root/tools/gen_assets_rom.py" --root "$root" --out "$out/jb_assets_rom_data.c"
"$python" "$root/tools/gen_tables.py" --out "$out/jb_tables_rom.c"

for rom in jumpyball-n64 jumpyball-3d-n64; do
    make -C "$out" -f "$root/n64/Makefile" -j"${JB_BUILD_JOBS:-4}" \
        SOURCE_DIR="$root" N64_INST="$N64_INST" ROM="$rom"
done
printf 'N64 ROMs: %s\n' "$out"
