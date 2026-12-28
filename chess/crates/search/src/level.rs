//! Difficulty levels.
//!
//! A lower level looks less far ahead and misjudges positions by a bounded
//! amount. The error is fixed per position within a game, and smaller than the
//! value of a piece, so weak play comes from short sight and poor judgement
//! rather than from random moves.

use std::time::Duration;

use crate::search::Limits;

/// The full-strength level.
pub const MAX: u8 = 8;

pub struct Level {
    pub name: &'static str,
    pub depth: Option<u32>,
    pub noise: i32,
    /// Thinking time when no clock is running.
    pub movetime: Duration,
}

const fn level(name: &'static str, depth: Option<u32>, noise: i32, ms: u64) -> Level {
    Level {
        name,
        depth,
        noise,
        movetime: Duration::from_millis(ms),
    }
}

pub const LEVELS: [Level; MAX as usize] = [
    level("1 Beginner", Some(1), 120, 1_000),
    level("2 Novice", Some(1), 60, 1_000),
    level("3 Casual", Some(2), 50, 1_000),
    level("4 Intermediate", Some(3), 30, 1_000),
    level("5 Club", Some(4), 15, 2_000),
    level("6 Strong", Some(5), 0, 2_000),
    level("7 Expert", None, 0, 1_000),
    level("8 Maximum", None, 0, 5_000),
];

/// The settings for `number`, which is clamped to `1..=MAX`.
pub fn get(number: u8) -> &'static Level {
    &LEVELS[usize::from(number.clamp(1, MAX) - 1)]
}

/// Apply a level's handicap on top of any existing limits.
pub fn weaken(limits: &mut Limits, number: u8, seed: u64) {
    let level = get(number);
    if let Some(d) = level.depth {
        limits.depth = Some(limits.depth.map_or(d, |x| x.min(d)));
    }
    limits.noise = level.noise;
    limits.seed = seed;
}

/// Limits for one move at this level when there is no clock.
pub fn limits(number: u8, seed: u64) -> Limits {
    let mut l = Limits {
        hard_time: Some(get(number).movetime),
        ..Limits::default()
    };
    weaken(&mut l, number, seed);
    l
}
