#include "jb_platform.h"

#include <maxmod9.h>
#include <string.h>

#include "soundbank.h"
#include "soundbank_bin.h"

typedef struct {
    const char *name;
    int id;
} jb_nds_sound;

static const jb_nds_sound jb_effects[] = {
    { "sblam.wav", SFX_SBLAM },
    { "smenu.wav", SFX_SMENU }
};
static const jb_nds_sound jb_modules[] = {
    { "mainmenu.tkm", MOD_MAINMENU },
    { "music1.tkm", MOD_MUSIC1 },
    { "music2.tkm", MOD_MUSIC2 }
};
static struct {
    int id;
    int volume;
} jb_slots[JB_SOUND_SLOTS];
static int jb_music = -1;
static int jb_music_volume;
static int jb_music_master = JB_MUSIC_VOLUME_MAX;
static int jb_sound_master = JB_MASTER_VOLUME_MAX;

static int FindSound(const jb_nds_sound *sounds, size_t count, const char *path)
{
    const char *base = strrchr(path, '/');
    size_t index;

    base = base ? base + 1 : path;
    for (index = 0; index < count; index++) {
        if (strcmp(sounds[index].name, base) == 0)
            return sounds[index].id;
    }
    return -1;
}

int Platform_AudioInit(void)
{
    size_t index;

    mmInitDefaultMem((mm_addr)soundbank_bin);
    for (index = 0; index < sizeof jb_effects / sizeof jb_effects[0]; index++)
        mmLoadEffect(jb_effects[index].id);
    return 1;
}

void Platform_AudioPause(int pause)
{
    if (pause)
        mmPause();
    else
        mmResume();
}

int Platform_SoundLoad(int slot, const char *path, int volume)
{
    int id = FindSound(jb_effects, sizeof jb_effects / sizeof jb_effects[0], path);

    if (slot < 0 || slot >= JB_SOUND_SLOTS || id < 0)
        return 0;
    jb_slots[slot].id = id;
    jb_slots[slot].volume = volume;
    return 1;
}

void Platform_SoundPlay(int slot)
{
    mm_sound_effect effect;

    if (slot < 0 || slot >= JB_SOUND_SLOTS || !jb_slots[slot].volume || !jb_sound_master)
        return;
    effect.id = (mm_word)jb_slots[slot].id;
    effect.rate = 1024;
    effect.handle = 0;
    effect.volume = (mm_byte)(jb_slots[slot].volume * jb_sound_master * 255 /
                             (JB_VOLUME_MAX * JB_MASTER_VOLUME_MAX));
    effect.panning = 128;
    mmEffectEx(&effect);
}

void Platform_SoundMasterVolume(int volume)
{
    jb_sound_master = volume;
}

int Platform_MusicPlay(const char *path, int volume, int loop)
{
    int id = FindSound(jb_modules, sizeof jb_modules / sizeof jb_modules[0], path);

    if (id < 0)
        return 0;
    Platform_MusicStop();
    jb_music = id;
    jb_music_volume = volume;
    mmLoad(id);
    mmStart(id, loop ? MM_PLAY_LOOP : MM_PLAY_ONCE);
    Platform_MusicMasterVolume(jb_music_master);
    return 1;
}

void Platform_MusicStop(void)
{
    if (jb_music < 0)
        return;
    mmStop();
    mmUnload(jb_music);
    jb_music = -1;
}

void Platform_MusicMasterVolume(int volume)
{
    jb_music_master = volume;
    if (jb_music >= 0)
        mmSetModuleVolume(jb_music_volume * volume * 1024 /
                          (JB_MUSIC_VOLUME_MAX * JB_MUSIC_VOLUME_MAX));
}

void Platform_AudioShutdown(void)
{
    size_t index;

    Platform_MusicStop();
    mmEffectCancelAll();
    for (index = 0; index < sizeof jb_effects / sizeof jb_effects[0]; index++)
        mmUnloadEffect(jb_effects[index].id);
}
