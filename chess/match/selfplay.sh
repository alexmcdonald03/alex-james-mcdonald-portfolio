#!/usr/bin/env bash
# Self-play stability test refereed by fastchess: every opening twice, colours
# reversed. Fails on any illegal move, crash, disconnect or time loss.
#   FASTCHESS=/path/to/fastchess match/selfplay.sh [time-control] [rounds]
set -euo pipefail
cd "$(dirname "$0")/.."
FASTCHESS=${FASTCHESS:-fastchess}
TC=${1:-5+0.05}
ROUNDS=${2:-100}
CONCURRENCY=${CONCURRENCY:-3}
OUT=match/out
mkdir -p "$OUT"
rm -f "$OUT"/selfplay.{pgn,log,txt} config.json
cargo build --release -q -p brasswing-uci
# Test a copy, so that rebuilding during a long match cannot swap the engine.
ENGINE=$PWD/$OUT/brasswing-under-test
cp target/release/brasswing "$ENGINE"
"$FASTCHESS" \
    -engine cmd="$ENGINE" name=A -engine cmd="$ENGINE" name=B \
    -each tc="$TC" option.Hash=16 \
    -openings file=match/books/openings.epd format=epd order=sequential \
    -rounds "$ROUNDS" -games 2 -repeat -concurrency "$CONCURRENCY" \
    -pgnout file="$OUT/selfplay.pgn" \
    -log file="$OUT/selfplay.log" level=warn \
    | tee "$OUT/selfplay.txt"
rm -f config.json
echo "--- termination tally"
grep -o '\[Termination "[^"]*"\]' "$OUT/selfplay.pgn" | sort | uniq -c || true
echo "games: $(grep -c '^\[Result ' "$OUT/selfplay.pgn")"
if grep -qiE 'illegal|disconnect|stall|crash|loses on time|forfeits on time|time forfeit|abandoned' \
    "$OUT/selfplay.pgn" "$OUT/selfplay.log" "$OUT/selfplay.txt"; then
    echo "FAIL: see $OUT"
    exit 1
fi
echo "PASS"
