//! Regenerates the magic multipliers in `attacks.rs` with a seeded random search.
//! `cargo run --release -p brasswing-core --example find_magics`

fn ray_attacks(sq: i8, occ: u64, dirs: &[(i8, i8); 4]) -> u64 {
    let mut attacks = 0;
    for &(df, dr) in dirs {
        let (mut f, mut r) = (sq % 8 + df, sq / 8 + dr);
        while (0..8).contains(&f) && (0..8).contains(&r) {
            let b = 1u64 << (r * 8 + f);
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

fn relevant_mask(sq: i8, dirs: &[(i8, i8); 4]) -> u64 {
    let mut mask = 0;
    for &(df, dr) in dirs {
        let (mut f, mut r) = (sq % 8 + df, sq / 8 + dr);
        while (0..8).contains(&(f + df)) && (0..8).contains(&(r + dr)) {
            mask |= 1u64 << (r * 8 + f);
            f += df;
            r += dr;
        }
    }
    mask
}

/// SplitMix64.
fn random(state: &mut u64) -> u64 {
    *state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

fn find(sq: i8, dirs: &[(i8, i8); 4], rng: &mut u64) -> u64 {
    let mask = relevant_mask(sq, dirs);
    let bits = mask.count_ones();
    let mut cases = Vec::new();
    let mut subset = 0u64;
    loop {
        cases.push((subset, ray_attacks(sq, subset, dirs)));
        subset = subset.wrapping_sub(mask) & mask;
        if subset == 0 {
            break;
        }
    }
    loop {
        // Sparse factors work far more often than uniform ones.
        let factor = random(rng) & random(rng) & random(rng);
        let mut table = vec![0u64; 1 << bits];
        // An attack set is never empty, so zero marks an unused slot.
        let ok = cases.iter().all(|&(occ, attacks)| {
            let i = (occ.wrapping_mul(factor) >> (64 - bits)) as usize;
            if table[i] == 0 {
                table[i] = attacks;
            }
            table[i] == attacks
        });
        if ok {
            return factor;
        }
    }
}

fn main() {
    let mut rng = 0x9E37_79B9_7F4A_7C15u64;
    for (name, dirs) in [
        ("ROOK", [(1, 0), (-1, 0), (0, 1), (0, -1)]),
        ("BISHOP", [(1, 1), (1, -1), (-1, 1), (-1, -1)]),
    ] {
        println!("const {name}_FACTORS: [u64; 64] = [");
        for sq in 0..64 {
            println!("    {:#018x},", find(sq, &dirs, &mut rng));
        }
        println!("];");
    }
}
