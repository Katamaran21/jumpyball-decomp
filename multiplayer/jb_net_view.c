#include "jb_net.h"

#include "jb_consts.h"
#include "jb_text.h"

#include <stdio.h>

static const unsigned char jb_colors[JB_NET_SLOTS][3] = {
    {255, 139, 48}, {62, 220, 255}, {255, 105, 167}, {137, 239, 81},
    {205, 149, 255}, {254, 220, 72}, {255, 104, 98}, {98, 234, 198}
};

static void LobbyText(const jb_surface *back, int line, const char *text)
{
    Text_DrawCentered(back, JB_VIEW_CENTER_X, line, text, 1, 0, 0, 0);
}

void Net_DrawLobby(const jb_menu *menu, int finished)
{
    const jb_surface *back = menu->screen;
    const jb_net_room *room = Net_Room();
    int slot, online = 0;
    char text[40];
    unsigned seconds = (room->clock_ms + 999u) / 1000u;

    Menu_DrawChrome(menu);
    Font_Select(back, 1);
    LobbyText(back, 91, "Multiplayer");
    if (room->slot < 0) {
        LobbyText(back, 137, "Connecting...");
    } else {
        int place = room->peers[room->slot].place;

        for (slot = 0; slot < JB_NET_SLOTS; slot++)
            online += (room->peers[slot].flags & JB_NET_ONLINE) != 0;
        snprintf(text, sizeof text, "Track %d   Players %d/%d", room->level + 1, online, JB_NET_SLOTS);
        LobbyText(back, 116, text);
        if (room->phase == JB_NET_COUNTDOWN) {
            snprintf(text, sizeof text, "Race starts in %u", seconds);
            LobbyText(back, 151, text);
        } else if (room->phase == JB_NET_RESULTS || finished) {
            if (place) {
                snprintf(text, sizeof text, "Finish: place %d", place);
                LobbyText(back, 151, text);
            } else if (finished) {
                LobbyText(back, 151, "Waiting for result");
            } else if (room->peers[room->slot].flags & JB_NET_ACTIVE) {
                LobbyText(back, 151, "Did not finish");
            } else {
                LobbyText(back, 151, "Race over");
            }
            if (room->phase == JB_NET_RESULTS) {
                snprintf(text, sizeof text, "Next lobby in %u", seconds);
                LobbyText(back, 181, text);
            } else {
                LobbyText(back, 181, "Waiting for other racers");
            }
        } else if (room->phase == JB_NET_RACE) {
            LobbyText(back, 151, "Race in progress");
            LobbyText(back, 181, "You join the next round");
        } else {
            LobbyText(back, 151, "Waiting for players");
            LobbyText(back, 181, "At least 2 to start");
        }
    }
    LobbyText(back, 231, "Menu key to leave");
}

static void DrawPeer(const jb_ball_state *ball, const jb_net_peer *peer, int slot,
                     int left, int top, int size)
{
    const jb_sprite *sprite = ball->spr_ball_frames;
    const jb_surface *back = ball->screen;
    const unsigned char *color = jb_colors[slot];
    int row, col;

    for (row = 0; row < size; row++) {
        int screen_row = top + row;
        const uint16_t *source;

        if (screen_row < 0 || screen_row >= JB_VIEW_H)
            continue;
        source = sprite->pixels + row * JB_BALL_DRAW_SIZE / size * sprite->w + peer->frame * JB_BALL_CELL;
        for (col = 0; col < size; col++) {
            int screen_col = left + col;
            uint16_t *pixel;

            if (screen_col < 0 || screen_col >= JB_VIEW_W)
                continue;
            pixel = back->pixels + screen_row * back->y_pitch + screen_col * back->x_pitch;
            *pixel = Color_MaskTint(back, source[col * JB_BALL_DRAW_SIZE / size], *pixel,
                                   color[0], color[1], color[2]);
        }
    }
}

void Net_DrawRacers(const jb_track_state *track, const jb_player_state *local,
                    const jb_ball_state *ball, unsigned ticks)
{
    const jb_net_room *room = Net_Room();
    const float origin = Track_Project(0.5f);
    const float tile_delta = (float)(track->tile_size - JB_FAR_TILE_SIZE) / JB_PROJ_SPAN;
    const float near_width = track->tile_size - origin * tile_delta;
    jb_net_peer racers[JB_NET_SLOTS];
    int order[JB_NET_SLOTS];
    int count = 0, slot, index;

    for (slot = 0; slot < JB_NET_SLOTS; slot++) {
        jb_net_peer peer = Net_Peer(slot, ticks);
        float depth = peer.row - local->ball_row;

        if (slot == room->slot || peer.flags != (JB_NET_ONLINE | JB_NET_ACTIVE) || peer.place ||
            depth < -0.4f || depth >= JB_VISIBLE_ROWS)
            continue;
        racers[slot] = peer;
        for (index = count; index > 0 && racers[order[index - 1]].row < peer.row; index--)
            order[index] = order[index - 1];
        order[index] = slot;
        count++;
    }
    for (index = 0; index < count; index++) {
        const jb_net_peer *peer = &racers[order[index]];
        float projection = Track_Project(peer->row - local->ball_row + 0.5f);
        float tile_width = track->tile_size - projection * tile_delta;
        float scale = tile_width / near_width;
        int size = (int)(JB_BALL_DRAW_SIZE * scale);
        int left = (int)(track->view_center_x + (local->ball_prev_x - peer->lateral) * tile_width) - size / 2;
        int top = (int)(track->view_bottom - JB_BALL_Y_BIAS + JB_BALL_DRAW_SIZE + origin - projection -
                        peer->height * JB_BALL_Y_SCALE * scale) - size;

        if (size > 2)
            DrawPeer(ball, peer, order[index], left, top, size);
    }
}

void Net_DrawStatus(const jb_surface *back, const jb_player_state *local)
{
    const jb_net_room *room = Net_Room();
    int slot, place = 1, count = 0;
    char text[32];

    for (slot = 0; slot < JB_NET_SLOTS; slot++) {
        const jb_net_peer *peer = &room->peers[slot];

        if (!(peer->flags & JB_NET_ACTIVE))
            continue;
        count++;
        if (slot != room->slot && (peer->place || peer->row > local->ball_row ||
                                  (peer->row == local->ball_row && slot < room->slot)))
            place++;
    }
    snprintf(text, sizeof text, "Position %d/%d", place, count);
    Font_Select(back, 1);
    Text_DrawCentered(back, JB_VIEW_CENTER_X + 1, 34, text, 1, 0, 0, 0);
    Text_DrawCentered(back, JB_VIEW_CENTER_X, 33, text, 1, 255, 255, 255);
    Font_Select(back, 2);
}
