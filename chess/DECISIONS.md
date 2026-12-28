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

### Measured level order (2026-12-28)

Each level played the one below it. Conditions: cloud container, 4 cores Intel
Xeon 2.1 GHz, fastchess 3d2abf7, 3 games at once, 1 thread, 16 MB hash,
`match/books/openings.epd` in paired games, 1 s/move (level 8: 5 s/move). No
illegal moves, crashes or time losses. Elo differences and 95% intervals are
fastchess's, relative and from self-play only.

| Match | Games | W-L-D | Score | Elo difference |
|---|---|---|---|---|
| L2 v L1 | 100 | 68-17-15 | 75.5% | +196 ± 73 |
| L3 v L2 | 100 | 92-5-3 | 93.5% | +463 ± 148 |
| L4 v L3 | 100 | 88-3-9 | 92.5% | +436 ± 135 |
| L5 v L4 | 100 | 74-14-12 | 80.0% | +241 ± 78 |
| L6 v L5 | 100 | 76-11-13 | 82.5% | +269 ± 76 |
| L7 v L6 | 40 | 37-1-2 | 95.0% | too one-sided to estimate |
| L8 v L7 | 20 | 14-3-3 | 77.5% | +215 ± 142 |

Every level beats the one below, but the steps are uneven, and the large ones
(2 to 3, 3 to 4, 6 to 7) leave wide gaps to fill.

The 200-game stability gate was rerun on this build (5+0.05): 200 normal
terminations, no warnings; identical engines scored 72-81-47 (-16 ± 36).

### Single-file page (2026-12-28)

- The owner asked for the app as HTML. `brasswing.html` holds the same front end
  plus our core, search and web API compiled to WebAssembly (no bindgen), with
  move choice and analysis in separate workers.
- It is committed so it can be opened without a toolchain; rebuild it with
  `./web-page.sh` whenever the engine or front end changes.
- The browser engine is slower than the native one (one measurement: about 1.0M
  nodes in a 1 s analysis, against about 3.3M nodes/s natively), so the
  time-limited levels 7 and 8 play weaker there. Level matches were native.
