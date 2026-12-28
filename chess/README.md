# Brasswing

A UCI chess engine in Rust with its own board representation, search and
evaluation, and a browser app to play against it.

## Play in the browser

**One file, nothing to install:** open `brasswing.html` in a browser. The engine
runs inside the page, compiled to WebAssembly. Rebuild it with `./web-page.sh`
(needs `rustup target add wasm32-unknown-unknown`).

**Or run the local server**, which uses the faster native engine:

You need Rust 1.89 or newer (built and tested with 1.100.1). From this `chess/`
directory:

```sh
cargo run --release -p brasswing-web
```

Then open <http://localhost:8080>. To use another port, add `-- 8123`.

Click a piece and then its destination, or drag it. Castle by moving the king two
squares. "Both sides" turns the engine off, and "Start FEN" sets up a position.

## Status

| Milestone | State |
|---|---|
| M1 Rules and board | gate passed |
| M2 Playable engine | gate passed |
| M3 Browser app | built and browser-tested; **awaiting a game played by the owner** |
| M4 Measurement | not started |
| M5 Search strength | not started |
| M6 Neural evaluation | not started |
| M7 Endgames and research | not started |

No rating has been measured against an external opponent. Each difficulty level
beats the one below it in self-play, by uneven margins; see `DECISIONS.md`.

## Use as a UCI engine

`cargo build --release -p brasswing-uci` produces `target/release/brasswing`.
Options: `Hash`, `Clear Hash`, `Skill Level` (1-8), `Move Overhead`, `Threads`
(fixed at 1 for now).

## Layout

| Path | Contents |
|---|---|
| `crates/core` | rules: board, move generation, FEN, SAN, PGN |
| `crates/search` | evaluation, search, time management, levels |
| `crates/uci` | the engine binary |
| `crates/web` | local server and browser front end |
| `crates/wasm`, `brasswing.html` | single-file browser build |
| `crates/tools`, `match/` | opening book and match scripts |

## Testing

```sh
cargo test --release                              # rules, search, UCI, web API
cargo test --release --test perft -- --ignored    # deeper perft
FASTCHESS=/path/to/fastchess match/selfplay.sh    # 200-game stability gate
FASTCHESS=/path/to/fastchess match/levels.sh      # are lower levels weaker?
```

[fastchess](https://github.com/Disservin/fastchess) is built separately; the
matches here used commit `3d2abf7`.

## Credits

Published techniques, implemented here from their descriptions, mostly on the
[Chess Programming Wiki](https://www.chessprogramming.org/):

- Bitboards and magic bitboards (magic search popularised by Tord Romstad;
  "fancy" variable shifts by Pradyumna Kannan).
- Zobrist hashing (Albert Zobrist), with keys and the magic search seeded from
  SplitMix64 (Steele, Lea, Flood).
- Alpha-beta search (Knuth and Moore), iterative deepening, quiescence search,
  transposition tables, MVV-LVA ordering, triangular PV table.
- Tapered evaluation with piece-square tables.
- Perft test positions from the Chess Programming Wiki and Martin Sedlak's set.
