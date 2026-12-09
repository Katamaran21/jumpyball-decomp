#ifndef JB_NET_H
#define JB_NET_H

#include "jb_ball.h"
#include "jb_menu.h"
#include "jb_player.h"
#include "jb_track.h"

#define JB_NET_SLOTS 8
#define JB_NET_ONLINE 1
#define JB_NET_ACTIVE 2
#define JB_NET_PUBLIC_SERVER "udp://lr-rep.tun.ply.gg:56192"

enum {
    JB_NET_LOBBY, JB_NET_COUNTDOWN, JB_NET_RACE, JB_NET_RESULTS
};

typedef struct {
    float lateral, height, row;
    int frame, flags, place;
} jb_net_peer;

typedef struct {
    int slot, phase, level;
    uint32_t round, clock_ms;
    jb_net_peer peers[JB_NET_SLOTS];
} jb_net_room;

int Net_Connect(const char *endpoint);
void Net_Close(void);
const char *Net_Error(void);
int Net_Pump(unsigned ticks, uint32_t round, const jb_player_state *player);
const jb_net_room *Net_Room(void);
jb_net_peer Net_Peer(int slot, unsigned ticks);

void Net_DrawLobby(const jb_menu *menu, int finished);
void Net_DrawRacers(const jb_track_state *track, const jb_player_state *local,
                    const jb_ball_state *ball, unsigned ticks);
void Net_DrawStatus(const jb_surface *back, const jb_player_state *local);

#endif
