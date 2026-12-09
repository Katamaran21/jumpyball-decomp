#include "jb_platform.h"

#include "jb_consts.h"
#include "jb_embed.h"

#define MARS_PAD       (*(volatile uint16_t *)0x20004028u)
#define MARS_FRAME     (*(volatile uint16_t *)0x2000402au)
#define MARS_MODE      (*(volatile uint16_t *)0x20004100u)
#define MARS_SHIFT     (*(volatile uint16_t *)0x20004102u)
#define MARS_FBCTL     (*(volatile uint16_t *)0x2000410au)
#define MARS_PALETTE   ((volatile uint16_t *)0x20004200u)
#define MARS_VRAM      ((volatile uint16_t *)0x24000000u)

#define MARS_NTSC      0x8000u
#define MARS_240_LINES 0x0040u
#define MARS_PACKED    0x0001u
#define MARS_PRIORITY  0x0080u
#define MARS_VBLANK    0x8000u
#define MARS_LINE_WORDS 256
#define MARS_HEIGHT_MAX 240
#define MARS_PITCH      (JB_32X_VIEW_WIDTH / 2)
#define MARS_PIXEL_CAP  (JB_32X_VIEW_WIDTH * (MARS_HEIGHT_MAX + 1))

#define MARS_KEY_UP    0x01u
#define MARS_KEY_DOWN  0x02u
#define MARS_KEY_LEFT  0x04u
#define MARS_KEY_RIGHT 0x08u
#define MARS_KEY_A     0x40u
#define MARS_KEY_START 0x80u

static union {
    uint16_t pixels[MARS_PIXEL_CAP];
    uint32_t pairs[MARS_PIXEL_CAP / 2];
} jb_buffer;
static jb_surface jb_back;
static unsigned jb_hz;
static unsigned jb_height;
static unsigned jb_video_mode;
static unsigned jb_visible_page;
static unsigned jb_clear_pages;
static uint16_t jb_prev_frame;
static unsigned jb_ticks;
static unsigned jb_tick_fraction;
static int jb_view_w, jb_view_h;
static unsigned jb_output_width;
static unsigned jb_blit_x[JB_32X_VIEW_WIDTH];
static unsigned jb_blit_y[MARS_HEIGHT_MAX];

static int jb_keymap[JB_KEY_COUNT] = {
    MARS_KEY_LEFT, MARS_KEY_RIGHT, MARS_KEY_UP, MARS_KEY_DOWN,
    MARS_KEY_A, MARS_KEY_START
};
static unsigned jb_keys;
static unsigned jb_pressed;

static void SwitchPage(unsigned page)
{
    MARS_FBCTL = (uint16_t)page;
    while ((MARS_FBCTL & 1u) != page) {}
    jb_visible_page = page;
}

static void InitPage(void)
{
    unsigned row, word;

    for (row = 0; row < MARS_LINE_WORDS; row++)
        MARS_VRAM[row] = (uint16_t)(MARS_LINE_WORDS +
                                  (row < jb_height ? row * MARS_PITCH : 0));
    for (word = 0; word < jb_height * MARS_PITCH; word++)
        MARS_VRAM[MARS_LINE_WORDS + word] = 0;
}

int Platform_Init(int w, int h, int scale, const char *title)
{
    unsigned index;
    int pal = !(MARS_MODE & MARS_NTSC);

    (void)title;
    jb_height = pal ? MARS_HEIGHT_MAX : 224;
    jb_hz = pal ? 50 : 60;
    jb_prev_frame = MARS_FRAME;
    jb_video_mode = MARS_PRIORITY | MARS_PACKED | (pal ? MARS_240_LINES : 0);

    MARS_MODE = 0;
    MARS_SHIFT = 0;
    SwitchPage(0);
    InitPage();
    SwitchPage(1);
    InitPage();
    for (index = 0; index < 256; index++) {
        unsigned red = ((index >> 5) * 31 + 3) / 7;
        unsigned green = (((index >> 2) & 7u) * 31 + 3) / 7;
        unsigned blue = (index & 3u) * 31 / 3;

        MARS_PALETTE[index] = (uint16_t)(red | (green << 5) | (blue << 10));
    }

    jb_back.pixels = jb_buffer.pixels;
    jb_back.bpp = 16;
    jb_back.fmt = JB_FMT_RGB565;
    jb_back.x_pitch = 1;
    Platform_SetPresentView(w, h, scale);
    return 1;
}

void Platform_Shutdown(void)
{
    Platform_AudioShutdown();
    MARS_MODE = 0;
}

jb_surface *Platform_BackBuffer(void)
{
    return &jb_back;
}

int Platform_DisplayHeight(void)
{
    return (int)jb_height;
}

void Platform_SetPresentView(int w, int h, int scale)
{
    unsigned index;

    (void)scale;
    if (jb_view_w == w && jb_view_h == h)
        return;
    jb_view_w = w;
    jb_view_h = h;
    jb_back.y_pitch = w;
    jb_clip_w = w;
    jb_clip_h = h;
    jb_clip_h_row = h;
    jb_output_width = ((unsigned)w * jb_height / (unsigned)h) & ~1u;
    jb_clear_pages = 3;
    for (index = 0; index < jb_output_width; index++)
        jb_blit_x[index] = index * (unsigned)w / jb_output_width;
    for (index = 0; index < jb_height; index++)
        jb_blit_y[index] = (index * (unsigned)h / jb_height) * (unsigned)w;
}

static unsigned PaletteIndex(unsigned pixel)
{
    return ((pixel >> 8) & 0xe0u) | ((pixel >> 6) & 0x1cu) | ((pixel >> 3) & 3u);
}

static void __attribute__((section(".ramtext"))) PresentFull(volatile uint16_t *dst)
{
    const uint32_t *src = jb_buffer.pairs;
    unsigned words = jb_height * MARS_PITCH;

    do {
        uint32_t pair = *src++;
        uint32_t indices = ((pair & 0xe000e000u) >> 8) |
                           ((pair & 0x07000700u) >> 6) |
                           ((pair & 0x00180018u) >> 3);

        *dst++ = (uint16_t)(indices | (indices >> 8));
    } while (--words);
}

static void PresentMenu(volatile uint16_t *dst, unsigned clear_margin)
{
    unsigned row, col;
    unsigned left = (JB_32X_VIEW_WIDTH - jb_output_width) / 4;
    unsigned right = left + jb_output_width / 2;

    for (row = 0; row < jb_height; row++, dst += MARS_PITCH) {
        const uint16_t *src = jb_buffer.pixels + jb_blit_y[row];

        if (clear_margin) {
            for (col = 0; col < left; col++)
                dst[col] = 0;
            for (col = right; col < MARS_PITCH; col++)
                dst[col] = 0;
        }
        for (col = left; col < right; col++) {
            unsigned source = (col - left) * 2;
            unsigned first = PaletteIndex(src[jb_blit_x[source]]);
            unsigned second = PaletteIndex(src[jb_blit_x[source + 1]]);

            dst[col] = (uint16_t)((first << 8) | second);
        }
    }
}

void Platform_Present(void)
{
    unsigned page = jb_visible_page ^ 1u;
    volatile uint16_t *dst = MARS_VRAM + MARS_LINE_WORDS;

    if (jb_view_w == JB_32X_VIEW_WIDTH && (unsigned)jb_view_h == jb_height)
        PresentFull(dst);
    else
        PresentMenu(dst, jb_clear_pages & (1u << page));
    jb_clear_pages &= ~(1u << page);

    SwitchPage(page);
    MARS_MODE = (uint16_t)jb_video_mode;
}

int Platform_PollEvents(void)
{
    unsigned current = MARS_PAD & 0xffu;

    jb_pressed = current & ~jb_keys;
    jb_keys = current;
    return 1;
}

int Platform_KeyDown(int key)
{
    return key >= 0 && key < JB_KEY_COUNT && (jb_keys & (unsigned)jb_keymap[key]);
}

int Platform_KeyBinding(int key)
{
    return key >= 0 && key < JB_KEY_COUNT ? jb_keymap[key] : JB_KEY_UNBOUND;
}

void Platform_SetKeyBinding(int key, int code)
{
    if (key >= 0 && key < JB_KEY_COUNT)
        jb_keymap[key] = code;
}

int Platform_NextRawKey(void)
{
    unsigned button = jb_pressed & (0u - jb_pressed);

    jb_pressed ^= button;
    return (int)button;
}

void Platform_FlushRawKeys(void)
{
    jb_pressed = 0;
}

unsigned Platform_Ticks(void)
{
    uint16_t frame = MARS_FRAME;
    uint16_t elapsed = (uint16_t)(frame - jb_prev_frame);
    unsigned scaled = (unsigned)elapsed * 1000u + jb_tick_fraction;

    jb_prev_frame = frame;
    jb_ticks += scaled / jb_hz;
    jb_tick_fraction = scaled % jb_hz;
    return jb_ticks;
}

void Platform_Delay(unsigned ms)
{
    unsigned begin = Platform_Ticks();

    while (Platform_Ticks() - begin < ms) {}
}

const char *Platform_BasePath(void) { return ""; }
const char *Platform_BaseOrigin(void) { return "embedded assets"; }
const char *Platform_PrefPath(void) { return 0; }
int Platform_TouchActive(void) { return 0; }
const char *Platform_LastError(void) { return ""; }

int Platform_FileExists(const char *path)
{
    long length;

    return Embed_Find(path, &length) != 0;
}

unsigned char *Platform_ReadFile(const char *path, long *out_len)
{
    return Embed_Read(path, out_len);
}

void Platform_ShowError(const char *title, const char *text)
{
    (void)title;
    (void)text;
    while (!(MARS_FBCTL & MARS_VBLANK)) {}
    MARS_PALETTE[0] = 0x001fu;
    MARS_MODE = (uint16_t)jb_video_mode;
}
