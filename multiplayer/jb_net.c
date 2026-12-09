#ifdef _WIN32
#ifndef _WIN32_WINNT
#define _WIN32_WINNT 0x0600
#endif
#include <winsock2.h>
#include <ws2tcpip.h>
typedef SOCKET jb_socket_type;
typedef int jb_socklen;
#define NET_INVALID INVALID_SOCKET
#define NET_CLOSE closesocket
#define NET_SEND_FLAGS 0
#else
#ifndef _POSIX_C_SOURCE
#define _POSIX_C_SOURCE 200809L
#endif
#include <errno.h>
#include <fcntl.h>
#include <netdb.h>
#include <netinet/in.h>
#include <netinet/tcp.h>
#include <sys/select.h>
#include <sys/socket.h>
#include <unistd.h>
typedef int jb_socket_type;
typedef socklen_t jb_socklen;
#define NET_INVALID (-1)
#define NET_CLOSE close
#define NET_SEND_FLAGS MSG_NOSIGNAL
#endif

#include "jb_net.h"
#include "jb_consts.h"
#include "jb_platform.h"
#include "jb_stage.h"

#include <stdlib.h>
#include <string.h>

#define NET_INTERVAL 50u
#define NET_TIMEOUT 6000u
#define NET_SAMPLE 20
#define NET_SNAPSHOT (16 + JB_NET_SLOTS * 12)
#define NET_UDP_HEADER 8
#define NET_UDP_SIZE (NET_UDP_HEADER + NET_SNAPSHOT)
#define NET_SCALE 256

static const unsigned char jb_magic[4] = {'J', 'B', 'M', 1};
static const unsigned char jb_udp_magic[4] = {'J', 'B', 'U', 1};
static jb_socket_type jb_socket = NET_INVALID;
#ifdef _WIN32
static int jb_winsock;
#endif
static int jb_udp;
static uint32_t jb_udp_sent, jb_udp_received;
static const char *jb_net_error;
static jb_net_room jb_room, jb_previous;
static unsigned jb_received_tick, jb_sent_tick;
static unsigned char jb_input[NET_SNAPSHOT], jb_output[NET_SAMPLE];
static int jb_received, jb_sent;

static int Endpoint(const char *address, char host[256], const char **service)
{
    const char *end = address + strlen(address);
    const char *colon = strchr(address, ':');
    const char *port = "28740";
    char *tail;
    unsigned long number;
    size_t length;

    if (*address == '[') {
        end = strchr(++address, ']');
        if (!end || (end[1] && end[1] != ':'))
            return 0;
        if (end[1] == ':')
            port = end + 2;
    } else if (colon && colon == strrchr(address, ':')) {
        end = colon;
        port = colon + 1;
    }
    length = (size_t)(end - address);
    number = strtoul(port, &tail, 10);
    if (!length || length >= 256 || strspn(port, "0123456789") != strlen(port) ||
        *tail || !number || number > 65535u)
        return 0;
    memcpy(host, address, length);
    host[length] = '\0';
    *service = port;
    return 1;
}

void Net_Close(void)
{
    if (jb_socket != NET_INVALID) {
        NET_CLOSE(jb_socket);
        jb_socket = NET_INVALID;
    }
#ifdef _WIN32
    if (jb_winsock) {
        WSACleanup();
        jb_winsock = 0;
    }
#endif
    memset(&jb_room, 0, sizeof jb_room);
    jb_room.slot = -1;
}

const char *Net_Error(void)
{
    return jb_net_error;
}

static int WouldBlock(void)
{
#ifdef _WIN32
    return WSAGetLastError() == WSAEWOULDBLOCK;
#else
    return errno == EAGAIN || errno == EWOULDBLOCK || errno == EINTR;
#endif
}

static int UdpRetry(void)
{
#ifdef _WIN32
    int error = WSAGetLastError();

    return error == WSAEINTR || error == WSAEMSGSIZE || error == WSAECONNRESET;
#else
    return errno == EMSGSIZE || errno == ECONNREFUSED;
#endif
}

static int Nonblocking(jb_socket_type connection)
{
#ifdef _WIN32
    u_long nonblocking = 1;

    return ioctlsocket(connection, FIONBIO, &nonblocking) == 0;
#else
    int flags = fcntl(connection, F_GETFL, 0);

    return flags >= 0 && fcntl(connection, F_SETFL, flags | O_NONBLOCK) == 0;
#endif
}

static int ConnectPending(void)
{
#ifdef _WIN32
    return WSAGetLastError() == WSAEWOULDBLOCK;
#else
    return errno == EINPROGRESS || errno == EINTR;
#endif
}

static jb_socket_type ConnectAddress(const struct addrinfo *address, unsigned remaining)
{
    jb_socket_type connection = socket(address->ai_family, address->ai_socktype, address->ai_protocol);
    int enabled = 1, error = 0;
    jb_socklen length = sizeof error;

    if (connection == NET_INVALID)
        return connection;
    if (Nonblocking(connection)) {
        if (connect(connection, address->ai_addr, (jb_socklen)address->ai_addrlen) == 0)
            goto connected;
        if (ConnectPending()) {
            fd_set ready, failed;
            struct timeval wait;
            int descriptors = 0;

#ifndef _WIN32
            if (connection >= FD_SETSIZE) {
                NET_CLOSE(connection);
                return NET_INVALID;
            }
            descriptors = connection + 1;
#endif

            FD_ZERO(&ready);
            FD_ZERO(&failed);
            FD_SET(connection, &ready);
            FD_SET(connection, &failed);
            wait.tv_sec = remaining / 1000u;
            wait.tv_usec = (remaining % 1000u) * 1000u;
            if (select(descriptors, NULL, &ready, &failed, &wait) > 0 && FD_ISSET(connection, &ready) &&
                getsockopt(connection, SOL_SOCKET, SO_ERROR, (char *)&error, &length) == 0 && !error)
                goto connected;
        }
    }
    NET_CLOSE(connection);
    return NET_INVALID;

connected:
    if (address->ai_socktype == SOCK_STREAM)
        setsockopt(connection, IPPROTO_TCP, TCP_NODELAY, (const char *)&enabled, sizeof enabled);
    return connection;
}

int Net_Connect(const char *endpoint)
{
    struct addrinfo hints, *addresses, *address;
#ifdef _WIN32
    WSADATA winsock;
#endif
    char host[256];
    const char *port;
    unsigned start;

    Net_Close();
    jb_udp = !strncmp(endpoint, "udp://", 6);
    if (jb_udp || !strncmp(endpoint, "tcp://", 6))
        endpoint += 6;
    jb_net_error = "Invalid address. Use HOST:PORT or udp://HOST:PORT.";
    if (!Endpoint(endpoint, host, &port))
        return 0;
#ifdef _WIN32
    jb_net_error = "Could not initialize Winsock.";
    if (WSAStartup(MAKEWORD(2, 2), &winsock) != 0)
        return 0;
    jb_winsock = 1;
#endif
    memset(&hints, 0, sizeof hints);
    hints.ai_family = AF_UNSPEC;
    hints.ai_socktype = jb_udp ? SOCK_DGRAM : SOCK_STREAM;
    hints.ai_protocol = jb_udp ? IPPROTO_UDP : IPPROTO_TCP;
    hints.ai_flags = AI_NUMERICSERV;
    jb_net_error = "Could not find the server address.";
    if (getaddrinfo(host, port, &hints, &addresses) != 0) {
        Net_Close();
        return 0;
    }
    start = Platform_Ticks();
    for (address = addresses; address; address = address->ai_next) {
        unsigned elapsed = Platform_Ticks() - start;

        if (elapsed >= 4000u)
            break;
        jb_socket = ConnectAddress(address, 4000u - elapsed);
        if (jb_socket != NET_INVALID)
            break;
    }
    freeaddrinfo(addresses);
    jb_net_error = "Could not connect to the server.";
    if (jb_socket == NET_INVALID) {
        Net_Close();
        return 0;
    }
    jb_received_tick = Platform_Ticks();
    jb_sent_tick = jb_received_tick - NET_INTERVAL;
    jb_received = 0;
    jb_sent = NET_SAMPLE;
    jb_udp_sent = jb_udp_received = 0;
    jb_previous = jb_room;
    return 1;
}

static void WriteNumber(unsigned char *bytes, uint32_t value, int length)
{
    int index;

    for (index = 0; index < length; index++, value >>= 8)
        bytes[index] = (unsigned char)value;
}

static uint32_t ReadNumber(const unsigned char *bytes, int length)
{
    uint32_t value = 0;

    while (length > 0)
        value = (value << 8) | bytes[--length];
    return value;
}

static int Signed16(const unsigned char *bytes)
{
    int value = (int)ReadNumber(bytes, 2);

    return value >= 32768 ? value - 65536 : value;
}

static int Snapshot(const unsigned char *input, unsigned ticks)
{
    jb_net_room room;
    uint32_t row_max = (JB_LEVEL_LAST_ROW + 2) * NET_SCALE;
    int slot;

    if (memcmp(input, jb_magic, sizeof jb_magic) || input[4] >= JB_NET_SLOTS ||
        input[5] > JB_NET_RESULTS || input[6] >= JB_LEVEL_N || input[7])
        return 0;
    room.slot = input[4];
    room.phase = input[5];
    room.level = input[6];
    room.round = ReadNumber(input + 8, 4);
    room.clock_ms = ReadNumber(input + 12, 4);
    if (room.clock_ms > 480000u)
        return 0;
    for (slot = 0; slot < JB_NET_SLOTS; slot++) {
        const unsigned char *sample = input + 16 + slot * 12;
        jb_net_peer *peer = &room.peers[slot];
        uint32_t row = ReadNumber(sample + 4, 4);
        int lateral = Signed16(sample), height = Signed16(sample + 2);

        if (lateral < -4096 || lateral > 4096 || height < -8192 || height > 4096 ||
            row > row_max || sample[8] >= JB_BALL_FRAMES || sample[9] > 3 ||
            sample[10] > JB_NET_SLOTS || sample[11])
            return 0;
        peer->lateral = (float)lateral / NET_SCALE;
        peer->height = (float)height / NET_SCALE;
        peer->row = (float)row / NET_SCALE;
        peer->frame = sample[8];
        peer->flags = sample[9];
        peer->place = sample[10];
    }
    if (!(room.peers[room.slot].flags & JB_NET_ONLINE))
        return 0;
    jb_previous = jb_room;
    jb_room = room;
    jb_received_tick = ticks;
    return 1;
}

static int Quantize(float value, int lower, int upper)
{
    float scaled = value * NET_SCALE;

    if (!(scaled >= lower))
        return lower;
    if (scaled > upper)
        return upper;
    return (int)scaled;
}

static void Sample(unsigned char *output, uint32_t round, const jb_player_state *player)
{
    memset(output, 0, NET_SAMPLE);
    memcpy(output, jb_magic, sizeof jb_magic);
    if (!player)
        return;
    WriteNumber(output + 4, round, 4);
    WriteNumber(output + 8, (uint32_t)Quantize(player->ball_x, -4096, 4096), 2);
    WriteNumber(output + 10, (uint32_t)Quantize(player->ball_y, -8192, 4096), 2);
    WriteNumber(output + 12, (uint32_t)Quantize(player->ball_row, 0, (JB_LEVEL_LAST_ROW + 2) * NET_SCALE), 4);
    output[16] = (unsigned char)((unsigned)player->spin / 32u % JB_BALL_FRAMES);
    output[17] = 1;
}

static int ResponsePending(unsigned ticks)
{
    if (ticks - jb_received_tick < NET_TIMEOUT)
        return 1;
    jb_net_error = "The server did not respond.";
    return 0;
}

static int PumpTcp(unsigned ticks, uint32_t round, const jb_player_state *player)
{
    int reads;

    for (reads = 0; reads < 8; reads++) {
        int bytes = (int)recv(jb_socket, (char *)jb_input + jb_received, NET_SNAPSHOT - jb_received, 0);

        if (bytes <= 0) {
            if (bytes < 0 && WouldBlock())
                break;
            return 0;
        }
        jb_received += bytes;
        if (jb_received == NET_SNAPSHOT) {
            if (!Snapshot(jb_input, ticks)) {
                jb_net_error = "Incompatible multiplayer server.";
                return 0;
            }
            jb_received = 0;
        }
    }
    if (!ResponsePending(ticks))
        return 0;
    if (jb_sent == NET_SAMPLE && ticks - jb_sent_tick >= NET_INTERVAL) {
        Sample(jb_output, round, player);
        jb_sent = 0;
        jb_sent_tick = ticks;
    }
    if (jb_sent < NET_SAMPLE) {
        int bytes = (int)send(jb_socket, (const char *)jb_output + jb_sent,
                              NET_SAMPLE - jb_sent, NET_SEND_FLAGS);

        if (bytes < 0)
            return WouldBlock();
        if (!bytes)
            return 0;
        jb_sent += bytes;
    }
    return 1;
}

static int NewerSequence(uint32_t sequence, uint32_t previous)
{
    uint32_t distance = sequence - previous;

    return distance != 0 && distance < 0x80000000u;
}

static int PumpUdp(unsigned ticks, uint32_t round, const jb_player_state *player)
{
    unsigned char packet[NET_UDP_SIZE + 1];
    int reads;

    for (reads = 0; reads < 8; reads++) {
        int bytes = (int)recv(jb_socket, (char *)packet, sizeof packet, 0);
        uint32_t sequence;

        if (bytes < 0) {
            if (WouldBlock())
                break;
            if (UdpRetry())
                continue;
            return 0;
        }
        if (bytes != NET_UDP_SIZE || memcmp(packet, jb_udp_magic, sizeof jb_udp_magic))
            continue;
        sequence = ReadNumber(packet + 4, 4);
        if (NewerSequence(sequence, jb_udp_received) && !NewerSequence(sequence, jb_udp_sent) &&
            Snapshot(packet + NET_UDP_HEADER, ticks))
            jb_udp_received = sequence;
    }
    if (!ResponsePending(ticks))
        return 0;
    if (ticks - jb_sent_tick >= NET_INTERVAL) {
        uint32_t sequence = jb_udp_sent + 1u;
        int bytes;

        memset(packet, 0, NET_UDP_SIZE);
        memcpy(packet, jb_udp_magic, sizeof jb_udp_magic);
        WriteNumber(packet + 4, sequence, 4);
        Sample(packet + NET_UDP_HEADER, round, player);
        jb_sent_tick = ticks;
        bytes = (int)send(jb_socket, (const char *)packet, NET_UDP_SIZE, NET_SEND_FLAGS);
        if (bytes == NET_UDP_SIZE)
            jb_udp_sent = sequence;
        else if (bytes >= 0 || (!WouldBlock() && !UdpRetry()))
            return 0;
    }
    return 1;
}

int Net_Pump(unsigned ticks, uint32_t round, const jb_player_state *player)
{
    jb_net_error = "Disconnected from the server.";
    return jb_udp ? PumpUdp(ticks, round, player) : PumpTcp(ticks, round, player);
}

const jb_net_room *Net_Room(void)
{
    return &jb_room;
}

jb_net_peer Net_Peer(int slot, unsigned ticks)
{
    jb_net_peer peer = jb_room.peers[slot];
    const jb_net_peer *previous = &jb_previous.peers[slot];
    float amount = (float)(ticks - jb_received_tick) / NET_INTERVAL;

    if (amount < 1.0f && jb_room.round == jb_previous.round && jb_room.phase == jb_previous.phase &&
        previous->flags == (JB_NET_ONLINE | JB_NET_ACTIVE) && peer.flags == previous->flags &&
        peer.row >= previous->row - 1.0f && peer.row <= previous->row + 2.0f) {
        peer.lateral = previous->lateral + amount * (peer.lateral - previous->lateral);
        peer.height = previous->height + amount * (peer.height - previous->height);
        peer.row = previous->row + amount * (peer.row - previous->row);
    }
    return peer;
}
