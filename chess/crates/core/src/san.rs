//! Standard Algebraic Notation and PGN export.

use crate::moves::Move;
use crate::position::{Position, START_FEN};
use crate::types::*;

impl Position {
    /// SAN for `mv`, which must be legal in this position.
    pub fn san(&self, mv: Move) -> String {
        let (from, to) = (mv.from_sq(), mv.to_sq());
        let mut s = String::new();
        if mv.is_castle() {
            s.push_str(if mv.flag() == Move::CASTLE_KING {
                "O-O"
            } else {
                "O-O-O"
            });
        } else {
            let kind = self.piece_on(from).expect("legal move has a mover").kind;
            if kind == PieceType::Pawn {
                if mv.is_capture() {
                    s.push((b'a' + file_of(from)) as char);
                }
            } else {
                s.push(kind.to_char().to_ascii_uppercase());
                // Name the file, else the rank, else both, of the moving piece
                // when another piece of its kind could also reach the square.
                let rivals: Vec<Square> = self
                    .legal_moves()
                    .iter()
                    .filter(|m| m.to_sq() == to && m.from_sq() != from)
                    .map(|m| m.from_sq())
                    .filter(|&f| self.piece_on(f).is_some_and(|p| p.kind == kind))
                    .collect();
                if !rivals.is_empty() {
                    let file_unique = rivals.iter().all(|&r| file_of(r) != file_of(from));
                    let rank_unique = rivals.iter().all(|&r| rank_of(r) != rank_of(from));
                    let name = square_name(from);
                    if file_unique {
                        s.push_str(&name[..1]);
                    } else if rank_unique {
                        s.push_str(&name[1..]);
                    } else {
                        s.push_str(&name);
                    }
                }
            }
            if mv.is_capture() {
                s.push('x');
            }
            s.push_str(&square_name(to));
            if let Some(p) = mv.promotion() {
                s.push('=');
                s.push(p.to_char().to_ascii_uppercase());
            }
        }
        let mut after = self.clone();
        after.make(mv);
        if after.in_check() {
            s.push(if after.legal_moves().is_empty() {
                '#'
            } else {
                '+'
            });
        }
        s
    }
}

/// Header values for [`pgn`]. They are escaped on output.
pub struct PgnTags<'a> {
    pub white: &'a str,
    pub black: &'a str,
    /// `YYYY.MM.DD`, or `????.??.??` if unknown.
    pub date: &'a str,
}

/// A PGN game starting from `start` and playing `moves`, each of which must be
/// legal in turn.
pub fn pgn(start: &Position, moves: &[Move], tags: &PgnTags) -> String {
    let mut pos = start.clone();
    let mut words = Vec::new();
    for (i, &mv) in moves.iter().enumerate() {
        let number = pos.fullmove_number();
        if pos.side_to_move() == Color::White {
            words.push(format!("{number}."));
        } else if i == 0 {
            words.push(format!("{number}..."));
        }
        words.push(pos.san(mv));
        pos.make(mv);
    }
    let result = pos.outcome().map_or("*", |o| o.result_str());

    let escape = |s: &str| {
        s.chars()
            .filter(|c| !c.is_control())
            .collect::<String>()
            .replace('\\', "\\\\")
            .replace('"', "\\\"")
    };
    let mut out = format!(
        "[Event \"Brasswing game\"]\n[Site \"local\"]\n[Date \"{}\"]\n[Round \"-\"]\n\
         [White \"{}\"]\n[Black \"{}\"]\n[Result \"{result}\"]\n",
        escape(tags.date),
        escape(tags.white),
        escape(tags.black)
    );
    let fen = start.to_fen();
    if fen != START_FEN {
        out.push_str(&format!("[SetUp \"1\"]\n[FEN \"{fen}\"]\n"));
    }
    out.push('\n');

    words.push(result.to_string());
    let mut width = 0;
    for word in words {
        if width > 0 && width + 1 + word.len() > 79 {
            out.push('\n');
            width = 0;
        } else if width > 0 {
            out.push(' ');
            width += 1;
        }
        width += word.len();
        out.push_str(&word);
    }
    out.push('\n');
    out
}
