# Decisions

Newest milestone last. The working name of the engine is **Brasswing**.

## M1: rules and board

- **Location.** The engine lives in `chess/` as its own Cargo workspace. The
  portfolio page at the repository root is untouched.
- **Crates.** `crates/core` holds only the rules. Search, UCI, match tooling and
  the web UI will be separate crates that depend on it.
- **Board.** Piece bitboards plus a mailbox array, kept in step by two private
  functions (`put`, `take`).
- **Sliding attacks.** Magic bitboards, with no dependence on PEXT. The magics
  come from our own seeded search (`examples/find_magics.rs`) and are committed
  as constants: searching at startup cost about 190 ms per launch, which matters
  for match play.
- **Move generation.** Fully legal, using check and pin masks. Nothing relies on
  make-then-test filtering.
- **Untrusted moves.** `Position::make` requires a generated move. Text input
  goes through `Position::parse_move`, which only returns members of the legal
  move list. A move from the transposition table must be checked the same way
  (M2).
- **En passant.** The square is recorded only when a legal capture exists, so
  FIDE-identical positions hash identically and repetition detection is right.
- **Draws.** Threefold repetition and the 50-move rule end the game
  automatically, as match tools do. Checkmate takes precedence.
- **FEN.** Positions that would break invariants are rejected (king count, pawns
  on end ranks, impossible material, stale castling rights, side not to move in
  check). The material limit is what bounds the move list at 256.
- **Reference library.** `shakmaty` (GPL-3.0) is a dev-dependency used only in
  tests. It is not linked into any shipped binary and must stay that way.
