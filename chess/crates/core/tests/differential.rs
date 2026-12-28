//! Plays many seeded random games, comparing our rules with `shakmaty` at every
//! position and checking that make/unmake and incremental hashing are exact.

use brasswing_core::{Move, PieceType, Position};
use shakmaty::{
    CastlingMode, Chess, EnPassantMode, Position as _, fen::Fen, san::SanPlus, uci::UciMove,
};

const SEEDS: &[&str] = &[
    brasswing_core::START_FEN,
    "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1",
    "r3k2r/Pppp1ppp/1b3nbN/nP6/BBP1P3/q4N2/Pp1P2PP/R2Q1RK1 w kq - 0 1",
    "4k3/pppppppp/8/8/8/8/PPPPPPPP/4K3 w - - 0 1",
    "8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1",
    "n1n5/PPPk4/8/8/8/8/4Kppp/5N1N b - - 0 1",
    "4k3/8/8/8/8/8/8/R3K2R w KQ - 0 1",
    "4kb2/8/8/8/8/8/8/2B1K1N1 w - - 0 1",
];
const GAMES_PER_SEED: usize = 600;
const MAX_PLIES: usize = 300;

fn next(rng: &mut u64) -> u64 {
    *rng ^= *rng << 13;
    *rng ^= *rng >> 7;
    *rng ^= *rng << 17;
    *rng
}

#[derive(Default, Debug)]
struct Coverage {
    positions: u64,
    castles: u64,
    en_passant: u64,
    promotions: u64,
    checks: u64,
    mates: u64,
    stalemates: u64,
    insufficient: u64,
}

#[test]
fn random_games_match_reference() {
    let mut rng = 0xD1CE_u64;
    let mut seen = Coverage::default();
    for seed in SEEDS {
        for _ in 0..GAMES_PER_SEED {
            play_game(seed, &mut rng, &mut seen);
        }
    }
    println!("{seen:?}");
    assert!(seen.positions > 300_000, "{seen:?}");
    for n in [
        seen.castles,
        seen.en_passant,
        seen.promotions,
        seen.checks,
        seen.mates,
        seen.stalemates,
        seen.insufficient,
    ] {
        assert!(n > 100, "a special case is not being exercised: {seen:?}");
    }
}

fn play_game(seed: &str, rng: &mut u64, seen: &mut Coverage) {
    let mut ours = Position::from_fen(seed).unwrap();
    let initial = ours.clone();
    let mut theirs: Chess = seed
        .parse::<Fen>()
        .unwrap()
        .into_position(CastlingMode::Standard)
        .unwrap();

    for _ in 0..MAX_PLIES {
        seen.positions += 1;
        let fen = ours.to_fen();
        assert_eq!(
            fen,
            Fen::from_position(&theirs, EnPassantMode::Legal).to_string()
        );
        assert_eq!(ours.hash(), ours.compute_hash(), "{fen}");
        // A position rebuilt from FEN must agree with one reached by moves.
        let rebuilt = Position::from_fen(&fen).unwrap();
        assert_eq!(rebuilt.hash(), ours.hash(), "{fen}");
        assert_eq!(ours.in_check(), theirs.is_check(), "{fen}");
        assert_eq!(
            ours.is_insufficient_material(),
            theirs.is_insufficient_material(),
            "{fen}"
        );

        let moves = ours.legal_moves();
        let mut a: Vec<String> = moves.iter().map(|m| m.to_uci()).collect();
        let mut b: Vec<String> = theirs
            .legal_moves()
            .into_iter()
            .map(|m| UciMove::from_move(m, CastlingMode::Standard).to_string())
            .collect();
        a.sort();
        b.sort();
        assert_eq!(a, b, "{fen}");

        seen.checks += ours.in_check() as u64;
        if moves.is_empty() {
            if ours.in_check() {
                seen.mates += 1;
            } else {
                seen.stalemates += 1;
            }
            break;
        }
        if ours.is_insufficient_material() {
            seen.insufficient += 1;
            break;
        }

        // Make and unmake every move, then play one. Special moves are favoured
        // so that they occur often.
        for &mv in moves.iter() {
            let before = ours.clone();
            ours.make(mv);
            assert_eq!(ours.hash(), ours.compute_hash(), "{fen} {mv}");
            assert_eq!(ours.unmake(), Some(mv));
            assert_eq!(ours, before, "{fen} {mv}");
        }
        if seen.positions.is_multiple_of(16) {
            for &m in moves.iter() {
                let theirs_move = m
                    .to_uci()
                    .parse::<UciMove>()
                    .unwrap()
                    .to_move(&theirs)
                    .unwrap();
                assert_eq!(
                    ours.san(m),
                    SanPlus::from_move(theirs.clone(), theirs_move).to_string(),
                    "{fen} {m}"
                );
            }
        }
        let special: Vec<Move> = moves
            .iter()
            .copied()
            .filter(|m| m.is_castle() || m.is_en_passant() || m.promotion().is_some())
            .collect();
        let mv = if !special.is_empty() && next(rng).is_multiple_of(2) {
            special[next(rng) as usize % special.len()]
        } else {
            moves[next(rng) as usize % moves.len()]
        };
        seen.castles += mv.is_castle() as u64;
        seen.en_passant += mv.is_en_passant() as u64;
        seen.promotions += mv.promotion().is_some() as u64;
        if let Some(p) = mv.promotion() {
            assert!(!matches!(p, PieceType::Pawn | PieceType::King));
        }

        let reference = mv
            .to_uci()
            .parse::<UciMove>()
            .unwrap()
            .to_move(&theirs)
            .unwrap();
        assert_eq!(
            ours.san(mv),
            SanPlus::from_move(theirs.clone(), reference).to_string(),
            "{fen} {mv}"
        );
        theirs.play_unchecked(reference);
        ours.make(mv);
    }

    // Unwinding the whole game restores the initial position exactly.
    while ours.unmake().is_some() {}
    assert_eq!(ours, initial);
}
