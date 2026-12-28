//! Exact leaf counts. `GATE` holds the milestone 1 requirements; `EXTRA` covers
//! en passant pins, castling, promotions and discovered checks. Every case is
//! checked against both the literal count and the `shakmaty` library.

use brasswing_core::{Position, perft::perft};
use shakmaty::{CastlingMode, Chess, fen::Fen};

const GATE: &[(&str, u32, u64)] = &[
    (brasswing_core::START_FEN, 5, 4_865_609),
    (
        "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1",
        4,
        4_085_603,
    ),
];

const EXTRA: &[(&str, u32, u64)] = &[
    // Chess Programming Wiki positions 3-6.
    ("8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1", 5, 674_624),
    (
        "r3k2r/Pppp1ppp/1b3nbN/nP6/BBP1P3/q4N2/Pp1P2PP/R2Q1RK1 w kq - 0 1",
        4,
        422_333,
    ),
    (
        "r2q1rk1/pP1p2pp/Q4n2/bbp1p3/Np6/1B3NBn/pPPP1PPP/R3K2R b KQ - 0 1",
        4,
        422_333,
    ),
    (
        "rnbq1k1r/pp1Pbppp/2p5/8/2B5/8/PPP1NnPP/RNBQK2R w KQ - 1 8",
        4,
        2_103_487,
    ),
    (
        "r4rk1/1pp1qppp/p1np1n2/2b1p1B1/2B1P1b1/P1NP1N2/1PP1QPPP/R4RK1 w - - 0 10",
        4,
        3_894_594,
    ),
    // En passant: pins along rank and diagonal, and capture giving check.
    ("3k4/3p4/8/K1P4r/8/8/8/8 b - - 0 1", 6, 1_134_888),
    ("8/8/4k3/8/2p5/8/B2P2K1/8 w - - 0 1", 6, 1_015_133),
    ("8/8/1k6/2b5/2pP4/8/5K2/8 b - d3 0 1", 6, 1_440_467),
    // Castling: giving check, rights lost by rook capture, prevented by attack.
    ("5k2/8/8/8/8/8/8/4K2R w K - 0 1", 6, 661_072),
    ("3k4/8/8/8/8/8/8/R3K3 w Q - 0 1", 6, 803_711),
    ("r3k2r/1b4bq/8/8/8/8/7B/R3K2R w KQkq - 0 1", 4, 1_274_206),
    ("r3k2r/8/3Q4/8/8/5q2/8/R3K2R b KQkq - 0 1", 4, 1_720_476),
    // Promotion, underpromotion, discovered check, stalemate and mate.
    ("2K2r2/4P3/8/8/8/8/8/3k4 w - - 0 1", 6, 3_821_001),
    ("8/8/1P2K3/8/2n5/1q6/8/5k2 b - - 0 1", 5, 1_004_658),
    ("4k3/1P6/8/8/8/8/K7/8 w - - 0 1", 6, 217_342),
    ("8/P1k5/K7/8/8/8/8/8 w - - 0 1", 6, 92_683),
    ("K1k5/8/P7/8/8/8/8/8 w - - 0 1", 6, 2_217),
    ("8/k1P5/8/1K6/8/8/8/8 w - - 0 1", 7, 567_584),
    ("8/8/2k5/5q2/5n2/8/5K2/8 b - - 0 1", 4, 23_527),
];

fn check(cases: &[(&str, u32, u64)]) {
    for &(fen, depth, expected) in cases {
        let mut pos = Position::from_fen(fen).expect(fen);
        let before = pos.clone();
        assert_eq!(perft(&mut pos, depth), expected, "{fen} depth {depth}");
        assert_eq!(pos, before, "perft must leave the position unchanged");

        let reference: Chess = fen
            .parse::<Fen>()
            .unwrap()
            .into_position(CastlingMode::Standard)
            .unwrap();
        assert_eq!(
            shakmaty::perft(&reference, depth),
            expected,
            "shakmaty {fen}"
        );
    }
}

#[test]
fn gate_positions() {
    check(GATE);
}

#[test]
fn extra_positions() {
    check(EXTRA);
}

#[test]
#[ignore = "slow; run with --release -- --ignored"]
fn deep_positions() {
    check(&[
        (brasswing_core::START_FEN, 6, 119_060_324),
        (GATE[1].0, 5, 193_690_690),
        (EXTRA[0].0, 7, 178_633_661),
        (EXTRA[3].0, 5, 89_941_194),
    ]);
}
