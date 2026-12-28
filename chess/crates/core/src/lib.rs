//! Board representation and rules for the Brasswing chess engine.
//!
//! This crate knows the rules of chess and nothing about searching,
//! evaluating or talking to a user interface.

pub mod attacks;
pub mod bitboard;
pub mod movegen;
pub mod moves;
pub mod outcome;
pub mod perft;
pub mod position;
pub mod san;
pub mod types;
pub mod zobrist;

pub use bitboard::Bitboard;
pub use moves::{Move, MoveList};
pub use outcome::Outcome;
pub use position::{FenError, Position, START_FEN};
pub use types::{Color, Piece, PieceType, Square};
