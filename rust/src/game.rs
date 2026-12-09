use crate::bitmap::Bitmap;

pub const COLUMNS: usize = 16;
pub const ROWS: usize = 1020;
pub const LEVELS: usize = 3;
pub const FINISH_ROW: i32 = 1023;
pub const STEPS_PER_SECOND: u32 = 200;
pub const STEP_SECONDS: f32 = 1.0 / STEPS_PER_SECOND as f32;
const JUMP_SPEED: f32 = 10.0;
const GRAVITY: f32 = 20.0;

const MAPS: [&[u8]; LEVELS] = [
    include_bytes!("../../BITMAP/309.bmp"),
    include_bytes!("../../BITMAP/333.bmp"),
    include_bytes!("../../BITMAP/334.bmp"),
];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Theme {
    Ice,
    Desert,
    Grass,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tile {
    Gap,
    Road,
    Checkpoint,
}

pub struct Level {
    pub index: usize,
    pub theme: Theme,
    tiles: Vec<[Tile; COLUMNS]>,
    checkpoints: Vec<(i32, i32)>,
}

impl Level {
    pub fn original(index: usize) -> Self {
        let map = Bitmap::decode(MAPS[index]).expect("invalid embedded level bitmap");
        assert_eq!(map.width, COLUMNS);
        assert!(map.height >= ROWS);
        let mut checkpoints = Vec::new();
        let tiles = (0..ROWS)
            .map(|row| {
                std::array::from_fn(|col| match map.get(col, row) {
                    [255, 255, 255] => Tile::Gap,
                    [255, 0, 0] => {
                        checkpoints.push((row as i32, col as i32));
                        Tile::Checkpoint
                    }
                    _ => Tile::Road,
                })
            })
            .collect();
        Self {
            index,
            theme: [Theme::Ice, Theme::Desert, Theme::Grass][index],
            tiles,
            checkpoints,
        }
    }

    pub fn tile(&self, row: i32, col: i32) -> Tile {
        self.tiles
            .get(row as usize)
            .and_then(|line| line.get(col as usize))
            .copied()
            .unwrap_or(Tile::Gap)
    }

    pub fn checkpoints(&self) -> &[(i32, i32)] {
        &self.checkpoints
    }
}

#[derive(Clone, Copy, Default)]
pub struct Controls {
    pub left: bool,
    pub right: bool,
    pub up: bool,
    pub down: bool,
    pub jump: bool,
}

#[derive(Clone, Copy, Default)]
pub struct StepEvents {
    pub landed: bool,
    pub fell: bool,
    pub respawned: bool,
    pub finished: bool,
}

pub struct Player {
    pub x: f32,
    pub y: f32,
    pub row: f32,
    pub velocity_x: f32,
    pub velocity_y: f32,
    pub velocity_z: f32,
    pub spin: i32,
    pub falling: bool,
    previous_x: f32,
    jump_buffered: bool,
}

impl Player {
    fn spawn(level: &Level, lost_at: i32) -> Self {
        let checkpoint = if lost_at > 70 {
            level
                .checkpoints()
                .iter()
                .rev()
                .find(|&&(row, _)| row < lost_at - 20)
                .copied()
        } else {
            None
        };
        Self::at_spawn(checkpoint)
    }

    fn checkpoint_row(row: i32) -> f32 {
        row as f32 - 0.2
    }

    fn at_spawn(checkpoint: Option<(i32, i32)>) -> Self {
        let (x, row) = checkpoint.map_or((0.0, 0.0), |(row, col)| {
            (7.5 - col as f32, Self::checkpoint_row(row))
        });
        Self {
            x,
            y: 5.0,
            row,
            velocity_x: 0.0,
            velocity_y: -1.0,
            velocity_z: 0.0,
            spin: 0,
            falling: false,
            previous_x: x,
            jump_buffered: false,
        }
    }

    fn step(
        &mut self,
        level: &Level,
        input: Controls,
        auto_jump: bool,
        air_jumps: bool,
    ) -> StepEvents {
        let mut events = StepEvents::default();
        if self.falling {
            self.velocity_y = -11.0;
            self.y += self.velocity_y * STEP_SECONDS;
            if self.y < -20.0 {
                *self = Self::spawn(level, self.row as i32);
                events.respawned = true;
            }
        }
        if !self.falling {
            if input.jump {
                if self.velocity_y == 0.0 || air_jumps {
                    self.velocity_y = JUMP_SPEED;
                    if air_jumps {
                        self.jump_buffered = false;
                    }
                } else {
                    self.jump_buffered = true;
                }
            }
            let accel = 7.0 * STEP_SECONDS;
            match (input.left, input.right) {
                (true, false) => self.velocity_x += 2.0 * accel,
                (false, true) => self.velocity_x -= 2.0 * accel,
                (false, false) => {
                    self.velocity_x =
                        self.velocity_x.signum() * (self.velocity_x.abs() - accel).max(0.0);
                }
                (true, true) => {}
            }
            if input.up {
                self.velocity_z += accel;
            }
            if input.down {
                self.velocity_z -= if self.velocity_z >= 0.0 {
                    2.0 * accel
                } else {
                    accel
                };
            }
            self.row += self.velocity_z * STEP_SECONDS;
            self.x = (self.x + self.velocity_x * STEP_SECONDS).clamp(-16.0, 16.0);
            self.y += self.velocity_y * STEP_SECONDS;

            let probe_row = (f64::from(self.row) + 0.58) as i32;
            let column_offset =
                (self.previous_x + if self.previous_x > 0.0 { 1.0 } else { 0.0 }) as i32;
            let probe_col = 8 - column_offset;
            if level.tile(probe_row, probe_col) == Tile::Gap && self.y <= 0.0 {
                if auto_jump && self.y == 0.0 {
                    self.velocity_y = JUMP_SPEED;
                } else {
                    self.falling = true;
                    events.fell = true;
                }
            }
            if self.y < 0.0 {
                events.landed = true;
                self.y = 0.0;
                self.velocity_y = if self.jump_buffered { JUMP_SPEED } else { 0.0 };
                self.jump_buffered = false;
            }
            self.previous_x = self.x;
            if self.velocity_y != 0.0 {
                self.velocity_y -= GRAVITY * STEP_SECONDS;
            }
            if self.row < 0.0 {
                self.row = 0.0;
                self.velocity_z = 0.0;
            }
        }
        self.spin =
            ((self.spin as f32 + self.velocity_z * STEP_SECONDS * 350.0) as i32).rem_euclid(576);
        events
    }
}

pub struct Run {
    pub level: Level,
    pub player: Player,
    pub auto_jump: bool,
    pub air_jumps: bool,
    ticks: u32,
    finish_ticks: Option<u32>,
    jump_pending: bool,
}

impl Run {
    pub fn new(level: usize, auto_jump: bool) -> Self {
        let level = Level::original(level);
        let player = Player::spawn(&level, 0);
        Self {
            level,
            player,
            auto_jump,
            air_jumps: false,
            ticks: 0,
            finish_ticks: None,
            jump_pending: false,
        }
    }

    pub fn step(&mut self, mut controls: Controls) -> StepEvents {
        if let Some(remaining) = &mut self.finish_ticks {
            *remaining = remaining.saturating_sub(1);
            if *remaining == 0 {
                return StepEvents {
                    finished: true,
                    ..StepEvents::default()
                };
            }
            return StepEvents::default();
        }
        self.ticks += 1;
        self.jump_pending |= controls.jump;
        if self.ready() {
            return StepEvents::default();
        }
        controls.jump = std::mem::take(&mut self.jump_pending);
        let events = self
            .player
            .step(&self.level, controls, self.auto_jump, self.air_jumps);
        if self.player.row as i32 >= FINISH_ROW {
            self.finish_ticks = Some(STEPS_PER_SECOND);
        }
        events
    }

    pub fn ready(&self) -> bool {
        self.ticks <= STEPS_PER_SECOND
    }

    pub fn next_checkpoint(&self) -> Option<(i32, i32)> {
        self.level
            .checkpoints()
            .iter()
            .copied()
            .find(|&(row, _)| Player::checkpoint_row(row) > self.player.row)
    }

    pub fn warp_to_next_checkpoint(&mut self) -> bool {
        let Some(checkpoint) = self.next_checkpoint() else {
            return false;
        };
        self.player = Player::at_spawn(Some(checkpoint));
        self.jump_pending = false;
        true
    }

    pub fn clearing(&self) -> bool {
        self.finish_ticks.is_some_and(|remaining| remaining > 0)
    }

    pub fn elapsed_secs(&self) -> u32 {
        self.ticks.saturating_sub(STEPS_PER_SECOND) / STEPS_PER_SECOND
    }

    pub fn animation_ms(&self) -> u32 {
        self.ticks * (1000 / STEPS_PER_SECOND)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn original_maps_have_checkpoints_and_gaps() {
        for index in 0..LEVELS {
            let level = Level::original(index);
            assert!(!level.checkpoints().is_empty());
            assert!(level.tiles.iter().any(|row| row.contains(&Tile::Gap)));
            assert!(level.tiles.iter().any(|row| row.contains(&Tile::Road)));
            for &(row, col) in level.checkpoints() {
                assert_eq!(level.tile(row, col), Tile::Checkpoint);
            }
            assert_eq!(level.tile(ROWS as i32, 8), Tile::Gap);
        }
    }

    #[test]
    fn forward_acceleration_coasts_and_down_brakes() {
        let mut run = Run::new(0, true);
        for _ in 0..STEPS_PER_SECOND {
            run.step(Controls {
                up: true,
                ..Controls::default()
            });
        }
        assert_eq!(run.player.row, 0.0);
        for _ in 0..100 {
            run.step(Controls {
                up: true,
                ..Controls::default()
            });
        }
        let speed = run.player.velocity_z;
        assert!((speed - 3.5).abs() < 0.001);
        let row = run.player.row;
        run.step(Controls::default());
        assert!(run.player.row > row);
        assert_eq!(run.player.velocity_z, speed);
        run.step(Controls {
            down: true,
            ..Controls::default()
        });
        assert!(run.player.velocity_z < speed);
    }

    #[test]
    fn a_buffered_jump_fires_on_landing() {
        let level = Level::original(0);
        let mut player = Player::spawn(&level, 0);
        player.step(
            &level,
            Controls {
                jump: true,
                ..Controls::default()
            },
            false,
            false,
        );
        for _ in 0..200 {
            if player
                .step(&level, Controls::default(), false, false)
                .landed
            {
                assert!(player.velocity_y > 9.0);
                return;
            }
        }
        panic!("ball did not land");
    }

    #[test]
    fn respawn_uses_last_checkpoint_behind_camera() {
        let level = Level::original(0);
        let &(row, col) = level.checkpoints().last().unwrap();
        let mut player = Player::spawn(&level, 0);
        player.falling = true;
        player.row = row as f32 + 21.0;
        player.y = -19.99;
        assert!(
            player
                .step(&level, Controls::default(), true, false)
                .respawned
        );
        assert!((player.row - (row as f32 - 0.2)).abs() < 0.001);
        assert_eq!(player.x, 7.5 - col as f32);
        assert!(!player.falling);
    }

    #[test]
    fn air_jumps_are_opt_in() {
        let mut run = Run::new(0, false);
        run.ticks = STEPS_PER_SECOND;
        let jump = Controls {
            jump: true,
            ..Controls::default()
        };
        assert!(!run.air_jumps);
        run.step(jump);
        assert!(run.player.velocity_y < 0.0);
        run.air_jumps = true;
        run.step(jump);
        assert!(run.player.velocity_y > 9.0);
        assert!(!run.player.jump_buffered);
    }

    #[test]
    fn warping_advances_through_checkpoints_and_lands_on_the_track() {
        for index in 0..LEVELS {
            let mut run = Run::new(index, false);
            run.ticks = STEPS_PER_SECOND + 1;
            let mut last_row = run.player.row;
            while let Some((row, col)) = run.next_checkpoint() {
                let time = run.animation_ms();
                assert!(run.warp_to_next_checkpoint());
                assert_eq!(run.animation_ms(), time);
                assert!(run.player.row > last_row);
                assert_eq!(run.player.row, Player::checkpoint_row(row));
                assert_eq!(run.player.x, 7.5 - col as f32);
                last_row = run.player.row;
                for _ in 0..STEPS_PER_SECOND {
                    assert!(!run.step(Controls::default()).fell);
                }
                assert_eq!(run.player.y, 0.0);
            }
            assert!(last_row > 0.0);
            assert!(!run.warp_to_next_checkpoint());
        }
    }

    #[test]
    fn reaching_the_finish_waits_before_signalling_completion() {
        let mut run = Run::new(0, true);
        run.ticks = STEPS_PER_SECOND;
        run.player.row = FINISH_ROW as f32 - 0.05;
        run.player.velocity_z = 20.0;
        assert!(!run.step(Controls::default()).finished);
        assert!(run.clearing());
        for _ in 1..STEPS_PER_SECOND {
            assert!(!run.step(Controls::default()).finished);
        }
        assert!(run.step(Controls::default()).finished);
    }
}
