use std::io::{self, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream, UdpSocket};
use std::process::ExitCode;
use std::time::{Duration, Instant};

use jumpyball_rust::game::{FINISH_ROW, LEVELS};

const MAGIC: &[u8; 4] = b"JBM\x01";
const SLOTS: usize = 8;
const SAMPLE_SIZE: usize = 20;
const SNAPSHOT_SIZE: usize = 16 + SLOTS * 12;
const UDP_MAGIC: &[u8; 4] = b"JBU\x01";
const UDP_HEADER: usize = 8;
const UDP_SIZE: usize = UDP_HEADER + SNAPSHOT_SIZE;
const TICK: Duration = Duration::from_millis(50);
const TIMEOUT: Duration = Duration::from_secs(5);
const COUNTDOWN: u32 = 3_000;
const RACE_LIMIT: u32 = 480_000;
const RESULTS: u32 = 8_000;
const SCALE: u32 = 256;

#[derive(Clone, Copy, Default)]
struct Position {
    lateral: i16,
    height: i16,
    row: u32,
    frame: u8,
}

struct Sample {
    round: u32,
    running: bool,
    position: Position,
}

impl Sample {
    fn decode(packet: &[u8; SAMPLE_SIZE]) -> Option<Self> {
        let position = Position {
            lateral: i16::from_le_bytes(packet[8..10].try_into().ok()?),
            height: i16::from_le_bytes(packet[10..12].try_into().ok()?),
            row: u32::from_le_bytes(packet[12..16].try_into().ok()?),
            frame: packet[16],
        };
        if &packet[..4] != MAGIC
            || !(-4096..=4096).contains(&position.lateral)
            || !(-8192..=4096).contains(&position.height)
            || position.row > (FINISH_ROW as u32 + 1) * SCALE
            || position.frame >= 9
            || packet[17] > 1
            || packet[18..] != [0, 0]
        {
            return None;
        }
        Some(Self {
            round: u32::from_le_bytes(packet[4..8].try_into().ok()?),
            running: packet[17] != 0,
            position,
        })
    }
}

#[derive(Clone, Copy, Default)]
struct Racer {
    online: bool,
    active: bool,
    place: u8,
    position: Position,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
enum Phase {
    Lobby,
    Countdown,
    Racing,
    Results,
}

struct Room {
    level: u8,
    round: u32,
    phase: Phase,
    phase_start: u32,
    finished: u8,
    racers: [Racer; SLOTS],
}

impl Room {
    fn new(level: u8) -> Self {
        Self {
            level,
            round: 0,
            phase: Phase::Lobby,
            phase_start: 0,
            finished: 0,
            racers: [Racer::default(); SLOTS],
        }
    }

    fn receive(&mut self, slot: usize, sample: Sample) {
        let racer = &mut self.racers[slot];
        racer.online = true;
        if self.phase == Phase::Racing
            && racer.active
            && racer.place == 0
            && sample.running
            && sample.round == self.round
        {
            racer.position = sample.position;
            if racer.position.row >= FINISH_ROW as u32 * SCALE {
                self.finished += 1;
                racer.place = self.finished;
            }
        }
    }

    fn update(&mut self, now: u32) {
        let elapsed = now.wrapping_sub(self.phase_start);
        let online = self.racers.iter().filter(|racer| racer.online).count();
        let next = match self.phase {
            Phase::Lobby if online >= 2 => {
                self.round = self.round.wrapping_add(1);
                self.finished = 0;
                for racer in &mut self.racers {
                    *racer = Racer {
                        online: racer.online,
                        ..Racer::default()
                    };
                }
                Phase::Countdown
            }
            Phase::Countdown if online < 2 => Phase::Lobby,
            Phase::Countdown if elapsed >= COUNTDOWN => {
                for racer in &mut self.racers {
                    racer.active = racer.online;
                }
                Phase::Racing
            }
            Phase::Racing
                if elapsed >= RACE_LIMIT
                    || !self
                        .racers
                        .iter()
                        .any(|racer| racer.active && racer.place == 0) =>
            {
                Phase::Results
            }
            Phase::Results if elapsed >= RESULTS => Phase::Lobby,
            _ => return,
        };
        self.phase = next;
        self.phase_start = now;
    }

    fn snapshot(&self, slot: usize, now: u32) -> [u8; SNAPSHOT_SIZE] {
        let elapsed = now.wrapping_sub(self.phase_start);
        let clock = match self.phase {
            Phase::Lobby => 0,
            Phase::Countdown => COUNTDOWN.saturating_sub(elapsed),
            Phase::Racing => elapsed.min(RACE_LIMIT),
            Phase::Results => RESULTS.saturating_sub(elapsed),
        };
        let mut packet = [0; SNAPSHOT_SIZE];
        packet[..4].copy_from_slice(MAGIC);
        packet[4] = slot as u8;
        packet[5] = self.phase as u8;
        packet[6] = self.level;
        packet[8..12].copy_from_slice(&self.round.to_le_bytes());
        packet[12..16].copy_from_slice(&clock.to_le_bytes());
        for (sample, racer) in packet[16..].chunks_exact_mut(12).zip(self.racers) {
            sample[..2].copy_from_slice(&racer.position.lateral.to_le_bytes());
            sample[2..4].copy_from_slice(&racer.position.height.to_le_bytes());
            sample[4..8].copy_from_slice(&racer.position.row.to_le_bytes());
            sample[8] = racer.position.frame;
            sample[9] = u8::from(racer.online) | (u8::from(racer.active) << 1);
            sample[10] = racer.place;
        }
        packet
    }
}

struct TcpConnection {
    stream: TcpStream,
    input: [u8; SAMPLE_SIZE],
    received: usize,
    output: [u8; SNAPSHOT_SIZE],
    sent: usize,
    last_input: Instant,
    last_output: Instant,
}

impl TcpConnection {
    fn open(stream: TcpStream, now: Instant) -> io::Result<Self> {
        stream.set_nonblocking(true)?;
        stream.set_nodelay(true)?;
        Ok(Self {
            stream,
            input: [0; SAMPLE_SIZE],
            received: 0,
            output: [0; SNAPSHOT_SIZE],
            sent: SNAPSHOT_SIZE,
            last_input: now,
            last_output: now,
        })
    }

    fn read(&mut self, room: &mut Room, slot: usize, now: Instant) -> bool {
        for _ in 0..4 {
            match self.stream.read(&mut self.input[self.received..]) {
                Ok(0) => return false,
                Ok(bytes) => self.received += bytes,
                Err(error) if error.kind() == io::ErrorKind::WouldBlock => break,
                Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
                Err(_) => return false,
            }
            if self.received == SAMPLE_SIZE {
                let Some(sample) = Sample::decode(&self.input) else {
                    return false;
                };
                room.receive(slot, sample);
                self.last_input = now;
                self.received = 0;
            }
        }
        now.duration_since(self.last_input) < TIMEOUT
    }

    fn write(&mut self, room: &Room, slot: usize, now: Instant, clock: u32) -> bool {
        if !room.racers[slot].online {
            return true;
        }
        if self.sent == SNAPSHOT_SIZE {
            self.output = room.snapshot(slot, clock);
            self.sent = 0;
        }
        match self.stream.write(&self.output[self.sent..]) {
            Ok(0) => return false,
            Ok(bytes) => {
                self.sent += bytes;
                self.last_output = now;
            }
            Err(error)
                if matches!(
                    error.kind(),
                    io::ErrorKind::WouldBlock | io::ErrorKind::Interrupted
                ) => {}
            Err(_) => return false,
        }
        now.duration_since(self.last_output) < TIMEOUT
    }
}

struct UdpPeer {
    address: SocketAddr,
    sequence: u32,
    last_input: Instant,
    reply: bool,
}

enum Connection {
    Tcp(TcpConnection),
    Udp(UdpPeer),
}

fn newer_sequence(sequence: u32, previous: u32) -> bool {
    (1..1 << 31).contains(&sequence.wrapping_sub(previous))
}

fn udp_poll(packet: &[u8]) -> Option<(u32, Sample)> {
    if packet.len() != UDP_SIZE || &packet[..4] != UDP_MAGIC {
        return None;
    }
    let sequence = u32::from_le_bytes(packet[4..UDP_HEADER].try_into().ok()?);
    let sample = Sample::decode(
        packet[UDP_HEADER..UDP_HEADER + SAMPLE_SIZE]
            .try_into()
            .ok()?,
    )?;
    Some((sequence, sample))
}

fn receive_udp(
    socket: &UdpSocket,
    connections: &mut [Option<Connection>; SLOTS],
    room: &mut Room,
    now: Instant,
) {
    let mut packet = [0; UDP_SIZE + 1];
    for _ in 0..SLOTS * 4 {
        let (size, address) = match socket.recv_from(&mut packet) {
            Ok(datagram) => datagram,
            Err(error)
                if error.kind() == io::ErrorKind::Interrupted
                    || (cfg!(windows) && matches!(error.raw_os_error(), Some(10040 | 10054))) =>
            {
                continue;
            }
            Err(_) => break,
        };
        let Some((sequence, sample)) = udp_poll(&packet[..size]) else {
            continue;
        };
        let slot = connections.iter().position(|connection| {
            matches!(connection, Some(Connection::Udp(peer)) if peer.address == address)
        });
        if let Some(slot) = slot {
            if let Some(Connection::Udp(peer)) = &mut connections[slot] {
                if !newer_sequence(sequence, peer.sequence) {
                    continue;
                }
                peer.sequence = sequence;
                peer.last_input = now;
                peer.reply = true;
            }
            room.receive(slot, sample);
        } else if let Some(slot) = connections.iter().position(Option::is_none) {
            connections[slot] = Some(Connection::Udp(UdpPeer {
                address,
                sequence,
                last_input: now,
                reply: true,
            }));
            room.receive(slot, sample);
        }
    }
}

fn serve(listener: TcpListener, udp: UdpSocket, level: u8) -> io::Result<()> {
    listener.set_nonblocking(true)?;
    udp.set_nonblocking(true)?;
    let start = Instant::now();
    let mut room = Room::new(level);
    let mut connections: [Option<Connection>; SLOTS] = std::array::from_fn(|_| None);
    loop {
        let tick = Instant::now();
        let clock = tick.duration_since(start).as_millis() as u32;
        for _ in 0..SLOTS {
            match listener.accept() {
                Ok((stream, _)) => {
                    if let Some(slot) = connections.iter().position(Option::is_none) {
                        connections[slot] =
                            TcpConnection::open(stream, tick).ok().map(Connection::Tcp);
                    }
                }
                Err(error) if error.kind() == io::ErrorKind::WouldBlock => break,
                Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
                Err(error) => return Err(error),
            }
        }
        for (slot, connection) in connections.iter_mut().enumerate() {
            let expired = match connection {
                Some(Connection::Tcp(client)) => !client.read(&mut room, slot, tick),
                Some(Connection::Udp(peer)) => tick.duration_since(peer.last_input) >= TIMEOUT,
                None => false,
            };
            if expired {
                *connection = None;
                room.racers[slot] = Racer::default();
            }
        }
        receive_udp(&udp, &mut connections, &mut room, tick);
        room.update(clock);
        for (slot, connection) in connections.iter_mut().enumerate() {
            let disconnected = match connection {
                Some(Connection::Tcp(client)) => !client.write(&room, slot, tick, clock),
                Some(Connection::Udp(peer)) if peer.reply => {
                    let mut packet = [0; UDP_SIZE];
                    packet[..4].copy_from_slice(UDP_MAGIC);
                    packet[4..UDP_HEADER].copy_from_slice(&peer.sequence.to_le_bytes());
                    packet[UDP_HEADER..].copy_from_slice(&room.snapshot(slot, clock));
                    let _ = udp.send_to(&packet, peer.address);
                    peer.reply = false;
                    false
                }
                _ => false,
            };
            if disconnected {
                *connection = None;
                room.racers[slot] = Racer::default();
            }
        }
        std::thread::sleep(TICK.saturating_sub(tick.elapsed()));
    }
}

fn main() -> ExitCode {
    let mut address = "127.0.0.1:28740".to_owned();
    let mut level = 1;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--bind" => {
                if let Some(value) = args.next() {
                    address = value;
                    continue;
                }
            }
            "--level" => {
                if let Some(value) = args
                    .next()
                    .and_then(|value| value.parse::<usize>().ok())
                    .filter(|value| (1..=LEVELS).contains(value))
                {
                    level = value;
                    continue;
                }
            }
            "--help" | "-h" => {
                println!("jumpyball-server [--bind ADDRESS:PORT] [--level 1|2|3]");
                return ExitCode::SUCCESS;
            }
            _ => {}
        }
        eprintln!("Invalid option: {arg}. Use --help for usage.");
        return ExitCode::FAILURE;
    }
    let result = TcpListener::bind(&address).and_then(|listener| {
        let address = listener.local_addr()?;
        let udp = UdpSocket::bind(address)?;
        println!("JumpyBall listening on {address} (TCP/UDP, track {level})");
        serve(listener, udp, (level - 1) as u8)
    });
    if let Err(error) = result {
        eprintln!("JumpyBall server: {error}");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(round: u32, row: u32) -> Sample {
        Sample {
            round,
            running: true,
            position: Position {
                row: row * SCALE,
                ..Position::default()
            },
        }
    }

    #[test]
    fn countdown_needs_two_connected_players() {
        let mut room = Room::new(0);
        room.receive(0, sample(0, 0));
        room.update(0);
        assert_eq!(room.phase, Phase::Lobby);
        room.receive(1, sample(0, 0));
        room.update(100);
        assert_eq!(room.phase, Phase::Countdown);
        assert_eq!(room.snapshot(1, 200)[12..16], 2900u32.to_le_bytes());
        room.racers[1] = Racer::default();
        room.update(100 + COUNTDOWN);
        assert_eq!(room.phase, Phase::Lobby);
    }

    #[test]
    fn race_orders_finishes_and_queues_late_joiners() {
        let mut room = Room::new(2);
        room.receive(0, sample(0, 0));
        room.receive(1, sample(0, 0));
        room.update(0);
        room.update(COUNTDOWN);
        assert_eq!(room.phase, Phase::Racing);
        let finish = FINISH_ROW as u32;
        room.receive(2, sample(room.round, finish));
        room.receive(1, sample(room.round - 1, finish));
        assert_eq!(room.racers[1].place, 0);
        assert!(!room.racers[2].active);
        room.receive(1, sample(room.round, finish));
        room.receive(0, sample(room.round, finish));
        assert_eq!(room.racers[1].place, 1);
        assert_eq!(room.racers[0].place, 2);
        room.update(COUNTDOWN + 1);
        assert_eq!(room.phase, Phase::Results);
        room.update(COUNTDOWN + 1 + RESULTS);
        room.update(COUNTDOWN + 1 + RESULTS + 50);
        assert_eq!(room.phase, Phase::Countdown);
        assert_eq!(room.finished, 0);
        assert_eq!(room.racers[0].place, 0);
    }

    #[test]
    fn validates_sample_version_and_bounds() {
        let mut packet = [0; SAMPLE_SIZE];
        assert!(Sample::decode(&packet).is_none());
        packet[..4].copy_from_slice(MAGIC);
        assert!(Sample::decode(&packet).is_some());
        packet[16] = 9;
        assert!(Sample::decode(&packet).is_none());
        packet[16] = 0;
        packet[12..16].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(Sample::decode(&packet).is_none());
    }

    #[test]
    fn udp_polls_match_reply_size_and_use_wrapping_sequences() {
        let mut packet = [0; UDP_SIZE + 1];
        packet[..4].copy_from_slice(UDP_MAGIC);
        packet[4..UDP_HEADER].copy_from_slice(&7u32.to_le_bytes());
        packet[UDP_HEADER..UDP_HEADER + 4].copy_from_slice(MAGIC);
        assert!(udp_poll(&packet).is_none());
        assert!(udp_poll(&packet[..UDP_HEADER + SAMPLE_SIZE]).is_none());
        assert_eq!(udp_poll(&packet[..UDP_SIZE]).unwrap().0, 7);
        assert!(newer_sequence(7, 6));
        assert!(!newer_sequence(7, 7));
        assert!(!newer_sequence(6, 7));
        assert!(newer_sequence(0, u32::MAX));
    }
}
