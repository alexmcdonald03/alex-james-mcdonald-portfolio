//! Behavioural tests of the search: mates, draws, limits and legality.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use brasswing_core::Position;
use brasswing_search::{Info, Limits, Searcher};

fn searcher() -> Searcher {
    Searcher::new(8, Arc::new(AtomicBool::new(false)))
}

fn depth(d: u32) -> Limits {
    Limits {
        depth: Some(d),
        ..Limits::default()
    }
}

fn solve(fen: &str, d: u32) -> Info {
    let pos = Position::from_fen(fen).unwrap();
    searcher().search(&pos, depth(d), |_| {}).unwrap()
}

/// Every move of the line must be legal in turn.
fn assert_line_is_legal(pos: &Position, info: &Info) {
    let mut p = pos.clone();
    for mv in &info.pv {
        assert!(
            p.legal_moves().contains(mv),
            "illegal {mv} in {:?}",
            info.pv
        );
        p.make(*mv);
    }
}

#[test]
fn finds_mates() {
    for (fen, n, first) in [
        ("6k1/5ppp/8/8/8/8/8/R5K1 w - - 0 1", 1, "a1a8"),
        (
            "r1bqkb1r/pppp1ppp/2n2n2/4p2Q/2B1P3/8/PPPP1PPP/RNB1K1NR w KQkq - 4 4",
            1,
            "h5f7",
        ),
        // Back-rank sacrifice: 1.Qxd8+ Rxd8 2.Rxd8#.
        ("r2r2k1/5ppp/8/8/8/8/3Q1PPP/3R2K1 w - - 0 1", 2, "d2d8"),
    ] {
        let info = solve(fen, 6);
        assert_eq!(info.mate_in(), Some(n), "{fen} {info:?}");
        assert_eq!(info.pv[0].to_uci(), first, "{fen}");
        assert_eq!(info.pv.len() as i32, 2 * n - 1, "{fen} {info:?}");
    }
}

#[test]
fn reports_being_mated() {
    let info = solve("7k/5K2/8/8/8/8/8/6R1 b - - 0 1", 6);
    assert_eq!(info.mate_in(), Some(-1), "{info:?}");
}

#[test]
fn no_legal_moves_gives_no_result() {
    for fen in [
        "7k/5Q2/6K1/8/8/8/8/8 b - - 0 1",
        "R5k1/5ppp/8/8/8/8/8/6K1 b - - 0 1",
    ] {
        let pos = Position::from_fen(fen).unwrap();
        assert!(searcher().search(&pos, depth(4), |_| {}).is_none());
    }
}

#[test]
fn takes_a_hanging_queen() {
    let info = solve("4k3/8/8/3q4/8/8/8/3RK3 w - - 0 1", 4);
    assert_eq!(info.pv[0].to_uci(), "d1d5");
}

#[test]
fn prefers_repetition_when_losing() {
    // White has a queen against two rooks and a knight, but can repeat checks.
    let mut pos = Position::from_fen("6k1/5p1p/8/8/8/rrn5/5PPP/4Q1K1 w - - 0 1").unwrap();
    for m in ["e1e8", "g8g7", "e8e5", "g7g8"] {
        pos.make(pos.parse_move(m).unwrap());
    }
    let info = searcher().search(&pos, depth(5), |_| {}).unwrap();
    assert_eq!(info.score, 0, "{info:?}");
    assert_eq!(info.pv[0].to_uci(), "e5e8", "{info:?}");
}

#[test]
fn node_limit_is_respected() {
    let limits = Limits {
        nodes: Some(5_000),
        ..Limits::default()
    };
    let info = searcher()
        .search(&Position::startpos(), limits, |_| {})
        .unwrap();
    assert!(info.nodes <= 5_001, "{}", info.nodes);
}

#[test]
fn time_limit_and_stop_are_respected() {
    let pos = Position::startpos();
    let limits = Limits {
        hard_time: Some(Duration::from_millis(100)),
        ..Limits::default()
    };
    let start = Instant::now();
    searcher().search(&pos, limits, |_| {}).unwrap();
    assert!(start.elapsed() < Duration::from_millis(400));

    // A stop raised before the search begins still yields a legal move.
    let stop = Arc::new(AtomicBool::new(false));
    stop.store(true, Ordering::Relaxed);
    let info = Searcher::new(1, stop)
        .search(&pos, Limits::default(), |_| {})
        .unwrap();
    assert_line_is_legal(&pos, &info);
}

#[test]
fn every_move_and_line_is_legal() {
    // Small table and tiny limits, to stress collisions and aborted searches.
    let mut s = Searcher::new(1, Arc::new(AtomicBool::new(false)));
    let mut rng = 7u64;
    for game in 0..40 {
        let mut pos = Position::startpos();
        for ply in 0..160 {
            if pos.outcome().is_some() {
                break;
            }
            rng = rng.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
            let limits = Limits {
                nodes: Some(1 + (rng >> 33) % 600),
                noise: if game % 2 == 0 { 0 } else { 200 },
                seed: game,
                ..Limits::default()
            };
            let info = s.search(&pos, limits, |_| {}).unwrap();
            assert_line_is_legal(&pos, &info);
            // Alternate engine and random moves to reach unusual positions.
            let moves = pos.legal_moves();
            let mv = if ply % 3 == 0 {
                moves[(rng >> 40) as usize % moves.len()]
            } else {
                info.pv[0]
            };
            pos.make(mv);
        }
    }
}

/// Lines through drawn positions once carried moves left over from a sibling
/// branch (found by fastchess, not by the tests above). Play out low-material
/// endings, where drawing captures are common, and check every reported line.
#[test]
fn lines_through_draws_are_legal() {
    let mut s = searcher();
    let mut rng = 11u64;
    for fen in [
        "8/5p2/8/2BK4/8/6k1/6p1/8 w - - 6 69",
        "8/8/4k3/8/2pp4/8/3B2K1/8 w - - 0 1",
        "8/2k5/3p4/8/3N4/5p2/4K3/8 w - - 0 1",
        "8/1p2k3/8/8/8/2b5/1P1PK3/8 w - - 0 1",
        "8/8/3k4/3q4/8/3R4/3K4/8 w - - 90 90",
    ] {
        for _ in 0..30 {
            let mut pos = Position::from_fen(fen).unwrap();
            for _ in 0..40 {
                if pos.outcome().is_some() {
                    break;
                }
                s.search(&pos, depth(4), |info| assert_line_is_legal(&pos, info));
                rng = rng.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
                let moves = pos.legal_moves();
                pos.make(moves[(rng >> 33) as usize % moves.len()]);
            }
        }
    }
}
