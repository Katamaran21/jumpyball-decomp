#include "jb_platform.h"

#include "jb_embed.h"
#include "jb_mod.h"

#include <libdragon.h>
#include <string.h>

#define N64_AUDIO_RATE 22050
#define N64_VOICES 4

typedef struct {
    const unsigned char *samples;
    unsigned frames, bytes, step;
    int volume;
} jb_effect;

typedef struct {
    const jb_effect *effect;
    unsigned position;
} jb_voice;

static jb_effect jb_sounds[JB_SOUND_SLOTS];
static jb_voice jb_voices[N64_VOICES];
static int jb_master = JB_MASTER_VOLUME_MAX;
static int jb_paused;

static unsigned Rd16(const unsigned char *bytes)
{
    return (unsigned)bytes[0] | ((unsigned)bytes[1] << 8);
}

static unsigned Rd32(const unsigned char *bytes)
{
    return Rd16(bytes) | (Rd16(bytes + 2) << 16);
}

int Platform_AudioInit(void)
{
    audio_init(N64_AUDIO_RATE, 4);
    Mod_Init(audio_get_frequency());
    return 1;
}

int Platform_SoundLoad(int slot, const char *path, int volume)
{
    long length;
    const unsigned char *data = Embed_Find(path, &length);
    const unsigned char *samples = NULL;
    unsigned offset, bytes = 0, size = 0, rate = 0;

    if (slot < 0 || slot >= JB_SOUND_SLOTS || !data || length < 12 ||
        memcmp(data, "RIFF", 4) || memcmp(data + 8, "WAVE", 4))
        return 0;
    for (offset = 12; offset + 8 <= (unsigned)length;) {
        const unsigned char *chunk = data + offset;
        unsigned count = Rd32(chunk + 4);

        offset += 8;
        if (count > (unsigned)length - offset)
            return 0;
        if (!memcmp(chunk, "fmt ", 4) && count >= 16 &&
            Rd16(chunk + 8) == 1 && Rd16(chunk + 10) == 1) {
            rate = Rd32(chunk + 12);
            bytes = Rd16(chunk + 22) / 8;
        } else if (!memcmp(chunk, "data", 4)) {
            samples = chunk + 8;
            size = count;
        }
        offset += count + (count & 1u);
    }
    if (!samples || !rate || rate > 48000 || (bytes != 1 && bytes != 2) || size < bytes)
        return 0;
    jb_sounds[slot] = (jb_effect){samples, size / bytes, bytes,
                                 (rate << 16) / (unsigned)audio_get_frequency(), volume};
    return 1;
}

void Platform_SoundPlay(int slot)
{
    int index;

    if (slot < 0 || slot >= JB_SOUND_SLOTS || !jb_sounds[slot].samples)
        return;
    for (index = 0; index < N64_VOICES; index++) {
        if (!jb_voices[index].effect) {
            jb_voices[index] = (jb_voice){&jb_sounds[slot], 0};
            return;
        }
    }
}

void N64_UpdateAudio(void)
{
    while (!jb_paused && audio_can_write()) {
        int frame, count = audio_get_buffer_length();
        short *output = audio_write_begin();

        Mod_Render(output, count);
        for (frame = 0; frame < count; frame++) {
            int mixed = output[frame];
            int index;

            for (index = 0; index < N64_VOICES; index++) {
                jb_voice *voice = &jb_voices[index];
                const jb_effect *effect = voice->effect;
                const unsigned char *sample;
                int value;

                if (!effect)
                    continue;
                sample = effect->samples + (voice->position >> 16) * effect->bytes;
                value = effect->bytes == 1 ? ((int)*sample - 128) * 256 : (short)Rd16(sample);
                mixed += value * effect->volume * jb_master / (JB_VOLUME_MAX * JB_MASTER_VOLUME_MAX);
                voice->position += effect->step;
                if ((voice->position >> 16) >= effect->frames)
                    voice->effect = NULL;
            }
            output[frame] = (short)(mixed < -32768 ? -32768 : mixed > 32767 ? 32767 : mixed);
        }
        for (frame = count - 1; frame >= 0; frame--)
            output[frame * 2 + 1] = output[frame * 2] = output[frame];
        audio_write_end();
    }
}

void Platform_AudioPause(int pause)
{
    jb_paused = pause != 0;
    audio_pause(jb_paused);
}

void Platform_SoundMasterVolume(int volume)
{
    jb_master = volume;
}

int Platform_MusicPlay(const char *path, int volume, int loop)
{
    long length;
    const unsigned char *data = Embed_Find(path, &length);

    return data && Mod_PlayStatic(data, (int)length, volume, loop);
}

void Platform_MusicStop(void)
{
    Mod_Stop();
}

void Platform_MusicMasterVolume(int volume)
{
    Mod_MasterVolume(volume);
}

void Platform_AudioShutdown(void)
{
    Mod_Stop();
    audio_close();
}
