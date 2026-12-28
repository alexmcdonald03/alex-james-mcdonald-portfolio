# Brasswing

A UCI chess engine in Rust with its own board representation, search and
evaluation. Under construction.

| Milestone | State |
|---|---|
| M1 Rules and board | gate passed |
| M2 Playable engine | not started |
| M3 Browser app | not started |
| M4 Measurement | not started |
| M5 Search strength | not started |
| M6 Neural evaluation | not started |
| M7 Endgames and research | not started |

No strength has been measured yet.

## Testing the rules

```sh
cargo test --release                              # M1 gate
cargo test --release --test perft -- --ignored    # deeper perft
cargo run --release -p brasswing-core --example perft -- 6
```

## Credits

Published techniques used, implemented here from their descriptions, mostly on
the [Chess Programming Wiki](https://www.chessprogramming.org/):

- Bitboards and magic bitboards (magic search popularised by Tord Romstad;
  "fancy" variable shifts by Pradyumna Kannan).
- Zobrist hashing (Albert Zobrist), with keys from SplitMix64 (Steele, Lea, Flood).
- Perft test positions from the Chess Programming Wiki and Martin Sedlak's set.
