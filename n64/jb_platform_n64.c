#include "jb_platform.h"

#include "jb_consts.h"
#include "jb_embed.h"

#include <libdragon.h>

#ifdef JB_NATIVE_3D
#include "ports3d/jb_scene3d.h"
#endif

#define N64_WIDTH 320
#define N64_HEIGHT 240
#define N64_ASPECT ((float)N64_WIDTH / N64_HEIGHT)
#define N64_PORTRAIT_WIDTH (JB_VIEW_W * N64_HEIGHT / JB_VIEW_H)
#define N64_LEFT 0x0200u
#define N64_RIGHT 0x0100u
#define N64_UP 0x0800u
#define N64_DOWN 0x0400u
#define N64_A 0x8000u
#define N64_START 0x1000u

static uint16_t jb_pixels[JB_VIEW_W * (JB_VIEW_H + 1)] __attribute__((aligned(8)));
static jb_surface jb_back;
static unsigned jb_keys, jb_pressed;
static int jb_keymap[JB_KEY_COUNT] = {N64_LEFT, N64_RIGHT, N64_UP, N64_DOWN, N64_A, N64_START};

void N64_UpdateAudio(void);

static uint16_t PixelToRgba16(unsigned pixel)
{
    return (uint16_t)((pixel & 0xffc0u) | ((pixel & 0x1fu) << 1) | 1u);
}

#ifdef JB_NATIVE_3D
#define N64_TEX_SIZE 32

static surface_t jb_depth;
static const jb_player_state *jb_scene_player;
static int jb_scene_theme;
static int jb_animation;
static jb_texture3 jb_bound_texture;
static bool jb_has_texture[JB_3D_TEX_COUNT];
static uint16_t jb_texels[JB_3D_TEX_COUNT][N64_TEX_SIZE * N64_TEX_SIZE] __attribute__((aligned(16)));

static void LoadTextures(void)
{
    int texture, index;

    for (texture = 0; texture < JB_3D_TEX_COUNT; texture++) {
        uint16_t *texels = jb_texels[texture];

        if (!Scene3D_ReadTexture(texture, texels, N64_TEX_SIZE))
            continue;
        for (index = 0; index < N64_TEX_SIZE * N64_TEX_SIZE; index++)
            texels[index] = texture == JB_3D_TEX_SHADOW ? (texels[index] > 0x2104u ? 1u : 0u) :
                            PixelToRgba16(texels[index]);
        data_cache_hit_writeback(texels, sizeof(jb_texels[texture]));
        jb_has_texture[texture] = true;
    }
}

static void BindTexture(jb_texture3 texture)
{
    static const rdpq_texparms_t wrap = {
        .s.repeats = REPEAT_INFINITE, .t.repeats = REPEAT_INFINITE
    };

    if (jb_bound_texture == texture)
        return;
    if (texture >= 0) {
        surface_t surface = surface_make_linear(jb_texels[texture], FMT_RGBA16, N64_TEX_SIZE, N64_TEX_SIZE);

        rdpq_tex_upload(TILE0, &surface, texture < JB_3D_TEX_SHADOW ? &wrap : NULL);
    }
    if ((jb_bound_texture < 0) != (texture < 0))
        rdpq_mode_combiner(texture >= 0 ? RDPQ_COMBINER_TEX_SHADE : RDPQ_COMBINER_SHADE);
    if (jb_bound_texture == JB_3D_TEX_SHADOW || texture == JB_3D_TEX_SHADOW) {
        bool shadow = texture == JB_3D_TEX_SHADOW;

        rdpq_mode_alphacompare(shadow ? 1 : 0);
        rdpq_mode_blender(shadow ? RDPQ_BLENDER_MULTIPLY : 0);
        rdpq_mode_zbuf(true, !shadow);
    }
    jb_bound_texture = texture;
}

void Platform_SetScene(const jb_player_state *player, int theme)
{
    jb_scene_player = player;
    jb_scene_theme = theme;
}

static void DrawPolygon(const jb_vertex3 *vertices, int count, jb_material3 material, void *user)
{
    const float focal = N64_HEIGHT * 0.5f / JB_3D_TAN_HALF_FOV;
    jb_texture3 texture = Scene3D_Texture(material, jb_scene_theme, jb_animation, jb_scene_player->spin);
    const rdpq_trifmt_t *format;
    float projected[4][10];
    int index;

    (void)user;
    if (texture >= 0 && !jb_has_texture[texture])
        texture = JB_3D_TEX_NONE;
    if ((count != 3 && count != 4) || (material == JB_3D_SHADOW && texture < 0))
        return;
    for (index = 0; index < count; index++) {
        const jb_vertex3 *vertex = &vertices[index];
        float inv_z;

        if (vertex->z < JB_3D_NEAR || vertex->z > JB_3D_FAR)
            return;
        inv_z = 1.0f / vertex->z;
        projected[index][0] = N64_WIDTH * 0.5f + focal * vertex->x * inv_z;
        projected[index][1] = N64_HEIGHT * JB_3D_HORIZON - focal * vertex->y * inv_z;
        projected[index][2] = 1.0f - JB_3D_NEAR * inv_z;
        projected[index][6] = material == JB_3D_SHADOW ? 0.46f : 1.0f;
        if (texture >= 0) {
            float shade = material == JB_3D_SIDE ? 0.65f : 1.0f;

            if (material == JB_3D_BALL) {
                projected[index][3] = 0.45f + vertex->r / 465.0f;
                projected[index][4] = 0.45f + vertex->g / 465.0f;
                projected[index][5] = 0.45f + vertex->b / 465.0f;
            } else {
                projected[index][3] = projected[index][4] = projected[index][5] = shade;
            }
            projected[index][7] = vertex->u * N64_TEX_SIZE - 0.5f;
            projected[index][8] = vertex->v * N64_TEX_SIZE - 0.5f;
            projected[index][9] = inv_z;
        } else {
            projected[index][3] = vertex->r / 255.0f;
            projected[index][4] = vertex->g / 255.0f;
            projected[index][5] = vertex->b / 255.0f;
        }
    }
    BindTexture(texture);
    format = texture >= 0 ? &TRIFMT_ZBUF_SHADE_TEX : &TRIFMT_ZBUF_SHADE;
    rdpq_triangle(format, projected[0], projected[1], projected[2]);
    if (count == 4)
        rdpq_triangle(format, projected[0], projected[2], projected[3]);
}
#endif

int Platform_Init(int w, int h, int scale, const char *title)
{
    (void)scale;
    (void)title;
    debug_init_isviewer();
    joypad_init();
    display_init(RESOLUTION_320x240, DEPTH_16_BPP, 3, GAMMA_NONE, FILTERS_RESAMPLE);
#ifdef JB_NATIVE_3D
    rdpq_init();
    jb_depth = surface_alloc(FMT_RGBA16, N64_WIDTH, N64_HEIGHT);
    LoadTextures();
#endif
    jb_back.pixels = jb_pixels;
    jb_back.bpp = 16;
    jb_back.fmt = JB_FMT_RGB565;
    jb_back.x_pitch = 1;
    jb_back.y_pitch = w;
    jb_clip_w = w;
    jb_clip_h = h;
    jb_clip_h_row = h;
    return 1;
}

void Platform_Shutdown(void)
{
#ifdef JB_NATIVE_3D
    rspq_wait();
    surface_free(&jb_depth);
#endif
    display_close();
    joypad_close();
}

jb_surface *Platform_BackBuffer(void)
{
    return &jb_back;
}

static void CopyFrame(surface_t *target, int width)
{
    int left = (N64_WIDTH - width) / 2;
    int row, col;

    for (row = 0; row < N64_HEIGHT; row++) {
        int source_col = 0;
        int fraction = 0;
        const uint16_t *source = jb_pixels + (row * JB_VIEW_H / N64_HEIGHT) * jb_back.y_pitch;
        uint16_t *pixels = (uint16_t *)((unsigned char *)target->buffer + row * target->stride);

        for (col = 0; col < left; col++)
            pixels[col] = 1;
        for (; col < left + width; col++) {
            pixels[col] = PixelToRgba16(source[source_col]);
            fraction += JB_VIEW_W;
            source_col += fraction / width;
            fraction %= width;
        }
        for (; col < N64_WIDTH; col++)
            pixels[col] = 1;
    }
}

void Platform_Present(void)
{
    surface_t *target = display_get();

#ifdef JB_NATIVE_3D
    if (jb_scene_player) {
        CopyFrame(target, N64_WIDTH);
        rdpq_attach(target, &jb_depth);
        rdpq_clear_z(ZBUF_MAX);
        rdpq_set_mode_standard();
        rdpq_mode_zbuf(true, true);
        rdpq_mode_persp(true);
        rdpq_mode_filter(FILTER_BILINEAR);
        rdpq_mode_combiner(RDPQ_COMBINER_SHADE);
        jb_bound_texture = JB_3D_TEX_NONE;
        jb_animation = (Platform_Ticks() / 125u) & 1u;
        Scene3D_Draw(jb_scene_player, jb_scene_theme, N64_ASPECT, DrawPolygon, NULL);
        rdpq_detach_show();
        return;
    }
#endif
    CopyFrame(target, N64_PORTRAIT_WIDTH);
    display_show(target);
}

int Platform_PollEvents(void)
{
    joypad_inputs_t pad;
    unsigned buttons;

    N64_UpdateAudio();
    joypad_poll();
    pad = joypad_get_inputs(JOYPAD_PORT_1);
    buttons = pad.btn.raw;
    if (pad.stick_x < -26) buttons |= N64_LEFT;
    if (pad.stick_x > 26) buttons |= N64_RIGHT;
    if (pad.stick_y > 26) buttons |= N64_UP;
    if (pad.stick_y < -26) buttons |= N64_DOWN;
    jb_pressed = buttons & ~jb_keys;
    jb_keys = buttons;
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
    return (unsigned)(get_ticks_us() / 1000u);
}

void Platform_Delay(unsigned ms)
{
    wait_ms(ms);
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
    debugf("%s: %s\n", title, text);
}

const char *Platform_LastError(void)
{
    return "";
}
