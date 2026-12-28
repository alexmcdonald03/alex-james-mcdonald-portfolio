//! Draw rules, FEN validation and rejection of illegal input.

use brasswing_core::{Color, Outcome, Position, START_FEN};

fn pos(fen: &str) -> Position {
    Position::from_fen(fen).expect(fen)
}

fn play(p: &mut Position, moves: &str) {
    for m in moves.split_whitespace() {
        let mv = p.parse_move(m).unwrap_or_else(|| panic!("illegal {m}"));
        p.make(mv);
    }
}

#[test]
fn threefold_repetition() {
    let mut p = Position::startpos();
    play(&mut p, "g1f3 g8f6 f3g1 f6g8");
    assert_eq!(p.repetitions(), 1);
    assert_eq!(p.outcome(), None);
    play(&mut p, "g1f3 g8f6 f3g1");
    assert_eq!(p.outcome(), None);
    play(&mut p, "f6g8");
    assert_eq!(p.repetitions(), 2);
    assert_eq!(p.outcome(), Some(Outcome::ThreefoldRepetition));
    p.unmake();
    assert_eq!(p.outcome(), None);
}

#[test]
fn repetition_distinguishes_castling_rights() {
    let mut p = pos("r3k2r/8/8/8/8/8/8/R3K2R w KQkq - 0 1");
    // Returning the rooks does not return the castling rights.
    play(&mut p, "h1g1 h8g8 g1h1 g8h8");
    assert_eq!(p.repetitions(), 0);
    play(&mut p, "h1g1 h8g8 g1h1 g8h8");
    assert_eq!(p.repetitions(), 1);
}

#[test]
fn en_passant_square_only_when_legally_capturable() {
    // No black pawn can capture: the positions before and after must hash alike.
    let mut p = Position::startpos();
    play(&mut p, "e2e4");
    assert_eq!(p.en_passant_square(), None);

    let mut p = pos("4k3/3p4/8/4P3/8/8/8/4K3 b - - 0 1");
    play(&mut p, "d7d5");
    assert!(p.en_passant_square().is_some());
    assert!(p.parse_move("e5d6").is_some());

    // The capturing pawn is pinned on the rank: capturing would expose the king.
    let mut p = pos("8/3p4/8/K3P2r/8/8/8/4k3 b - - 0 1");
    play(&mut p, "d7d5");
    assert_eq!(p.en_passant_square(), None);
    assert!(p.parse_move("e5d6").is_none());
    // The same is true when the square arrives in a FEN.
    let p = pos("8/8/8/K2pP2r/8/8/8/4k3 w - d6 0 2");
    assert_eq!(p.en_passant_square(), None);
}

#[test]
fn fifty_move_rule() {
    let mut p = pos("4k3/8/8/8/8/8/8/R3K3 w - - 99 80");
    assert_eq!(p.outcome(), None);
    play(&mut p, "a1a2");
    assert_eq!(p.outcome(), Some(Outcome::FiftyMoveRule));
}

#[test]
fn checkmate_beats_fifty_move_rule() {
    let mut p = pos("6k1/5ppp/8/8/8/8/8/R5K1 w - - 99 80");
    play(&mut p, "a1a8");
    assert_eq!(
        p.outcome(),
        Some(Outcome::Checkmate {
            winner: Color::White
        })
    );
}

#[test]
fn stalemate() {
    let p = pos("7k/5Q2/6K1/8/8/8/8/8 b - - 0 1");
    assert_eq!(p.outcome(), Some(Outcome::Stalemate));
}

#[test]
fn insufficient_material() {
    for fen in [
        "4k3/8/8/8/8/8/8/4K3 w - - 0 1",
        "4k3/8/8/8/8/8/8/4KN2 w - - 0 1",
        "4k3/8/8/8/8/8/8/4KB2 w - - 0 1",
        "2b1k3/8/8/8/8/8/8/4KB2 w - - 0 1", // both bishops on light squares
    ] {
        assert!(pos(fen).is_insufficient_material(), "{fen}");
    }
    for fen in [
        "4kb2/8/8/8/8/8/8/4KB2 w - - 0 1", // opposite-coloured bishops
        "4k3/8/8/8/8/8/8/3NKN2 w - - 0 1",
        "4kn2/8/8/8/8/8/8/4KN2 w - - 0 1",
        "4k3/8/8/8/8/8/4P3/4K3 w - - 0 1",
        "4k3/8/8/8/8/8/8/4KR2 w - - 0 1",
    ] {
        assert!(!pos(fen).is_insufficient_material(), "{fen}");
    }
}

#[test]
fn illegal_and_malformed_moves_are_rejected() {
    let p = Position::startpos();
    for bad in [
        "e2e5", "e1g1", "e7e5", "e2e4q", "0000", "", "e2", "e2e4 ", "E2E4", "z9z9", "é2e4",
    ] {
        assert!(p.parse_move(bad).is_none(), "{bad:?}");
    }
    // A promotion must name its piece.
    let p = pos("4k3/P7/8/8/8/8/8/4K3 w - - 0 1");
    assert!(p.parse_move("a7a8").is_none());
    assert!(p.parse_move("a7a8k").is_none());
    assert!(p.parse_move("a7a8n").is_some());
}

#[test]
fn invalid_fens_are_rejected() {
    for bad in [
        "",
        "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR",
        "8/8/8/8/8/8/8/8 w - - 0 1",                 // no kings
        "4k3/8/8/8/8/8/8/3KK3 w - - 0 1",            // two white kings
        "4k3/8/8/8/8/8/8/4K2P w - - 0 1",            // pawn on rank 1
        "4k3/8/8/8/8/8/8/4K3 x - - 0 1",             // side
        "4k3/8/8/8/8/8/8/4K3 w K - 0 1",             // castling without rook
        "4k3/8/8/8/8/8/8/4K2R w KK - 0 1",           // repeated right
        "4k3/8/8/8/8/8/8/4K3 w - e6 0 1",            // en passant without pawn
        "4k3/8/8/8/8/8/8/4K3 w - - x 1",             // clock
        "4k3/8/8/8/8/8/8/4K3 w - - 0 1 extra",       // field count
        "4k3/9/8/8/8/8/8/4K3 w - - 0 1",             // bad digit
        "4k3/8/8/8/8/8/8/4K4 w - - 0 1",             // rank too long
        "4k3/8/8/8/8/8/4R3/4K3 w - - 0 1",           // side not to move in check
        "QQQQkQQQ/QQQQQQQQ/8/8/8/8/8/4K3 w - - 0 1", // impossible material
    ] {
        assert!(Position::from_fen(bad).is_err(), "{bad:?}");
    }
}

#[test]
fn fen_round_trips() {
    for fen in [
        START_FEN,
        "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1",
        "rnbqkbnr/ppp1p1pp/8/3pPp2/8/8/PPPP1PPP/RNBQKBNR w KQkq f6 0 3",
        "8/8/8/4k3/8/8/8/4K3 b - - 42 117",
    ] {
        assert_eq!(pos(fen).to_fen(), fen);
    }
    assert_eq!(
        pos("8/8/8/4k3/8/8/8/4K3 w - -").to_fen(),
        "8/8/8/4k3/8/8/8/4K3 w - - 0 1"
    );
}
