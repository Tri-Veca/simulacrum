//! Deterministic simulation clock.
//!
//! The clock is the heartbeat of the simulation. It advances in whole ticks;
//! gameplay systems react to ticks rather than to real frame time.

use bevy::prelude::*;

/// How many ticks of catch-up a single frame may process. Guards against large
/// jumps after a stall or a breakpoint so the simulation never lurches.
pub const MAX_TICKS_PER_FRAME: u64 = 8;

/// The authoritative simulation clock.
#[derive(Resource, Debug)]
pub struct GameTime {
    /// Total simulated seconds that have elapsed.
    pub elapsed_seconds: f64,
    /// Number of whole simulation ticks that have completed.
    pub tick: u64,
    /// How many simulated seconds make up a single tick.
    pub seconds_per_tick: f32,
    /// Whether the clock is paused.
    pub paused: bool,
    accumulator: f32,
}

impl Default for GameTime {
    fn default() -> Self {
        Self {
            elapsed_seconds: 0.0,
            tick: 0,
            seconds_per_tick: 5.0,
            paused: false,
            accumulator: 0.0,
        }
    }
}

impl GameTime {
    /// Pauses the clock.
    pub fn pause(&mut self) {
        self.paused = true;
    }

    /// Resumes the clock.
    pub fn resume(&mut self) {
        self.paused = false;
    }

    /// Restores the clock from a save, clearing any pending accumulator.
    pub fn restore(&mut self, tick: u64, elapsed_seconds: f64, seconds_per_tick: f32) {
        self.tick = tick;
        self.elapsed_seconds = elapsed_seconds;
        self.seconds_per_tick = seconds_per_tick.max(f32::EPSILON);
        self.accumulator = 0.0;
        self.paused = false;
    }
}

/// Advances the simulation clock from real frame time.
pub fn advance_game_time(real_time: Res<Time>, mut game_time: ResMut<GameTime>) {
    if game_time.paused {
        return;
    }

    let delta = real_time.delta_seconds();
    if delta <= 0.0 {
        return;
    }

    game_time.elapsed_seconds += delta as f64;
    game_time.accumulator += delta;

    let seconds_per_tick = game_time.seconds_per_tick.max(f32::EPSILON);
    let mut advanced = 0;
    while game_time.accumulator >= seconds_per_tick && advanced < MAX_TICKS_PER_FRAME {
        game_time.accumulator -= seconds_per_tick;
        game_time.tick += 1;
        advanced += 1;
    }

    // If we hit the catch-up cap, drop the backlog instead of spiralling.
    if advanced == MAX_TICKS_PER_FRAME {
        game_time.accumulator = game_time.accumulator.min(seconds_per_tick);
    }
}
