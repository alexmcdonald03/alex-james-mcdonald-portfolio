//! Tapered evaluation: material plus piece-square terms.
//!
//! Two scores are kept, one for the middlegame and one for the endgame, and
//! blended by the amount of material left (the "tapered eval" technique). The
//! tables are generated from the simple rules below; they are hand-chosen
//! starting values, not tuned and not taken from any engine.

use brasswing_core::bitboard::squares;
use brasswing_core::{Color, PieceType, Position};

const MATERIAL_MG: [i32; 6] = [100, 320, 330, 500, 950, 0];
const MATERIAL_EG: [i32; 6] = [120, 300, 320, 540, 980, 0];
const PHASE_WEIGHT: [i32; 6] = [0, 1, 1, 2, 4, 0];
const PHASE_MAX: i32 = 24;
const TEMPO: i32 = 8;

/// (middlegame, endgame) bonus for a white piece on file `f`, rank `r`.
const fn square_bonus(kind: usize, f: i32, r: i32) -> (i32, i32) {
    let fd = if f < 4 { 3 - f } else { f - 4 };
    let rd = if r < 4 { 3 - r } else { r - 4 };
    // 6 on the four centre squares, 0 in the corners.
    let centre = 6 - fd - rd;
    let back = (r == 0) as i32;
    match kind {
        // Pawn
        0 => {
            let mg_rank = [0, 0, 2, 6, 14, 28, 55, 0][r as usize];
            let eg_rank = [0, 0, 4, 12, 24, 42, 70, 0][r as usize];
            let mut mg = mg_rank;
            if fd == 0 && (r == 3 || r == 4) {
                mg += 18;
            } else if fd == 0 && r == 2 {
                mg += 6;
            } else if fd == 0 && r == 1 {
                mg -= 12;
            } else if fd == 1 && r == 3 {
                mg += 8;
            }
            (mg, eg_rank)
        }
        // Knight
        1 => (centre * 10 - 32 - back * 10, centre * 7 - 22),
        // Bishop
        2 => {
            let diagonal = if f == r || f + r == 7 { 8 } else { 0 };
            (centre * 4 - 12 - back * 12 + diagonal, centre * 4 - 12)
        }
        // Rook
        3 => {
            let seventh = if r == 6 { 1 } else { 0 };
            ((3 - fd) * 5 - 6 + seventh * 20, seventh * 10)
        }
        // Queen
        4 => (centre * 2 - 6 - back * 4, centre * 6 - 18),
        // King: sheltered on the back rank early, central late.
        _ => {
            let mg = match r {
                0 => [20, 32, 12, -8, 0, -8, 30, 20][f as usize],
                1 => [4, 4, -12, -24, -24, -12, 4, 4][f as usize],
                _ => -20 - 12 * r,
            };
            (mg, centre * 12 - 36)
        }
    }
}

/// `[kind][square]` from White's point of view, material included.
const fn build_table() -> [[(i32, i32); 64]; 6] {
    let mut table = [[(0, 0); 64]; 6];
    let mut kind = 0;
    while kind < 6 {
        let mut sq = 0;
        while sq < 64 {
            let (mg, eg) = square_bonus(kind, (sq % 8) as i32, (sq / 8) as i32);
            table[kind][sq] = (mg + MATERIAL_MG[kind], eg + MATERIAL_EG[kind]);
            sq += 1;
        }
        kind += 1;
    }
    table
}

static TABLE: [[(i32, i32); 64]; 6] = build_table();

/// Static score in centipawns from the side to move's point of view.
pub fn evaluate(pos: &Position) -> i32 {
    let (mut mg, mut eg, mut phase) = (0, 0, 0);
    for color in [Color::White, Color::Black] {
        let sign = if color == Color::White { 1 } else { -1 };
        // Mirror the board vertically for Black.
        let flip = if color == Color::White { 0 } else { 56 };
        for kind in PieceType::ALL {
            for sq in squares(pos.pieces(color, kind)) {
                let (m, e) = TABLE[kind.index()][(sq ^ flip) as usize];
                mg += sign * m;
                eg += sign * e;
                phase += PHASE_WEIGHT[kind.index()];
            }
        }
    }
    let phase = phase.min(PHASE_MAX);
    let white = (mg * phase + eg * (PHASE_MAX - phase)) / PHASE_MAX;
    let score = match pos.side_to_move() {
        Color::White => white,
        Color::Black => -white,
    };
    score + TEMPO
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Swap colours and flip the board: the side to move must see the same score.
    fn mirror(fen: &str) -> String {
        let f: Vec<&str> = fen.split(' ').collect();
        let swap = |s: &str| -> String {
            s.chars()
                .map(|c| {
                    if c.is_ascii_lowercase() {
                        c.to_ascii_uppercase()
                    } else {
                        c.to_ascii_lowercase()
                    }
                })
                .collect()
        };
        let board: Vec<String> = f[0].split('/').rev().map(swap).collect();
        let side = if f[1] == "w" { "b" } else { "w" };
        let castling = if f[2] == "-" { "-".into() } else { swap(f[2]) };
        format!("{} {side} {castling} - 0 1", board.join("/"))
    }

    #[test]
    fn evaluation_is_colour_symmetric() {
        for fen in [
            brasswing_core::START_FEN,
            "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1",
            "8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1",
            "r4rk1/1pp1qppp/p1np1n2/2b1p1B1/2B1P1b1/P1NP1N2/1PP1QPPP/R4RK1 w - - 0 10",
        ] {
            let a = evaluate(&Position::from_fen(fen).unwrap());
            let b = evaluate(&Position::from_fen(&mirror(fen)).unwrap());
            assert_eq!(a, b, "{fen}");
        }
    }

    #[test]
    fn start_position_is_balanced() {
        assert_eq!(evaluate(&Position::startpos()), TEMPO);
    }
}
