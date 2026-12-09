#include "jb_platform.h"

#include "jb_consts.h"
#include "jb_embed.h"

#include <nds.h>
#include <stdio.h>

#define NDS_SCREEN_W 256
#define NDS_SCREEN_H 192
#define NDS_FRAME_BYTES (NDS_SCREEN_W * NDS_SCREEN_H * sizeof(uint16_t))
#define NDS_GAME_ROWS (JB_VIEW_H / 2)
#define NDS_GAME_SCALE_X ((JB_VIEW_W << 8) / NDS_SCREEN_W)
#define NDS_GAME_SCALE_Y (((NDS_GAME_ROWS << 8) + NDS_SCREEN_H - 1) / NDS_SCREEN_H)
#define NDS_PAGE_STRIDE 8
#define NDS_BUTTONS (KEY_LEFT | KEY_RIGHT | KEY_UP | KEY_DOWN | KEY_A | KEY_B | \
                     KEY_X | KEY_Y | KEY_L | KEY_R | KEY_START | KEY_SELECT)

static uint16_t jb_pixels[JB_VIEW_W * (JB_VIEW_H + 1)] __attribute__((aligned(4)));
static uint32_t jb_lower_pixels[NDS_SCREEN_W * NDS_GAME_ROWS / 2] __attribute__((aligned(32)));
static jb_surface jb_back;
static int jb_present_w;
static int jb_present_h;
static int jb_present_scale;
static int jb_split_view;
static int jb_split_active;
static int jb_upper_bg;
static int jb_lower_bg;
static int jb_help_bg;
static unsigned jb_draw_page;
static unsigned jb_clear_pages;
static uint16_t *const jb_pages[] = { BG_BMP_RAM(0), BG_BMP_RAM(NDS_PAGE_STRIDE) };

static int jb_keymap[JB_KEY_COUNT] = {
    KEY_LEFT, KEY_RIGHT, KEY_UP, KEY_DOWN, KEY_A, KEY_START
};
static unsigned jb_keys;
static unsigned jb_pressed;

int Platform_Init(int w, int h, int scale, const char *title)
{
    (void)scale;
    (void)title;

    jb_back.pixels = jb_pixels;
    jb_back.bpp = 16;
    jb_back.fmt = JB_FMT_RGB565;
    jb_back.x_pitch = 1;
    jb_back.y_pitch = w;
    jb_clip_w = w;
    jb_clip_h = h;
    jb_clip_h_row = h;
    lcdMainOnTop();
    videoSetMode(MODE_5_2D);
    videoSetModeSub(MODE_5_2D);
    vramSetBankA(VRAM_A_MAIN_BG);
    vramSetBankB(VRAM_B_MAIN_BG);
    vramSetBankC(VRAM_C_LCD);
    vramSetBankH(VRAM_H_SUB_BG);
    jb_help_bg = consoleInit(NULL, 0, BgType_Text4bpp, BgSize_T_256x256,
                             15, 0, false, true)->bgId;
    puts("JumpyBall\n\nD-Pad  Move / select\nA      Jump / confirm\nSTART  Menu / back");
    jb_upper_bg = bgInit(3, BgType_Bmp16, BgSize_B16_256x256, 0, 0);
    jb_lower_bg = bgInitSub(3, BgType_Bmp16, BgSize_B16_256x256, 0, 0);
    bgHide(jb_lower_bg);
    bgSetAffineMatrixScroll(jb_lower_bg, NDS_GAME_SCALE_X, 0, 0,
                            NDS_GAME_SCALE_Y, 0, 0);
    BG_PALETTE[0] = 0;
    dmaFillWords(0, jb_pages[0], NDS_FRAME_BYTES);
    jb_draw_page = 1;
    Platform_SetPresentView(w, h, 2);

    TIMER_CR(2) = 0;
    TIMER_CR(3) = 0;
    TIMER_DATA(2) = 0;
    TIMER_DATA(3) = 0;
    TIMER_CR(3) = TIMER_ENABLE | TIMER_CASCADE;
    TIMER_CR(2) = TIMER_ENABLE | ClockDivider_1024;

    return 1;
}

void Platform_Shutdown(void)
{
    TIMER_CR(2) = 0;
    TIMER_CR(3) = 0;
}

jb_surface *Platform_BackBuffer(void)
{
    return &jb_back;
}

void Platform_SetPresentView(int w, int h, int scale)
{
    if (w == jb_present_w && h == jb_present_h && scale == jb_present_scale)
        return;
    jb_present_w = w;
    jb_present_h = h;
    jb_present_scale = scale;
    jb_split_view = w == JB_VIEW_W && h == JB_VIEW_H && scale == 1;
    jb_clear_pages = 3;
}

static void CopyGameHalf(volatile uint32_t *dst, const uint16_t *src)
{
    int row, pair;

    for (row = 0; row < NDS_GAME_ROWS; row++) {
        const uint32_t *src_row = (const uint32_t *)src;

        for (pair = 0; pair < JB_VIEW_W / 2; pair++) {
            uint32_t pixels = src_row[pair];

            dst[pair] = 0x80008000u | ((pixels & 0xf800f800u) >> 11) |
                        ((pixels & 0x07c007c0u) >> 1) |
                        ((pixels & 0x001f001fu) << 10);
        }
        src += jb_back.y_pitch;
        dst += NDS_SCREEN_W / 2;
    }
}

static void CopyMenu(uint16_t *page)
{
    int scale = jb_present_scale;
    int width = jb_present_w / scale;
    int height = jb_present_h / scale;
    int left = (NDS_SCREEN_W - width) / 2;
    int top = (NDS_SCREEN_H - height) / 2;
    int row, col;

    if (jb_clear_pages & (1u << jb_draw_page)) {
        dmaFillWords(0, page, NDS_FRAME_BYTES);
        jb_clear_pages &= ~(1u << jb_draw_page);
    }

    for (row = 0; row < height; row++) {
        const uint16_t *src = jb_pixels + row * scale * jb_back.y_pitch;
        volatile uint16_t *dst = page + (top + row) * NDS_SCREEN_W + left;

        for (col = 0; col < width; col++) {
            unsigned pixel = src[col * scale];

            dst[col] = (uint16_t)(0x8000u | (pixel >> 11) |
                                  ((pixel >> 1) & 0x03E0u) |
                                  ((pixel << 10) & 0x7C00u));
        }
    }
}

static void ApplyPresentView(void)
{
    if (jb_split_view == jb_split_active)
        return;

    if (jb_split_view) {
        bgHide(jb_help_bg);
        vramSetBankH(VRAM_H_LCD);
        vramSetBankC(VRAM_C_SUB_BG);
        bgSetAffineMatrixScroll(jb_upper_bg, NDS_GAME_SCALE_X, 0, 0,
                                NDS_GAME_SCALE_Y, 0, 0);
        bgShow(jb_lower_bg);
    } else {
        bgHide(jb_lower_bg);
        vramSetBankC(VRAM_C_LCD);
        vramSetBankH(VRAM_H_SUB_BG);
        bgSetAffineMatrixScroll(jb_upper_bg, 1 << 8, 0, 0, 1 << 8, 0, 0);
        bgShow(jb_help_bg);
    }
    jb_split_active = jb_split_view;
}

void Platform_Present(void)
{
    uint16_t *page = jb_pages[jb_draw_page];

    if (jb_split_view) {
        CopyGameHalf((uint32_t *)page, jb_pixels);
        CopyGameHalf(jb_lower_pixels, jb_pixels + NDS_GAME_ROWS * jb_back.y_pitch);
        DC_FlushRange(jb_lower_pixels, sizeof(jb_lower_pixels));
    } else {
        CopyMenu(page);
    }

    swiWaitForVBlank();
    ApplyPresentView();
    if (jb_split_view)
        dmaCopyWords(3, jb_lower_pixels, BG_BMP_RAM_SUB(0), sizeof(jb_lower_pixels));
    bgSetMapBase(jb_upper_bg, jb_draw_page * NDS_PAGE_STRIDE);
    jb_draw_page ^= 1;
}

int Platform_PollEvents(void)
{
    scanKeys();
    jb_keys = keysHeld();
    jb_pressed = keysDown() & NDS_BUTTONS;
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
    unsigned high, low, check;
    uint64_t count;

    do {
        high = TIMER_DATA(3);
        low = TIMER_DATA(2);
        check = TIMER_DATA(3);
    } while (high != check);

    count = ((uint64_t)high << 16) | low;
    return (unsigned)(count * (1000u * 1024u) / BUS_CLOCK);
}

void Platform_Delay(unsigned ms)
{
    unsigned start = Platform_Ticks();

    while (Platform_Ticks() - start < ms)
        swiWaitForVBlank();
}

const char *Platform_BasePath(void)
{
    return "";
}

const char *Platform_BaseOrigin(void)
{
    return "embedded assets";
}

const char *Platform_PrefPath(void)
{
    return NULL;
}

int Platform_FileExists(const char *path)
{
    long length;

    return Embed_Find(path, &length) != NULL;
}

unsigned char *Platform_ReadFile(const char *path, long *out_len)
{
    return Embed_Read(path, out_len);
}

int Platform_TouchActive(void)
{
    return 0;
}

void Platform_ShowError(const char *title, const char *text)
{
    consoleClear();
    printf("%s\n\n%s\n", title, text);
}

const char *Platform_LastError(void)
{
    return "";
}
