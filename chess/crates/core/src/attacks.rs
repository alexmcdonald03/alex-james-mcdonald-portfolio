//! Attack tables.
//!
//! Leaper attacks are computed at compile time. Sliding attacks use "magic
//! bitboards" (a published technique, see the Chess Programming Wiki). The
//! magic multipliers come from our own seeded random search, not from another
//! engine; the tables are filled from them on first use.

use std::sync::LazyLock;

use crate::bitboard::{Bitboard, bit, squares};
use crate::types::{Color, Square, file_of, rank_of};

const fn leaper_table(deltas: &[(i8, i8)]) -> [Bitboard; 64] {
    let mut table = [0u64; 64];
    let mut sq = 0;
    while sq < 64 {
        let mut i = 0;
        while i < deltas.len() {
            let f = (sq % 8) as i8 + deltas[i].0;
            let r = (sq / 8) as i8 + deltas[i].1;
            if f >= 0 && f < 8 && r >= 0 && r < 8 {
                table[sq] |= 1u64 << (r * 8 + f);
            }
            i += 1;
        }
        sq += 1;
    }
    table
}

static KNIGHT: [Bitboard; 64] = leaper_table(&[
    (1, 2),
    (2, 1),
    (2, -1),
    (1, -2),
    (-1, -2),
    (-2, -1),
    (-2, 1),
    (-1, 2),
]);
static KING: [Bitboard; 64] = leaper_table(&[
    (1, 0),
    (1, 1),
    (0, 1),
    (-1, 1),
    (-1, 0),
    (-1, -1),
    (0, -1),
    (1, -1),
]);
static PAWN: [[Bitboard; 64]; 2] = [
    leaper_table(&[(-1, 1), (1, 1)]),
    leaper_table(&[(-1, -1), (1, -1)]),
];

const ROOK_DIRS: [(i8, i8); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];
const BISHOP_DIRS: [(i8, i8); 4] = [(1, 1), (1, -1), (-1, 1), (-1, -1)];

/// Slow ray walk, used only to build the tables.
fn ray_attacks(sq: Square, occ: Bitboard, dirs: &[(i8, i8); 4]) -> Bitboard {
    let mut attacks = 0;
    for &(df, dr) in dirs {
        let mut f = file_of(sq) as i8 + df;
        let mut r = rank_of(sq) as i8 + dr;
        while (0..8).contains(&f) && (0..8).contains(&r) {
            let b = bit((r * 8 + f) as Square);
            attacks |= b;
            if occ & b != 0 {
                break;
            }
            f += df;
            r += dr;
        }
    }
    attacks
}

/// Squares whose occupancy can change the attack set: each ray minus its last square.
fn relevant_mask(sq: Square, dirs: &[(i8, i8); 4]) -> Bitboard {
    let mut mask = 0;
    for &(df, dr) in dirs {
        let mut f = file_of(sq) as i8 + df;
        let mut r = rank_of(sq) as i8 + dr;
        while (0..8).contains(&(f + df)) && (0..8).contains(&(r + dr)) {
            mask |= bit((r * 8 + f) as Square);
            f += df;
            r += dr;
        }
    }
    mask
}

#[derive(Clone, Copy, Default)]
struct Magic {
    mask: Bitboard,
    factor: u64,
    shift: u32,
    offset: usize,
}

impl Magic {
    #[inline]
    fn index(&self, occ: Bitboard) -> usize {
        self.offset + ((occ & self.mask).wrapping_mul(self.factor) >> self.shift) as usize
    }
}

struct Sliders {
    rook: [Magic; 64],
    bishop: [Magic; 64],
    table: Vec<Bitboard>,
    between: Vec<[Bitboard; 64]>,
    line: Vec<[Bitboard; 64]>,
}

// Found by `examples/find_magics.rs`; the `every_occupancy_subset` test
// verifies each one against a ray walk for all inputs.
const ROOK_FACTORS: [u64; 64] = [
    0x0080_0022_8440_0018,
    0x0480_2002_1080_4000,
    0x0a00_0810_8042_0020,
    0x1080_0800_0482_5000,
    0x0100_1210_2801_0034,
    0x0100_0400_0100_0248,
    0x2200_0801_0200_0084,
    0x0100_0042_2208_8100,
    0x4c00_8000_4010_2280,
    0x0002_0024_c20d_0080,
    0x6000_8010_0080_2002,
    0x0002_8018_0080_1000,
    0x8102_8080_0800_0400,
    0x0802_0018_3002_0084,
    0x0c01_0025_0002_0004,
    0x2003_0001_0000_8042,
    0x9011_8280_0840_0028,
    0x0020_0840_0022_5002,
    0x9007_0100_1440_2000,
    0x0080_8680_0800_1000,
    0x4124_0080_0480_8800,
    0x0060_8080_0400_0a00,
    0x0800_0c00_2310_180a,
    0x0902_0200_0089_04c4,
    0x0002_8038_8000_4000,
    0x4010_5001_4000_2000,
    0x0000_3000_8020_0180,
    0x004a_0042_0020_1268,
    0x0008_0800_8024_0081,
    0x1049_0400_8002_0080,
    0x1420_050c_0050_0802,
    0xc340_0082_0004_c504,
    0x0001_2340_0080_0080,
    0x0022_c000_8080_2008,
    0x0890_8010_0080_2001,
    0x6001_0020_0900_1001,
    0x0009_2c00_8080_0800,
    0x3012_8014_0080_1200,
    0x0128_1708_4400_4230,
    0x0401_0100_8200_0054,
    0x0801_3840_0082_8000,
    0x10d0_00c8_2001_4000,
    0x0002_8012_0042_0020,
    0x0040_2101_5001_0048,
    0x4201_4801_0045_0010,
    0x0022_0080_0400_8100,
    0x0002_0041_4802_0014,
    0x2213_0008_4483_0002,
    0x8010_8015_2040_0280,
    0x2010_8040_0020_0180,
    0x8404_2002_7000_8080,
    0x3002_5002_8008_0080,
    0x0002_0400_8800_8080,
    0x4841_0004_0008_0700,
    0x0004_4821_0a10_8400,
    0x0002_4084_1041_2200,
    0x0048_51e0_4280_0101,
    0x0000_8200_6411_0042,
    0x1041_2003_0040_5009,
    0x0082_6030_000d_0901,
    0x0102_0030_0c60_0812,
    0x0081_0002_0400_0841,
    0x0802_0018_041b_8106,
    0x0129_40a3_8101_4402,
];
const BISHOP_FACTORS: [u64; 64] = [
    0x08d0_6408_0084_0012,
    0x0404_048c_0400_2820,
    0x0250_0400_88e0_1010,
    0x0808_0621_3024_0042,
    0x0801_1040_4480_8080,
    0x0001_0108_4004_2480,
    0x0004_882c_4220_0002,
    0x0024_2200_4220_1004,
    0x0102_4108_0200_8200,
    0x2034_a081_0a00_a900,
    0x0209_848c_0400_4002,
    0x0300_0820_4050_4100,
    0x0603_2202_1000_1003,
    0x0002_022e_2020_0011,
    0x4000_0101_1010_a400,
    0x0a00_4240_4804_1000,
    0x0124_0828_0810_0400,
    0x1010_a042_1005_0900,
    0x0050_0005_1042_8500,
    0x0007_0138_0411_0002,
    0x009c_2016_0201_0040,
    0x8100_8004_1004_2304,
    0x0080_8102_0090_8802,
    0x0000_4041_2222_1000,
    0x0004_4000_a008_0140,
    0x0204_5004_2410_0180,
    0x1082_c840_1000_8200,
    0x0010_0400_0044_0008,
    0x2101_0100_0210_4010,
    0x4010_0040_0680_5040,
    0x0088_0850_6084_0400,
    0x0812_8100_0e08_4600,
    0x0002_2004_0420_0800,
    0x1008_9010_8404_0400,
    0x0c88_48a8_0410_0042,
    0x0901_0091_0048_0040,
    0x0444_1700_1024_0040,
    0x008c_080a_0080_2080,
    0x0112_4a08_4044_0c03,
    0x4885_0600_2902_0704,
    0x0088_0108_2020_0801,
    0x0809_00b0_1080_1400,
    0x0002_0022_0500_0800,
    0x9000_4342_0221_0808,
    0x4000_1841_0040_0401,
    0x8072_3026_0200_8020,
    0x00c5_0112_0c04_0a08,
    0x0101_4800_9080_0100,
    0x0004_0202_2a60_0001,
    0x0101_0e48_3404_0000,
    0x6004_0042_0804_0011,
    0x4912_0000_8424_0000,
    0x1880_8408_1024_0002,
    0x9004_0810_0102_0c08,
    0x0204_0806_1404_0220,
    0x000a_4222_0411_0001,
    0x0010_4404_5410_1403,
    0x0040_4200_4904_1084,
    0x0008_0c00_4208_0400,
    0x0000_4804_4020_8800,
    0x0020_0c34_2022_0c82,
    0x0000_0022_0410_4182,
    0x0000_4004_0112_2200,
    0x0020_1801_0044_0049,
];

/// Visit every subset of `mask` (carry-rippler enumeration).
fn for_each_subset(mask: Bitboard, mut f: impl FnMut(Bitboard)) {
    let mut subset = 0u64;
    loop {
        f(subset);
        subset = subset.wrapping_sub(mask) & mask;
        if subset == 0 {
            break;
        }
    }
}

fn build_magic(sq: Square, dirs: &[(i8, i8); 4], factor: u64, table: &mut Vec<Bitboard>) -> Magic {
    let mask = relevant_mask(sq, dirs);
    let magic = Magic {
        mask,
        factor,
        shift: 64 - mask.count_ones(),
        offset: table.len(),
    };
    table.resize(magic.offset + (1 << mask.count_ones()), 0);
    for_each_subset(mask, |occ| {
        table[magic.index(occ)] = ray_attacks(sq, occ, dirs);
    });
    magic
}

static SLIDERS: LazyLock<Sliders> = LazyLock::new(|| {
    let mut table = Vec::new();
    let mut rook = [Magic::default(); 64];
    let mut bishop = [Magic::default(); 64];
    for sq in 0..64u8 {
        rook[sq as usize] = build_magic(sq, &ROOK_DIRS, ROOK_FACTORS[sq as usize], &mut table);
        bishop[sq as usize] =
            build_magic(sq, &BISHOP_DIRS, BISHOP_FACTORS[sq as usize], &mut table);
    }

    let mut between = vec![[0u64; 64]; 64];
    let mut line = vec![[0u64; 64]; 64];
    for a in 0..64u8 {
        for dirs in [&ROOK_DIRS, &BISHOP_DIRS] {
            for b in squares(ray_attacks(a, 0, dirs)) {
                between[a as usize][b as usize] =
                    ray_attacks(a, bit(b), dirs) & ray_attacks(b, bit(a), dirs);
                line[a as usize][b as usize] =
                    (ray_attacks(a, 0, dirs) & ray_attacks(b, 0, dirs)) | bit(a) | bit(b);
            }
        }
    }

    Sliders {
        rook,
        bishop,
        table,
        between,
        line,
    }
});

#[inline]
pub fn knight(sq: Square) -> Bitboard {
    KNIGHT[sq as usize]
}

#[inline]
pub fn king(sq: Square) -> Bitboard {
    KING[sq as usize]
}

/// Squares a pawn of `color` on `sq` attacks.
#[inline]
pub fn pawn(color: Color, sq: Square) -> Bitboard {
    PAWN[color.index()][sq as usize]
}

#[inline]
pub fn rook(sq: Square, occ: Bitboard) -> Bitboard {
    let s = &*SLIDERS;
    s.table[s.rook[sq as usize].index(occ)]
}

#[inline]
pub fn bishop(sq: Square, occ: Bitboard) -> Bitboard {
    let s = &*SLIDERS;
    s.table[s.bishop[sq as usize].index(occ)]
}

#[inline]
pub fn queen(sq: Square, occ: Bitboard) -> Bitboard {
    rook(sq, occ) | bishop(sq, occ)
}

/// Squares strictly between two aligned squares, otherwise empty.
#[inline]
pub fn between(a: Square, b: Square) -> Bitboard {
    SLIDERS.between[a as usize][b as usize]
}

/// The whole rank, file or diagonal through two aligned squares, otherwise empty.
#[inline]
pub fn line(a: Square, b: Square) -> Bitboard {
    SLIDERS.line[a as usize][b as usize]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Exhaustive over every relevant occupancy of every square, with the
    /// irrelevant squares both empty and full.
    #[test]
    fn every_occupancy_subset() {
        for sq in 0..64u8 {
            for (dirs, lookup) in [
                (&ROOK_DIRS, rook as fn(Square, Bitboard) -> Bitboard),
                (&BISHOP_DIRS, bishop),
            ] {
                let mask = relevant_mask(sq, dirs);
                for_each_subset(mask, |subset| {
                    for occ in [subset, subset | !mask] {
                        assert_eq!(lookup(sq, occ), ray_attacks(sq, occ, dirs), "{sq} {occ:x}");
                    }
                });
            }
        }
    }
}
