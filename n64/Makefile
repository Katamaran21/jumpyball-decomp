ROM ?= jumpyball-n64
BUILD_DIR = obj/$(ROM)
N64_INST ?= /opt/libdragon

.PHONY: all
all: $(ROM).z64

include $(N64_INST)/include/n64.mk

N64_ROM_TITLE = "JumpyBall"
N64_ROM_CONTROLLER1 = n64
CFLAGS += -I$(SOURCE_DIR) -fno-strict-aliasing -DJB_BACKEND_N64 -DJB_EMBED -DJB_ASSETS_ROM -DJB_TABLES_ROM
N64_CFLAGS += -Wno-error=format-truncation

src = jb_appassets.c jb_assets.c jb_audio.c jb_ball.c jb_bmp.c jb_gfx.c \
      jb_gfx_tile.c jb_keyconfig.c jb_level.c jb_main.c jb_menu.c jb_mod.c \
      jb_mod_effects.c jb_player.c jb_stage.c jb_text.c jb_track.c \
      jb_trackrow_forest.c jb_trackrow_grass.c jb_trackrow_ice_alt.c \
      jb_trackrow_sky.c jb_trackrow_tiled.c jb_embed.c jb_assets_rom.c \
      n64/jb_platform_n64.c n64/jb_audio_n64.c

ifeq ($(ROM),jumpyball-3d-n64)
N64_ROM_TITLE = "JumpyBall 3D"
CFLAGS += -DJB_NATIVE_3D
src += ports3d/jb_scene3d.c
endif

generated = jb_assets_rom_data.c jb_embed_data.c jb_tables_rom.c
objects = $(addprefix $(BUILD_DIR)/,$(src:.c=.o) $(generated:.c=.o))

$(BUILD_DIR)/$(ROM).elf: $(objects)
$(ROM).z64: $(SOURCE_DIR)/n64/Makefile
$(objects): $(SOURCE_DIR)/n64/Makefile

$(addprefix $(BUILD_DIR)/,$(generated:.c=.o)): $(BUILD_DIR)/%.o: %.c
	@mkdir -p $(dir $@)
	$(CC) $(CFLAGS) -c $< -o $@

-include $(objects:.o=.d)
