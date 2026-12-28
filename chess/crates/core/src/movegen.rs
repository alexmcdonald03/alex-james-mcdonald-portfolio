//! Legal move generation using check and pin masks: every move produced is
//! legal, so no make-and-test filtering is needed.

use crate::attacks;
use crate::bitboard::*;
use crate::moves::{Move, MoveList};
use crate::position::*;
use crate::types::*;

/// (right, king destination, squares that must be empty, squares the king crosses, flag)
type Castle = (u8, Square, Bitboard, [Square; 2], u16);

const CASTLING: [[Castle; 2]; 2] = [
    [
        (
            WHITE_KINGSIDE,
            G1,
            bit(F1) | bit(G1),
            [F1, G1],
            Move::CASTLE_KING,
        ),
        (
            WHITE_QUEENSIDE,
            C1,
            bit(B1) | bit(C1) | bit(D1),
            [D1, C1],
            Move::CASTLE_QUEEN,
        ),
    ],
    [
        (
            BLACK_KINGSIDE,
            G8,
            bit(F8) | bit(G8),
            [F8, G8],
            Move::CASTLE_KING,
        ),
        (
            BLACK_QUEENSIDE,
            C8,
            bit(B8) | bit(C8) | bit(D8),
            [D8, C8],
            Move::CASTLE_QUEEN,
        ),
    ],
];

impl Position {
    pub fn legal_moves(&self) -> MoveList {
        let mut list = MoveList::new();
        self.generate(&mut list);
        list
    }

    /// Append every legal move to `list`.
    pub fn generate(&self, list: &mut MoveList) {
        use PieceType::*;
        let us = self.side_to_move();
        let them = us.flip();
        let own = self.by_color(us);
        let enemy = self.by_color(them);
        let occ = own | enemy;
        let king = self.king_square(us);
        let checkers = self.attackers(king, occ, them);

        // King moves: the king is removed from the occupancy so that it cannot
        // hide behind itself from a sliding checker.
        for to in squares(attacks::king(king) & !own) {
            if self.attackers(to, occ ^ bit(king), them) == 0 {
                list.push(Move::new(king, to, capture_flag(enemy, to)));
            }
        }
        if checkers.count_ones() > 1 {
            return;
        }

        // Non-king moves must capture the checker or block its line.
        let check_mask = if checkers == 0 {
            !0
        } else {
            checkers | attacks::between(king, lsb(checkers))
        };

        // A piece is pinned when it is the only one between our king and an enemy slider.
        let queens = self.by_kind(Queen);
        let snipers = ((attacks::rook(king, enemy) & (self.by_kind(Rook) | queens))
            | (attacks::bishop(king, enemy) & (self.by_kind(Bishop) | queens)))
            & enemy;
        let mut pinned = 0;
        for sniper in squares(snipers) {
            let blockers = attacks::between(king, sniper) & occ;
            if blockers.count_ones() == 1 {
                pinned |= blockers & own;
            }
        }
        let pin_mask = |from: Square| {
            if pinned & bit(from) != 0 {
                attacks::line(king, from)
            } else {
                !0
            }
        };

        let targets = !own & check_mask;
        for kind in [Knight, Bishop, Rook, Queen] {
            for from in squares(self.pieces(us, kind)) {
                let attacked = match kind {
                    Knight => attacks::knight(from),
                    Bishop => attacks::bishop(from, occ),
                    Rook => attacks::rook(from, occ),
                    _ => attacks::queen(from, occ),
                };
                for to in squares(attacked & targets & pin_mask(from)) {
                    list.push(Move::new(from, to, capture_flag(enemy, to)));
                }
            }
        }

        self.generate_pawns(list, check_mask, &pin_mask);

        if checkers == 0 {
            for &(right, to, empty, path, flag) in &CASTLING[us.index()] {
                if self.castling_rights() & right != 0
                    && occ & empty == 0
                    && path.iter().all(|&s| self.attackers(s, occ, them) == 0)
                {
                    list.push(Move::new(king, to, flag));
                }
            }
        }
    }

    fn generate_pawns(
        &self,
        list: &mut MoveList,
        check_mask: Bitboard,
        pin_mask: &impl Fn(Square) -> Bitboard,
    ) {
        let us = self.side_to_move();
        let enemy = self.by_color(us.flip());
        let empty = !self.occupied();
        let (forward, double_rank, last_rank): (i8, Bitboard, Bitboard) = match us {
            Color::White => (8, RANK_3, RANK_8),
            Color::Black => (-8, RANK_6, RANK_1),
        };

        for from in squares(self.pieces(us, PieceType::Pawn)) {
            let allowed = check_mask & pin_mask(from);
            let one = (from as i8 + forward) as Square;
            if empty & bit(one) != 0 {
                if allowed & bit(one) != 0 {
                    push_pawn(list, from, one, Move::QUIET, last_rank);
                }
                if double_rank & bit(one) != 0 {
                    let two = (one as i8 + forward) as Square;
                    if empty & allowed & bit(two) != 0 {
                        list.push(Move::new(from, two, Move::DOUBLE_PUSH));
                    }
                }
            }
            for to in squares(attacks::pawn(us, from) & enemy & allowed) {
                push_pawn(list, from, to, Move::CAPTURE, last_rank);
            }
            if let Some(ep) = self.en_passant_square()
                && attacks::pawn(us, from) & bit(ep) != 0
                && self.en_passant_is_legal(from, ep)
            {
                list.push(Move::new(from, ep, Move::EN_PASSANT));
            }
        }
    }

    /// The legal move written as `uci` (e.g. `e2e4`, `e7e8q`), if there is one.
    /// This is the only way untrusted input becomes a `Move`.
    pub fn parse_move(&self, uci: &str) -> Option<Move> {
        self.legal_moves()
            .iter()
            .copied()
            .find(|m| m.to_uci() == uci)
    }
}

#[inline]
fn capture_flag(enemy: Bitboard, to: Square) -> u16 {
    if enemy & bit(to) != 0 {
        Move::CAPTURE
    } else {
        Move::QUIET
    }
}

#[inline]
fn push_pawn(list: &mut MoveList, from: Square, to: Square, flag: u16, last_rank: Bitboard) {
    if last_rank & bit(to) != 0 {
        // Queen first: it is almost always the best promotion.
        for piece in (0..4).rev() {
            list.push(Move::new(from, to, Move::PROMOTION | flag | piece));
        }
    } else {
        list.push(Move::new(from, to, flag));
    }
}
