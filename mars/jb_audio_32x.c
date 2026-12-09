#include "jb_platform.h"

#include "jb_embed.h"
#include "jb_mod.h"

#include <string.h>

#define MARS_AUDIO      (*(volatile uint16_t *)0x2000402cu)
#define MARS_PWM_CTRL   (*(volatile uint16_t *)0x20004030u)
#define MARS_PWM_CYCLE  (*(volatile uint16_t *)0x20004032u)
#define MARS_PWM_MONO   (*(volatile uint16_t *)0x20004038u)
#define MARS_MODE       (*(volatile uint16_t *)0x20004100u)
#define MARS_PWM_FULL   0x8000u
#define MARS_MODE_NTSC  0x8000u
#define MARS_AUDIO_ON   0x4155u
#define MARS_AUDIO_HZ   16000u
#define MARS_SH2_PAL    22801467u
#define MARS_SH2_NTSC   23011361u

typedef struct {
    const unsigned char *pcm;
    unsigned frames, width, step, volume;
} jb_wave;

typedef struct {
    jb_wave wave;
    unsigned position, event;
} jb_voice;

typedef struct {
    const unsigned char *music;
    int music_length, track_volume, music_loop;
    unsigned music_event;
    int music_volume, sound_volume, paused;
    jb_wave waves[JB_SOUND_SLOTS];
    unsigned sound_event[JB_SOUND_SLOTS];
} jb_mars_audio;

static jb_mars_audio jb_audio;
#define AUDIO_SHARED ((volatile jb_mars_audio *)((uintptr_t)&jb_audio | 0x20000000u))

static unsigned ReadLE16(const unsigned char *bytes)
{
    return bytes[0] | ((unsigned)bytes[1] << 8);
}

static uint32_t ReadLE32(const unsigned char *bytes)
{
    return ReadLE16(bytes) | ((uint32_t)ReadLE16(bytes + 2) << 16);
}

static int Clamp(int value, int low, int high)
{
    return value < low ? low : (value > high ? high : value);
}

int Platform_AudioInit(void)
{
    AUDIO_SHARED->music_volume = JB_MUSIC_VOLUME_MAX;
    AUDIO_SHARED->sound_volume = JB_MASTER_VOLUME_MAX;
    MARS_AUDIO = MARS_AUDIO_ON;
    return 1;
}

void Platform_AudioPause(int pause)
{
    AUDIO_SHARED->paused = pause;
}

void Platform_AudioShutdown(void)
{
    MARS_AUDIO = 0;
}

int Platform_SoundLoad(int slot, const char *path, int volume)
{
    long length;
    const unsigned char *data, *pcm = NULL;
    unsigned offset, rate = 0, width = 0, bytes = 0;
    jb_wave wave;

    if (slot < 0 || slot >= JB_SOUND_SLOTS)
        return 0;
    data = Embed_Find(path, &length);
    if (!data || length < 12 || memcmp(data, "RIFF", 4) || memcmp(data + 8, "WAVE", 4))
        return 0;
    for (offset = 12; offset + 8 <= (unsigned)length;) {
        const unsigned char *chunk = data + offset;
        uint32_t size = ReadLE32(chunk + 4);

        offset += 8;
        if (size > (unsigned)length - offset)
            return 0;
        if (size >= 16 && memcmp(chunk, "fmt ", 4) == 0) {
            unsigned bits = ReadLE16(chunk + 22);

            if (ReadLE16(chunk + 8) != 1 || ReadLE16(chunk + 10) != 1)
                return 0;
            if (bits != 8 && bits != 16)
                return 0;
            rate = ReadLE32(chunk + 12);
            width = bits / 8;
        } else if (memcmp(chunk, "data", 4) == 0) {
            pcm = chunk + 8;
            bytes = size;
        }
        offset += size + (size & 1u);
    }
    if (!pcm || rate == 0 || rate > 48000 || (width != 1 && width != 2))
        return 0;
    wave.pcm = pcm;
    wave.frames = bytes / width;
    if (wave.frames == 0 || wave.frames > 65530)
        return 0;
    wave.width = width;
    wave.step = (rate << 16) / MARS_AUDIO_HZ;
    wave.volume = (unsigned)Clamp(volume, 0, JB_VOLUME_MAX);
    AUDIO_SHARED->waves[slot] = wave;
    return 1;
}

void Platform_SoundPlay(int slot)
{
    if (slot >= 0 && slot < JB_SOUND_SLOTS && AUDIO_SHARED->waves[slot].pcm)
        AUDIO_SHARED->sound_event[slot]++;
}

void Platform_SoundMasterVolume(int volume)
{
    AUDIO_SHARED->sound_volume = Clamp(volume, 0, JB_MASTER_VOLUME_MAX);
}

static void SetMusic(const unsigned char *data, int length, int volume, int loop)
{
    AUDIO_SHARED->music_event++;
    AUDIO_SHARED->music = data;
    AUDIO_SHARED->music_length = length;
    AUDIO_SHARED->track_volume = volume;
    AUDIO_SHARED->music_loop = loop;
    AUDIO_SHARED->music_event++;
}

int Platform_MusicPlay(const char *path, int volume, int loop)
{
    long length;
    const unsigned char *data = Embed_Find(path, &length);

    SetMusic(data, data ? (int)length : 0, volume, loop);
    return data != NULL;
}

void Platform_MusicStop(void)
{
    SetMusic(NULL, 0, 0, 0);
}

void Platform_MusicMasterVolume(int volume)
{
    AUDIO_SHARED->music_volume = Clamp(volume, 0, JB_MUSIC_VOLUME_MAX);
}

static void UpdateMusic(unsigned *last_event)
{
    unsigned event = AUDIO_SHARED->music_event;

    if (event != *last_event && !(event & 1u)) {
        const unsigned char *data = AUDIO_SHARED->music;
        int length = AUDIO_SHARED->music_length;
        int volume = AUDIO_SHARED->track_volume;
        int loop = AUDIO_SHARED->music_loop;

        if (event == AUDIO_SHARED->music_event) {
            *last_event = event;
            Mod_PlayStatic(data, length, volume, loop);
        }
    }
    Mod_MasterVolume(AUDIO_SHARED->music_volume);
}

static int MixSound(jb_voice *voice)
{
    unsigned frame = voice->position >> 16;
    int sample;

    if (frame >= voice->wave.frames)
        return 0;
    if (voice->wave.width == 2)
        sample = (int)(ReadLE16(voice->wave.pcm + frame * 2) ^ 0x8000u) - 0x8000;
    else
        sample = ((int)voice->wave.pcm[frame] - 128) * 256;
    voice->position += voice->wave.step;
    return (sample * (int)voice->wave.volume) / JB_VOLUME_MAX;
}

void Mars_AudioRun(void)
{
    jb_voice voices[JB_SOUND_SLOTS];
    unsigned event = 0;
    unsigned pwm_cycles;
    int center;

    while (MARS_AUDIO != MARS_AUDIO_ON) {}
    memset(voices, 0, sizeof voices);
    Mod_Init(MARS_AUDIO_HZ);
    pwm_cycles = ((MARS_MODE & MARS_MODE_NTSC) ? MARS_SH2_NTSC : MARS_SH2_PAL) / MARS_AUDIO_HZ;
    center = (int)(pwm_cycles / 2);
    MARS_PWM_CYCLE = (uint16_t)(pwm_cycles + 1);
    MARS_PWM_CTRL = 0x0005u;

    while (MARS_AUDIO == MARS_AUDIO_ON) {
        unsigned index, slot;
        int paused = AUDIO_SHARED->paused;
        int sound_volume = AUDIO_SHARED->sound_volume;

        UpdateMusic(&event);
        for (slot = 0; slot < JB_SOUND_SLOTS; slot++) {
            unsigned next = AUDIO_SHARED->sound_event[slot];

            if (next != voices[slot].event) {
                voices[slot].event = next;
                voices[slot].wave = AUDIO_SHARED->waves[slot];
                voices[slot].position = 0;
            }
        }
        for (index = 0; index < 32; index++) {
            int pulse = center;

            if (!paused) {
                short music;
                int sound = 0;

                Mod_Render(&music, 1);
                for (slot = 0; slot < JB_SOUND_SLOTS; slot++)
                    sound += MixSound(&voices[slot]);
                sound = Clamp(music + sound * sound_volume / JB_MASTER_VOLUME_MAX,
                              -32768, 32767);
                pulse += sound * center / 32768;
            }
            while (MARS_PWM_MONO & MARS_PWM_FULL) {}
            MARS_PWM_MONO = (uint16_t)(Clamp(pulse, 0, (int)pwm_cycles - 1) + 1);
        }
    }
    MARS_PWM_CTRL = 0;
    Mod_Stop();
}
