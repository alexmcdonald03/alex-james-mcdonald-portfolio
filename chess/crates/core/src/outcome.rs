//! Game-ending conditions.

use crate::bitboard::DARK_SQUARES;
use crate::position::Position;
use crate::types::{Color, PieceType};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Outcome {
    /// The named side delivered mate.
    Checkmate {
        winner: Color,
    },
    Stalemate,
    InsufficientMaterial,
    FiftyMoveRule,
    ThreefoldRepetition,
}

impl Outcome {
    pub fn winner(self) -> Option<Color> {
        match self {
            Outcome::Checkmate { winner } => Some(winner),
            _ => None,
        }
    }

    /// PGN result token.
    pub fn result_str(self) -> &'static str {
        match self.winner() {
            Some(Color::White) => "1-0",
            Some(Color::Black) => "0-1",
            None => "1/2-1/2",
        }
    }
}

impl Position {
    /// Neither side can mate by any sequence of legal moves. Covers bare kings,
    /// a single minor piece, and any number of bishops all on one square colour.
    pub fn is_insufficient_material(&self) -> bool {
        use PieceType::*;
        if self.by_kind(Pawn) | self.by_kind(Rook) | self.by_kind(Queen) != 0 {
            return false;
        }
        let knights = self.by_kind(Knight);
        let bishops = self.by_kind(Bishop);
        if (knights | bishops).count_ones() <= 1 {
            return true;
        }
        knights == 0 && (bishops & DARK_SQUARES == 0 || bishops & !DARK_SQUARES == 0)
    }

    /// The result of the game, if it has ended. The 50-move rule and threefold
    /// repetition are applied automatically, as engine match tools do, although
    /// over the board a player would have to claim them.
    pub fn outcome(&self) -> Option<Outcome> {
        if self.legal_moves().is_empty() {
            // Checkmate takes precedence over every draw rule.
            return Some(if self.in_check() {
                Outcome::Checkmate {
                    winner: self.side_to_move().flip(),
                }
            } else {
                Outcome::Stalemate
            });
        }
        if self.is_insufficient_material() {
            Some(Outcome::InsufficientMaterial)
        } else if self.halfmove_clock() >= 100 {
            Some(Outcome::FiftyMoveRule)
        } else if self.repetitions() >= 2 {
            Some(Outcome::ThreefoldRepetition)
        } else {
            None
        }
    }
}
