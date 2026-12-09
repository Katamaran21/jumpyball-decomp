#include "jb_scene3d.h"
#include "jb_assets.h"
#include "jb_assets_rom.h"

#include <math.h>

#define CAMERA_HEIGHT 1.355f
#define CAMERA_BACK (100.0f / 60.0f)
#define BALL_LEAD 0.54f
#define TILE_DEPTH 0.15f
#define BALL_RADIUS 0.304f
#define SPHERE_RINGS 6
#define SPHERE_SEGMENTS 12

typedef struct {
    float x, y, z;
} jb_vec3;

typedef struct {
    unsigned char r, g, b;
} jb_color3;

static jb_vec3 jb_sphere[SPHERE_RINGS + 1][SPHERE_SEGMENTS];
static int jb_sphere_ready;

jb_texture3 Scene3D_Texture(jb_material3 material, int theme, int animation, int spin)
{
    switch (material) {
    case JB_3D_ROAD:
    case JB_3D_SIDE:
        if (theme == JB_THEME_DESERT)
            return JB_3D_TEX_MESH;
        if (theme == JB_THEME_GRASS || theme == JB_THEME_FOREST)
            return JB_3D_TEX_WOOD;
        return theme == JB_THEME_SKY ? JB_3D_TEX_SKY : JB_3D_TEX_ICE;
    case JB_3D_GROUND:
        if (theme == JB_THEME_DESERT)
            return animation ? JB_3D_TEX_SAND_ALT : JB_3D_TEX_SAND;
        if (theme == JB_THEME_GRASS)
            return JB_3D_TEX_GRASS;
        return animation ? JB_3D_TEX_WATER_ALT : JB_3D_TEX_WATER;
    case JB_3D_BALL:
        return JB_3D_TEX_BALL + (spin / 32) % JB_BALL_FRAMES;
    case JB_3D_SHADOW:
        return JB_3D_TEX_SHADOW;
    default:
        return JB_3D_TEX_NONE;
    }
}

int Scene3D_ReadTexture(jb_texture3 texture, uint16_t *texels, int size)
{
    static const struct { int asset, row; } tile[] = {
        {JB_RES_TEX_ICE_V, 0}, {JB_RES_TEX_WATER_V, 0}, {JB_RES_TEX_WATER_V, 100},
        {JB_RES_TEX_MESH, 0}, {JB_RES_TEX_SAND_V, 0}, {JB_RES_TEX_SAND_V, 100},
        {JB_RES_TEX_WOOD, 0}, {JB_RES_TEX_GRASS, 0}, {JB_RES_TEX_SKY_TILE, 0}
    };
    int origin_x = 0, origin_y = 0, source_w = 100, source_h = 100;
    int asset, width, height, row, col;
    const uint16_t *bitmap;

    if (texture < 0 || texture >= JB_3D_TEX_COUNT)
        return 0;
    if (texture >= JB_3D_TEX_BALL) {
        asset = JB_RES_BALL_FRAMES;
        origin_x = (texture - JB_3D_TEX_BALL) * JB_BALL_CELL;
        source_w = source_h = JB_BALL_CELL;
    } else if (texture == JB_3D_TEX_SHADOW) {
        asset = JB_RES_SHADOW;
        source_w = 68;
        source_h = 51;
    } else {
        asset = tile[texture].asset;
        origin_y = tile[texture].row;
    }
    bitmap = AssetRom_Find(Assets_Bitmap(asset), &width, &height);
    if (!bitmap || width < origin_x + source_w || height < origin_y + source_h)
        return 0;
    for (row = 0; row < size; row++) {
        int source_row = origin_y + (2 * row + 1) * source_h / (2 * size);

        for (col = 0; col < size; col++) {
            int source_col = origin_x + (2 * col + 1) * source_w / (2 * size);

            texels[row * size + col] = bitmap[source_row * width + source_col];
        }
    }
    return 1;
}

static jb_vertex3 Vertex(float x, float y, float z, jb_color3 color)
{
    jb_vertex3 out;

    out.x = x;
    out.y = y - CAMERA_HEIGHT;
    out.z = z;
    out.u = out.v = 0.0f;
    out.r = color.r;
    out.g = color.g;
    out.b = color.b;
    return out;
}

static void QuadUV(jb_vertex3 face[4], float left, float top, float right, float bottom)
{
    face[0].u = face[3].u = left;
    face[1].u = face[2].u = right;
    face[0].v = face[1].v = top;
    face[2].v = face[3].v = bottom;
}

static jb_color3 Shade(jb_color3 color, float scale)
{
    jb_color3 out;

    out.r = (unsigned char)(color.r * scale);
    out.g = (unsigned char)(color.g * scale);
    out.b = (unsigned char)(color.b * scale);
    return out;
}

static int Tile(const jb_player_state *player, int row, int lane)
{
    return row >= 0 && row < player->map_rows && lane >= 0 && lane < player->map_cols &&
           player->tile_grid[row * player->map_cols + lane] != 0;
}

static void Ground(const jb_player_state *player, int theme, float aspect,
                   jb_polygon3_fn polygon, void *user)
{
    static const jb_color3 water = {16, 54, 118};
    static const jb_color3 sand = {180, 126, 43};
    static const jb_color3 grass = {55, 92, 39};
    jb_color3 color = theme == JB_THEME_DESERT ? sand : theme == JB_THEME_GRASS ? grass : water;
    const float near = (CAMERA_HEIGHT + TILE_DEPTH) /
                       (2.0f * JB_3D_TAN_HALF_FOV * (1.02f - JB_3D_HORIZON));
    const float far = JB_3D_FAR - 0.1f;
    const float extent = aspect * JB_3D_TAN_HALF_FOV * 1.02f;
    float scroll_x = player->ball_x * 0.5f;
    float scroll_z = fmodf(player->ball_row * 0.5f, 1.0f);
    jb_vertex3 face[4];
    int index;

    face[0] = Vertex(-near * extent, -TILE_DEPTH, near, color);
    face[1] = Vertex(near * extent, -TILE_DEPTH, near, color);
    face[2] = Vertex(far * extent, -TILE_DEPTH, far, color);
    face[3] = Vertex(-far * extent, -TILE_DEPTH, far, color);
    for (index = 0; index < 4; index++) {
        face[index].u = face[index].x * 0.5f + scroll_x;
        face[index].v = face[index].z * 0.5f + scroll_z;
    }
    polygon(face, 4, JB_3D_GROUND, user);
}

static void Road(const jb_player_state *player, int theme, float aspect,
                 jb_polygon3_fn polygon, void *user)
{
    static const jb_color3 ice[2] = {{104, 156, 185}, {194, 227, 237}};
    static const jb_color3 desert[2] = {{151, 92, 39}, {223, 155, 80}};
    static const jb_color3 grass[2] = {{93, 119, 61}, {160, 179, 100}};
    static const jb_color3 checkpoint_color = {215, 57, 46};
    const jb_color3 *palette = theme == JB_THEME_DESERT ? desert :
                                theme == JB_THEME_GRASS ? grass : ice;
    int center = (int)player->ball_row;
    int first = center > 3 ? center - 3 : 0;
    int last = center + 30 < player->map_rows ? center + 30 : player->map_rows;
    int checkpoint = 1;
    int row, lane;

    while (checkpoint <= *player->checkpoint_n && player->checkpoint_y[checkpoint] < first)
        checkpoint++;
    for (row = first; row < last; row++) {
        float front = row - player->ball_row + CAMERA_BACK - 0.5f;
        float back = front + 1.0f;
        float v_start = 1.0f;
        float extent = aspect * JB_3D_TAN_HALF_FOV * (back + 0.7f) + 0.5f;
        unsigned markers = 0;

        while (checkpoint <= *player->checkpoint_n && player->checkpoint_y[checkpoint] == row) {
            markers |= 1u << player->checkpoint_x[checkpoint];
            checkpoint++;
        }
        if (back <= JB_3D_NEAR + 0.01f)
            continue;
        if (row == 0 || front < JB_3D_NEAR + 0.01f) {
            front = JB_3D_NEAR + 0.01f;
            v_start = back - front;
        }
        for (lane = 0; lane < player->map_cols; lane++) {
            float left = lane - player->map_cols * 0.5f + player->ball_x;
            float right = left + 1.0f;
            int marker = (markers & (1u << lane)) != 0;
            jb_color3 color, side;
            jb_vertex3 face[4];

            if (right < -extent || left > extent || !Tile(player, row, lane))
                continue;
            color = marker ? checkpoint_color : palette[(row + lane) & 1];
            face[0] = Vertex(left, 0.0f, front, color);
            face[1] = Vertex(right, 0.0f, front, color);
            face[2] = Vertex(right, 0.0f, back, color);
            face[3] = Vertex(left, 0.0f, back, color);
            QuadUV(face, 0.0f, v_start, 1.0f, 0.0f);
            polygon(face, 4, marker ? JB_3D_MARKER : JB_3D_ROAD, user);
            if (!Tile(player, row - 1, lane)) {
                side = Shade(color, 0.58f);
                face[0] = Vertex(left, 0.0f, front, side);
                face[1] = Vertex(right, 0.0f, front, side);
                face[2] = Vertex(right, -TILE_DEPTH, front, side);
                face[3] = Vertex(left, -TILE_DEPTH, front, side);
                QuadUV(face, 0.0f, 0.0f, 1.0f, 0.22f);
                polygon(face, 4, JB_3D_SIDE, user);
            }
            if ((left > 0.0f && !Tile(player, row, lane - 1)) ||
                (right < 0.0f && !Tile(player, row, lane + 1))) {
                float edge = left > 0.0f ? left : right;

                side = Shade(color, 0.7f);
                face[0] = Vertex(edge, 0.0f, front, side);
                face[1] = Vertex(edge, 0.0f, back, side);
                face[2] = Vertex(edge, -TILE_DEPTH, back, side);
                face[3] = Vertex(edge, -TILE_DEPTH, front, side);
                QuadUV(face, 0.0f, 0.0f, 1.0f, 0.22f);
                polygon(face, 4, JB_3D_SIDE, user);
            }
        }
    }
}

static void Shadow(const jb_player_state *player, jb_polygon3_fn polygon, void *user)
{
    static const jb_color3 dark = {24, 27, 33};
    const float z = CAMERA_BACK + BALL_LEAD;
    int lane = player->map_cols / 2 - (int)(player->ball_x + (player->ball_x > 0.0f ? 1.0f : 0.0f));
    int row = (int)(player->ball_row + JB_ROW_PROBE_BIAS);
    jb_vertex3 face[4];

    if (player->ball_y < 0.0f || !Tile(player, row, lane))
        return;
    face[0] = Vertex(-0.36f, 0.007f, z - 0.32f, dark);
    face[1] = Vertex(0.36f, 0.007f, z - 0.32f, dark);
    face[2] = Vertex(0.36f, 0.007f, z + 0.32f, dark);
    face[3] = Vertex(-0.36f, 0.007f, z + 0.32f, dark);
    QuadUV(face, 0.0f, 1.0f, 1.0f, 0.0f);
    polygon(face, 4, JB_3D_SHADOW, user);
}

static void PrepareSphere(void)
{
    int ring, segment;

    if (jb_sphere_ready)
        return;
    for (ring = 0; ring <= SPHERE_RINGS; ring++) {
        float latitude = ring * 3.14159265f / SPHERE_RINGS;
        float radius = sinf(latitude);

        for (segment = 0; segment < SPHERE_SEGMENTS; segment++) {
            float longitude = segment * 6.28318531f / SPHERE_SEGMENTS;

            jb_sphere[ring][segment].x = cosf(longitude) * radius;
            jb_sphere[ring][segment].y = cosf(latitude);
            jb_sphere[ring][segment].z = sinf(longitude) * radius;
        }
    }
    jb_sphere_ready = 1;
}

static void Ball(const jb_player_state *player, int theme, jb_polygon3_fn polygon, void *user)
{
    static const jb_color3 light = {241, 250, 255};
    static const jb_color3 dark = {104, 123, 155};
    jb_color3 color = theme == JB_THEME_ICE ? dark : light;
    jb_vertex3 points[SPHERE_RINGS + 1][SPHERE_SEGMENTS];
    float center = BALL_RADIUS + player->ball_y * 0.61f;
    int ring, segment;

    if (center < -3.0f)
        return;
    PrepareSphere();
    for (ring = 0; ring <= SPHERE_RINGS; ring++) {
        for (segment = 0; segment < SPHERE_SEGMENTS; segment++) {
            const jb_vec3 *normal = &jb_sphere[ring][segment];
            float diffuse = -0.39f * normal->x + 0.76f * normal->y - 0.51f * normal->z;

            if (diffuse < 0.0f)
                diffuse = 0.0f;
            points[ring][segment] = Vertex(normal->x * BALL_RADIUS, center + normal->y * BALL_RADIUS,
                                          CAMERA_BACK + BALL_LEAD + normal->z * BALL_RADIUS,
                                          Shade(color, 0.27f + 0.73f * diffuse));
            points[ring][segment].u = 0.5f + normal->x * 0.44f;
            points[ring][segment].v = 0.5f - normal->y * 0.44f;
        }
    }
    for (ring = 0; ring < SPHERE_RINGS; ring++) {
        for (segment = 0; segment < SPHERE_SEGMENTS; segment++) {
            int next = (segment + 1) % SPHERE_SEGMENTS;
            jb_vertex3 face[4];

            face[0] = points[ring][segment];
            face[1] = points[ring + 1][segment];
            face[2] = points[ring + 1][next];
            face[3] = points[ring][next];
            if (ring == SPHERE_RINGS - 1)
                face[2] = face[3];
            polygon(face, ring == 0 || ring == SPHERE_RINGS - 1 ? 3 : 4, JB_3D_BALL, user);
        }
    }
}

void Scene3D_Draw(const jb_player_state *player, int theme, float aspect,
                  jb_polygon3_fn polygon, void *user)
{
    Ground(player, theme, aspect, polygon, user);
    Road(player, theme, aspect, polygon, user);
    Shadow(player, polygon, user);
    Ball(player, theme, polygon, user);
}
