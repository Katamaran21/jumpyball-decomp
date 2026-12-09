#ifndef JB_SCENE3D_H
#define JB_SCENE3D_H

#include "jb_consts.h"
#include "jb_player.h"

#include <stdint.h>

#define JB_3D_NEAR 0.5f
#define JB_3D_FAR 48.0f
#define JB_3D_TAN_HALF_FOV 0.68376f
#define JB_3D_HORIZON 0.40625f

typedef struct {
    float x, y, z, u, v;
    unsigned char r, g, b;
} jb_vertex3;

typedef enum {
    JB_3D_ROAD, JB_3D_SIDE, JB_3D_GROUND, JB_3D_MARKER, JB_3D_BALL, JB_3D_SHADOW
} jb_material3;

typedef enum {
    JB_3D_TEX_NONE = -1, JB_3D_TEX_ICE, JB_3D_TEX_WATER, JB_3D_TEX_WATER_ALT,
    JB_3D_TEX_MESH, JB_3D_TEX_SAND, JB_3D_TEX_SAND_ALT, JB_3D_TEX_WOOD,
    JB_3D_TEX_GRASS, JB_3D_TEX_SKY, JB_3D_TEX_SHADOW, JB_3D_TEX_BALL,
    JB_3D_TEX_COUNT = JB_3D_TEX_BALL + JB_BALL_FRAMES
} jb_texture3;

typedef void (*jb_polygon3_fn)(const jb_vertex3 *vertices, int count, jb_material3 material, void *user);

jb_texture3 Scene3D_Texture(jb_material3 material, int theme, int animation, int spin);
int Scene3D_ReadTexture(jb_texture3 texture, uint16_t *texels, int size);
void Scene3D_Draw(const jb_player_state *player, int theme, float aspect,
                  jb_polygon3_fn polygon, void *user);

#endif
