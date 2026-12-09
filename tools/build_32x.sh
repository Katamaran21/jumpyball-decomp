#!/bin/sh
set -eu

MARSDEV=${MARSDEV:-/opt/toolchains/mars}
MD=$MARSDEV/m68k-elf/bin/m68k-elf
SH=$MARSDEV/sh-elf/bin/sh-elf
OUT=${OUT:-build-32x}
PYTHON=${PYTHON:-python3}

if [ ! -x "$MD-as" ] || [ ! -x "$SH-gcc" ]; then
    echo 'Install the MarsDev m68k-elf and sh-elf toolchains (with SH-2 Newlib), or set MARSDEV.' >&2
    exit 1
fi

cd "$(dirname "$0")/.."
if [ ! -f "${MARS_MASTER_BIOS:-}" ]; then
    echo 'Set MARS_MASTER_BIOS to the 2 KiB 32X master SH-2 BIOS (sh2.boot.mrom).' >&2
    exit 1
fi
mkdir -p "$OUT"

"$PYTHON" tools/gen_embed.py --root . --audio-only --out "$OUT/jb_embed_data.c"
"$PYTHON" tools/gen_tables.py --out "$OUT/jb_tables_rom.c"
"$PYTHON" tools/gen_assets_rom.py --root . --out "$OUT/jb_assets_rom_data.c" \
    --backdrop-size 320 240

"$MD-as" -m68000 --register-prefix-optional mars/boot_68k.s -o "$OUT/boot_68k.o"
"$MD-objcopy" -O binary "$OUT/boot_68k.o" "$OUT/boot_68k.bin"
"$SH-as" --big --isa=sh2 mars/boot_sh2.s -o "$OUT/boot_sh2.o"

"$SH-gcc" -m2 -mb -O2 -Wall -Wextra -std=gnu99 -fomit-frame-pointer \
    -ffunction-sections -fdata-sections -fno-strict-aliasing \
    -DJB_BACKEND_32X -DJB_EMBED -DJB_TABLES_ROM -DJB_ASSETS_ROM -I. \
    -nostartfiles -T mars/sh2.ld -Wl,--gc-sections,-Map,"$OUT/jumpyball.map" \
    -o "$OUT/jumpyball.elf" "$OUT/boot_sh2.o" \
    jb_appassets.c jb_assets.c jb_audio.c jb_ball.c jb_bmp.c jb_gfx.c \
    jb_gfx_tile.c jb_keyconfig.c jb_level.c jb_main.c jb_menu.c jb_player.c \
    jb_mod.c jb_mod_effects.c \
    jb_stage.c jb_text.c jb_track.c jb_trackrow_forest.c jb_trackrow_grass.c \
    jb_trackrow_ice_alt.c jb_trackrow_sky.c jb_trackrow_tiled.c \
    mars/jb_platform_32x.c mars/jb_audio_32x.c mars/syscalls.c jb_embed.c jb_assets_rom.c \
    "$OUT/jb_embed_data.c" "$OUT/jb_tables_rom.c" "$OUT/jb_assets_rom_data.c" \
    -Wl,--start-group -lc -lm -lgcc -Wl,--end-group

"$SH-objcopy" -O binary "$OUT/jumpyball.elf" "$OUT/jumpyball-sh2.bin"
"$SH-nm" -n "$OUT/jumpyball.elf" > "$OUT/jumpyball-symbols.txt"
"$PYTHON" tools/pack_32x.py --master-bios "$MARS_MASTER_BIOS" \
    "$OUT/boot_68k.bin" "$OUT/jumpyball-sh2.bin" \
    "$OUT/jumpyball-symbols.txt" "$OUT/jumpyball.32x"

echo "BUILD OK: $OUT/jumpyball.32x"
