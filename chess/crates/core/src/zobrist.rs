//! Zobrist hashing keys, generated at compile time with SplitMix64.

use crate::types::{Piece, Square, file_of};

struct Keys {
    piece: [[u64; 64]; 12],
    side: u64,
    castling: [u64; 16],
    ep_file: [u64; 8],
}

const fn splitmix64(state: u64) -> (u64, u64) {
    let state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = state;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    (state, z ^ (z >> 31))
}

const fn generate() -> Keys {
    let mut keys = Keys {
        piece: [[0; 64]; 12],
        side: 0,
        castling: [0; 16],
        ep_file: [0; 8],
    };
    let mut state = 0x0BAD_5EED_CAFE_F00Du64;
    let mut p = 0;
    while p < 12 {
        let mut s = 0;
        while s < 64 {
            (state, keys.piece[p][s]) = splitmix64(state);
            s += 1;
        }
        p += 1;
    }
    (state, keys.side) = splitmix64(state);
    // Each castling right has its own key; a set of rights is their XOR, so
    // the empty set hashes to zero.
    let mut single = [0u64; 4];
    let mut i = 0;
    while i < 4 {
        (state, single[i]) = splitmix64(state);
        i += 1;
    }
    let mut set = 0;
    while set < 16 {
        let mut j = 0;
        while j < 4 {
            if set & (1 << j) != 0 {
                keys.castling[set] ^= single[j];
            }
            j += 1;
        }
        set += 1;
    }
    let mut f = 0;
    while f < 8 {
        (state, keys.ep_file[f]) = splitmix64(state);
        f += 1;
    }
    keys
}

static KEYS: Keys = generate();

#[inline]
pub fn piece(piece: Piece, sq: Square) -> u64 {
    KEYS.piece[piece.color.index() * 6 + piece.kind.index()][sq as usize]
}

#[inline]
pub fn side() -> u64 {
    KEYS.side
}

#[inline]
pub fn castling(rights: u8) -> u64 {
    KEYS.castling[rights as usize]
}

#[inline]
pub fn en_passant(sq: Square) -> u64 {
    KEYS.ep_file[file_of(sq) as usize]
}
