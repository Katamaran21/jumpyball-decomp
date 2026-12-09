#include "jb_platform.h"

#include "jb_consts.h"
#include "jb_embed.h"

#include <nds.h>
#include <stdio.h>

#ifdef JB_NATIVE_3D
#include "ports3d/jb_scene3d.h"
#endif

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
#ifndef JB_NATIVE_3D
static uint32_t jb_lower_pixels[NDS_SCREEN_W * NDS_GAME_ROWS / 2] __attribute__((aligned(32)));
#endif
static jb_surface jb_back;
static int jb_present_w;
static int jb_present_h;
static int jb_present_scale;
static int jb_split_view;
static int jb_split_active;
static int jb_upper_bg;
#ifndef JB_NATIVE_3D
static int jb_lower_bg;
static int jb_help_bg;
#endif
static unsigned jb_draw_page;
static unsigned jb_clear_pages;
static uint16_t *const jb_pages[] = { BG_BMP_RAM(0), BG_BMP_RAM(NDS_PAGE_STRIDE) };

static int jb_keymap[JB_KEY_COUNT] = {
    KEY_LEFT, KEY_RIGHT, KEY_UP, KEY_DOWN, KEY_A, KEY_START
};
static unsigned jb_keys;
static unsigned jb_pressed;

#ifdef JB_NATIVE_3D
static const jb_player_state *jb_scene_player;
static int jb_scene_theme;
static int jb_preview_row = -1, jb_preview_lane = -1;
static int jb_bound_texture = -1, jb_polygon_alpha = -1;
static int jb_animation;

#define NDS_WORLD_SCALE 0.125f
#define NDS_ASPECT ((float)NDS_SCREEN_W / NDS_SCREEN_H)
#define NDS_TRACK_TEXTURE_SIZE 64
#define NDS_BALL_TEXTURE_SIZE 32

static int jb_texture[JB_3D_TEX_COUNT];
static uint16_t jb_texels[NDS_TRACK_TEXTURE_SIZE * NDS_TRACK_TEXTURE_SIZE] __attribute__((aligned(4)));

static void LoadTextures(void)
{
    int texture;

    glGenTextures(JB_3D_TEX_COUNT, jb_texture);
    for (texture = 0; texture < JB_3D_TEX_COUNT; texture++) {
        int size = texture >= JB_3D_TEX_BALL ? NDS_BALL_TEXTURE_SIZE : NDS_TRACK_TEXTURE_SIZE;
        int flags = texture < JB_3D_TEX_SHADOW ? GL_TEXTURE_WRAP_S | GL_TEXTURE_WRAP_T : 0;
        int index;

        if (!Scene3D_ReadTexture(texture, jb_texels, size)) {
            jb_texture[texture] = 0;
            continue;
        }
        for (index = 0; index < size * size; index++) {
            unsigned pixel = jb_texels[index];

            jb_texels[index] = texture == JB_3D_TEX_SHADOW ? (pixel > 0x2104u ? 0x8000u : 0u) :
                (uint16_t)(0x8000u | (pixel >> 11) | ((pixel >> 1) & 0x03e0u) | ((pixel << 10) & 0x7c00u));
        }
        glBindTexture(0, jb_texture[texture]);
        if (!glTexImageNtr2D(GL_RGBA, size, size, TEXGEN_OFF | flags, jb_texels, NULL))
            jb_texture[texture] = 0;
    }
}

void Platform_SetScene(const jb_player_state *player, int theme)
{
    jb_scene_player = player;
    jb_scene_theme = theme;
}

static void InitGraphics3D(void)
{
    float near = JB_3D_NEAR * NDS_WORLD_SCALE;
    float half_height = near * JB_3D_TAN_HALF_FOV;
    float half_width = half_height * NDS_ASPECT;

    glInit();
    glViewport(0, 0, NDS_SCREEN_W - 1, NDS_SCREEN_H - 1);
    glClearColor(0, 0, 0, 0);
    glClearDepth(0x7fff);
    glClearPolyID(63);
    glEnable(GL_TEXTURE_2D | GL_BLEND);
    glMatrixMode(GL_PROJECTION);
    glLoadIdentity();
    glFrustum(-half_width, half_width, -half_height, half_height,
              near, JB_3D_FAR * NDS_WORLD_SCALE);
    glMatrixMode(GL_MODELVIEW);
    glLoadIdentity();
    LoadTextures();
    bgSetPriority(0, 0);
    bgHide(0);
}

static void DrawPolygon(const jb_vertex3 *vertices, int count, jb_material3 material, void *user)
{
    jb_texture3 texture = Scene3D_Texture(material, jb_scene_theme, jb_animation, jb_scene_player->spin);
    int size = texture >= JB_3D_TEX_BALL ? NDS_BALL_TEXTURE_SIZE : NDS_TRACK_TEXTURE_SIZE;
    int alpha = material == JB_3D_SHADOW ? 13 : 31;
    int shade = material == JB_3D_SIDE ? 20 : 31;
    int bound = texture < 0 ? 0 : jb_texture[texture];
    int index;

    (void)user;
    if (material == JB_3D_BALL)
        shade = jb_scene_theme == JB_THEME_ICE ? 19 : 29;
    if (material == JB_3D_SHADOW) {
        if (!bound)
            return;
        shade = 0;
    }
    if (bound != jb_bound_texture) {
        glBindTexture(0, bound);
        jb_bound_texture = bound;
    }
    if (alpha != jb_polygon_alpha) {
        glPolyFmt(POLY_ALPHA(alpha) | POLY_ID(alpha == 31 ? 0 : 1) | POLY_CULL_NONE);
        jb_polygon_alpha = alpha;
    }
    glBegin(count == 4 ? GL_QUADS : GL_TRIANGLES);
    for (index = 0; index < count; index++) {
        const jb_vertex3 *vertex = &vertices[index];
        float projected_y = vertex->y + vertex->z * JB_3D_TAN_HALF_FOV * (1.0f - 2.0f * JB_3D_HORIZON);

        if (bound) {
            glColor(RGB15(shade, shade, shade));
            glTexCoord2t16((t16)(vertex->u * size * 16), (t16)(vertex->v * size * 16));
        } else {
            glColor(RGB15(vertex->r >> 3, vertex->g >> 3, vertex->b >> 3));
        }
        glVertex3v16(floattov16(vertex->x * NDS_WORLD_SCALE),
                     floattov16(projected_y * NDS_WORLD_SCALE),
                     floattov16(-vertex->z * NDS_WORLD_SCALE));
    }
    glEnd();
}

static void DrawPreview(const jb_player_state *player)
{
    int row = (int)(player->ball_row + JB_ROW_PROBE_BIAS);
    int lane = player->map_cols / 2 - (int)(player->ball_x + (player->ball_x > 0.0f ? 1.0f : 0.0f));
    int ahead, col;

    if (row == jb_preview_row && lane == jb_preview_lane)
        return;
    jb_preview_row = row;
    jb_preview_lane = lane;
    printf("\x1b[8;0HTrack preview   %4d / %4d\n\n", row, player->map_rows);
    for (ahead = 11; ahead >= 0; ahead--) {
        char line[JB_MAP_COLS + 1];
        int map_row = row + ahead;

        for (col = 0; col < player->map_cols; col++) {
            if (ahead == 0 && col == lane)
                line[col] = 'O';
            else if (map_row >= 0 && map_row < player->map_rows &&
                     player->tile_grid[map_row * player->map_cols + col])
                line[col] = '#';
            else
                line[col] = '.';
        }
        line[player->map_cols] = '\0';
        printf("        %s\n", line);
    }
}
#endif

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
#ifdef JB_NATIVE_3D
    videoSetMode(MODE_5_3D);
#else
    videoSetMode(MODE_5_2D);
#endif
    videoSetModeSub(MODE_5_2D);
    vramSetBankA(VRAM_A_MAIN_BG);
    vramSetBankB(VRAM_B_MAIN_BG);
    vramSetBankC(VRAM_C_LCD);
    vramSetBankH(VRAM_H_SUB_BG);
#ifdef JB_NATIVE_3D
    consoleInit(NULL, 0, BgType_Text4bpp, BgSize_T_256x256, 15, 0, false, true);
    puts("JumpyBall 3D\n\nD-Pad  Move / select\nA      Jump / confirm\nSTART  Menu / back");
#else
    jb_help_bg = consoleInit(NULL, 0, BgType_Text4bpp, BgSize_T_256x256,
                             15, 0, false, true)->bgId;
    puts("JumpyBall\n\nD-Pad  Move / select\nA      Jump / confirm\nSTART  Menu / back");
#endif
    jb_upper_bg = bgInit(3, BgType_Bmp16, BgSize_B16_256x256, 0, 0);
#ifdef JB_NATIVE_3D
    vramSetBankD(VRAM_D_TEXTURE_SLOT3);
    bgSetPriority(jb_upper_bg, 3);
    InitGraphics3D();
#else
    jb_lower_bg = bgInitSub(3, BgType_Bmp16, BgSize_B16_256x256, 0, 0);
    bgHide(jb_lower_bg);
    bgSetAffineMatrixScroll(jb_lower_bg, NDS_GAME_SCALE_X, 0, 0,
                            NDS_GAME_SCALE_Y, 0, 0);
#endif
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

static void CopyRows(volatile uint32_t *dst, const uint16_t *src, int source_rows, int output_rows)
{
    int row, pair;

    for (row = 0; row < output_rows; row++) {
        const uint32_t *src_row = (const uint32_t *)(src + row * source_rows / output_rows * jb_back.y_pitch);

        for (pair = 0; pair < JB_VIEW_W / 2; pair++) {
            uint32_t pixels = src_row[pair];

            dst[pair] = 0x80008000u | ((pixels & 0xf800f800u) >> 11) |
                        ((pixels & 0x07c007c0u) >> 1) |
                        ((pixels & 0x001f001fu) << 10);
        }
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

#ifdef JB_NATIVE_3D
    if (jb_split_view) {
        bgSetAffineMatrixScroll(jb_upper_bg, NDS_GAME_SCALE_X, 0, 0,
                                1 << 8, 0, 0);
        bgShow(0);
    } else {
        bgHide(0);
        bgSetAffineMatrixScroll(jb_upper_bg, 1 << 8, 0, 0, 1 << 8, 0, 0);
        consoleClear();
        puts("JumpyBall 3D\n\nD-Pad  Move / select\nA      Jump / confirm\nSTART  Menu / back");
        jb_preview_row = -1;
    }
#else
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
#endif
    jb_split_active = jb_split_view;
}

void Platform_Present(void)
{
    uint16_t *page = jb_pages[jb_draw_page];

    if (jb_split_view) {
#ifdef JB_NATIVE_3D
        CopyRows((uint32_t *)page, jb_pixels, JB_VIEW_H, NDS_SCREEN_H);
        jb_animation = (Platform_Ticks() / 125u) & 1u;
        if (jb_scene_player)
            Scene3D_Draw(jb_scene_player, jb_scene_theme, NDS_ASPECT, DrawPolygon, NULL);
        glFlush(0);
#else
        CopyRows((uint32_t *)page, jb_pixels, NDS_GAME_ROWS, NDS_GAME_ROWS);
        CopyRows(jb_lower_pixels, jb_pixels + NDS_GAME_ROWS * jb_back.y_pitch, NDS_GAME_ROWS, NDS_GAME_ROWS);
        DC_FlushRange(jb_lower_pixels, sizeof(jb_lower_pixels));
#endif
    } else {
        CopyMenu(page);
    }

    swiWaitForVBlank();
    ApplyPresentView();
#ifdef JB_NATIVE_3D
    if (jb_scene_player)
        DrawPreview(jb_scene_player);
#else
    if (jb_split_view)
        dmaCopyWords(3, jb_lower_pixels, BG_BMP_RAM_SUB(0), sizeof(jb_lower_pixels));
#endif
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
