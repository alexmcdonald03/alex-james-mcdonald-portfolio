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

## M2: playable engine

- **Search.** Plain fail-soft alpha-beta with iterative deepening. PVS and every
  pruning or ordering refinement are held back for M5, so that each one can be
  measured on its own.
- **Move ordering.** Table move, captures by victim then attacker, queen
  promotions, everything else in generation order.
- **Draws in search.** One earlier occurrence of a position scores as a draw.
- **Table cutoffs.** An exact score inside the window is searched again, which
  keeps the reported line complete. Cutoffs are disabled when the 50-move clock
  is at 90 or more.
- **Evaluation.** Tapered material and piece-square terms generated from rules
  written for this project. They are untuned, and deliberately not copied from
  any published engine table.
- **Time.** Soft budget of remaining/25 plus 3/4 of the increment, hard budget
  four times that, never above 70% of the clock. 20 ms overhead by default.
- **Bad input.** An illegal `position` command is rejected whole, and `go` then
  answers `bestmove 0000` rather than searching some other position.
- **Referee.** fastchess (MIT, built from source at commit `3d2abf7`) referees
  matches. It is an external tool, neither vendored nor linked.
- **Bug found by the referee.** Quiescence left a stale line behind when a child
  was an immediate draw, so reported lines could contain illegal moves. Played
  moves were unaffected. Fixed, with a regression test verified to fail on the
  old code.

## M3: browser app

- **Stateless server.** The browser sends the start position and moves; the
  server replays and validates them on every request.
- **Dependencies.** `tiny_http` and `serde_json` in the web crate only.
- **Exposure.** Listens on 127.0.0.1 and checks the `Host` header.
- **Levels.** Depth limit plus a bounded, position-fixed evaluation error. The
  same levels are the UCI `Skill Level` option, so their order can be measured.
  The transposition table is cleared before each weakened move.
- **Analysis** is always full strength (1 s), whatever the opponent level.
