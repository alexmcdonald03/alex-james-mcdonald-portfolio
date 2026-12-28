//! Compact move encoding and a fixed-capacity move list.

use crate::types::{PieceType, Square, square_name};

/// Packed as `from | to << 6 | flag << 12`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Move(u16);

impl Move {
    pub const QUIET: u16 = 0;
    pub const DOUBLE_PUSH: u16 = 1;
    pub const CASTLE_KING: u16 = 2;
    pub const CASTLE_QUEEN: u16 = 3;
    pub const CAPTURE: u16 = 4;
    pub const EN_PASSANT: u16 = 5;
    /// Promotion flags are `PROMOTION + (0..4 for N, B, R, Q)`, plus `CAPTURE`.
    pub const PROMOTION: u16 = 8;

    /// The "no move" value (a1a1), never produced by the generator.
    pub const NONE: Move = Move(0);

    #[inline]
    pub fn new(from: Square, to: Square, flag: u16) -> Move {
        Move(from as u16 | (to as u16) << 6 | flag << 12)
    }

    #[inline]
    pub fn from_sq(self) -> Square {
        (self.0 & 63) as Square
    }

    #[inline]
    pub fn to_sq(self) -> Square {
        ((self.0 >> 6) & 63) as Square
    }

    #[inline]
    pub fn flag(self) -> u16 {
        self.0 >> 12
    }

    #[inline]
    pub fn raw(self) -> u16 {
        self.0
    }

    #[inline]
    pub fn from_raw(raw: u16) -> Move {
        Move(raw)
    }

    #[inline]
    pub fn is_capture(self) -> bool {
        self.flag() & Move::CAPTURE != 0
    }

    #[inline]
    pub fn is_en_passant(self) -> bool {
        self.flag() == Move::EN_PASSANT
    }

    #[inline]
    pub fn is_castle(self) -> bool {
        matches!(self.flag(), Move::CASTLE_KING | Move::CASTLE_QUEEN)
    }

    #[inline]
    pub fn promotion(self) -> Option<PieceType> {
        (self.flag() & Move::PROMOTION != 0).then(|| PieceType::ALL[1 + (self.flag() & 3) as usize])
    }

    /// UCI long algebraic notation, e.g. `e2e4`, `e1g1`, `a7a8q`.
    pub fn to_uci(self) -> String {
        if self == Move::NONE {
            return "0000".to_string();
        }
        let mut s = square_name(self.from_sq()) + &square_name(self.to_sq());
        if let Some(p) = self.promotion() {
            s.push(p.to_char());
        }
        s
    }
}

impl std::fmt::Debug for Move {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.to_uci())
    }
}

impl std::fmt::Display for Move {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.to_uci())
    }
}

/// No position with legal material has more than 218 legal moves, and
/// `Position::from_fen` rejects impossible material.
pub const MAX_MOVES: usize = 256;

#[derive(Clone)]
pub struct MoveList {
    moves: [Move; MAX_MOVES],
    len: usize,
}

impl MoveList {
    #[inline]
    pub fn new() -> MoveList {
        MoveList {
            moves: [Move::NONE; MAX_MOVES],
            len: 0,
        }
    }

    #[inline]
    pub fn push(&mut self, mv: Move) {
        self.moves[self.len] = mv;
        self.len += 1;
    }
}

impl Default for MoveList {
    fn default() -> Self {
        MoveList::new()
    }
}

impl std::ops::Deref for MoveList {
    type Target = [Move];
    #[inline]
    fn deref(&self) -> &[Move] {
        &self.moves[..self.len]
    }
}

impl std::ops::DerefMut for MoveList {
    #[inline]
    fn deref_mut(&mut self) -> &mut [Move] {
        &mut self.moves[..self.len]
    }
}
