#!/bin/sh
set -eu

WONDERFUL_TOOLCHAIN=${WONDERFUL_TOOLCHAIN:-/opt/wonderful}
BLOCKSDS=${BLOCKSDS:-$WONDERFUL_TOOLCHAIN/thirdparty/blocksds/core}
CC=$WONDERFUL_TOOLCHAIN/toolchain/gcc-arm-none-eabi/bin/arm-none-eabi-gcc
if [ "${JB_NDS_3D:-0}" = 1 ]; then
    OUT=${OUT:-build-nds-3d}
    ROM=jumpyball-3d
    NATIVE_3D='-DJB_NATIVE_3D ports3d/jb_scene3d.c'
else
    OUT=${OUT:-build-nds}
    ROM=jumpyball
    NATIVE_3D=
fi
PYTHON=${PYTHON:-python3}
export BLOCKSDS

if [ ! -x "$CC" ] || [ ! -f "$BLOCKSDS/sys/crts/ds_arm9.specs" ]; then
    echo 'Install BlocksDS (blocksds-toolchain) or set WONDERFUL_TOOLCHAIN and BLOCKSDS.' >&2
    exit 1
fi

cd "$(dirname "$0")/.."
mkdir -p "$OUT"

"$PYTHON" tools/gen_embed.py --root . --out "$OUT/jb_embed_data.c"
"$PYTHON" tools/gen_tables.py --out "$OUT/jb_tables_rom.c"
"$PYTHON" tools/gen_assets_rom.py --root . --out "$OUT/jb_assets_rom_data.c" \
    --half 247,248,249,250,251,253,254,308,204

for module in mainmenu music1 music2; do
    cp "Musics/$module.tkm" "$OUT/$module.mod"
done
"$BLOCKSDS/tools/mmutil/mmutil" "$OUT/mainmenu.mod" "$OUT/music1.mod" "$OUT/music2.mod" \
    Sounds/sblam.wav Sounds/smenu.wav -d -o"$OUT/soundbank.bin" -h"$OUT/soundbank.h"
"$BLOCKSDS/tools/bin2c/bin2c" "$OUT/soundbank.bin" "$OUT"

"$CC" -marm -mcpu=arm946e-s+nofp -O2 -Wall -Wextra \
    -ffunction-sections -fdata-sections -fno-strict-aliasing \
    -DJB_BACKEND_NDS -DJB_EMBED -DJB_TABLES_ROM -DJB_ASSETS_ROM -DJB_MENU_HALF \
    -I. -I"$OUT" -I"$BLOCKSDS/libs/libnds/include" -I"$BLOCKSDS/libs/maxmod/include" \
    -o "$OUT/$ROM.elf" $NATIVE_3D \
    jb_appassets.c jb_assets.c jb_audio.c jb_ball.c jb_bmp.c jb_gfx.c \
    jb_gfx_tile.c jb_keyconfig.c jb_level.c jb_main.c jb_menu.c jb_player.c \
    jb_stage.c jb_text.c jb_track.c jb_trackrow_forest.c jb_trackrow_grass.c \
    jb_trackrow_ice_alt.c jb_trackrow_sky.c jb_trackrow_tiled.c \
    nds/jb_platform_nds.c nds/jb_audio_nds.c jb_embed.c jb_assets_rom.c \
    "$OUT/jb_embed_data.c" "$OUT/jb_tables_rom.c" "$OUT/jb_assets_rom_data.c" \
    "$OUT/soundbank_bin.c" \
    -specs="$BLOCKSDS/sys/crts/ds_arm9.specs" -Wl,-Map,"$OUT/$ROM.map" \
    -L"$BLOCKSDS/libs/libnds/lib" -L"$BLOCKSDS/libs/maxmod/lib" \
    -Wl,--start-group -lmm9 -lnds9 -lc -lm -Wl,--end-group

"$BLOCKSDS/tools/ndstool/ndstool" -c "$OUT/$ROM.nds" \
    -9 "$OUT/$ROM.elf" -7 "$BLOCKSDS/sys/arm7/main_core/arm7_maxmod.elf" \
    -b "$BLOCKSDS/sys/icon.gif" 'JumpyBall;Nintendo DS port'

echo "BUILD OK: $OUT/$ROM.nds"
