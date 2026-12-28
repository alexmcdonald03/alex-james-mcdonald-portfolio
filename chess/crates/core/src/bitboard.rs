//! 64-bit sets of squares.

use crate::types::Square;

/// One bit per square, bit 0 = a1.
pub type Bitboard = u64;

pub const FILE_A: Bitboard = 0x0101_0101_0101_0101;
pub const FILE_H: Bitboard = FILE_A << 7;
pub const RANK_1: Bitboard = 0xff;
pub const RANK_3: Bitboard = RANK_1 << 16;
pub const RANK_6: Bitboard = RANK_1 << 40;
pub const RANK_8: Bitboard = RANK_1 << 56;
/// Squares of the same colour as a1.
pub const DARK_SQUARES: Bitboard = 0xAA55_AA55_AA55_AA55;

#[inline]
pub const fn bit(sq: Square) -> Bitboard {
    1u64 << sq
}

#[inline]
pub fn lsb(bb: Bitboard) -> Square {
    debug_assert!(bb != 0);
    bb.trailing_zeros() as Square
}

/// Iterate over the squares of a bitboard, lowest first.
#[inline]
pub fn squares(mut bb: Bitboard) -> impl Iterator<Item = Square> {
    std::iter::from_fn(move || {
        if bb == 0 {
            None
        } else {
            let sq = lsb(bb);
            bb &= bb - 1;
            Some(sq)
        }
    })
}
