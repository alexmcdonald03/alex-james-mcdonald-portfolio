#!/usr/bin/env bash
# Measures each difficulty level against the one below it. Elo figures are
# relative, from self-play, and say nothing about human ratings.
#   FASTCHESS=/path/to/fastchess match/levels.sh
set -euo pipefail
cd "$(dirname "$0")/.."
FASTCHESS=${FASTCHESS:-fastchess}
OUT=match/out
mkdir -p "$OUT"
cargo build --release -q -p brasswing-uci
ENGINE=$PWD/$OUT/brasswing-levels
cp target/release/brasswing "$ENGINE"

# pair <stronger level> <weaker level> <openings> <seconds per move: weaker> <stronger>
pair() {
    echo "=== level $1 vs level $2"
    "$FASTCHESS" \
        -engine cmd="$ENGINE" name="L$1" option."Skill Level"="$1" st="$5" \
        -engine cmd="$ENGINE" name="L$2" option."Skill Level"="$2" st="$4" \
        -each option.Hash=16 timemargin=100 \
        -openings file=match/books/openings.epd format=epd order=sequential \
        -rounds "$3" -games 2 -repeat -concurrency 3 \
        -pgnout file="$OUT/level-$1-$2.pgn" \
        -log file="$OUT/level-$1-$2.log" level=warn |
        sed -n '/^Results of/,/^Ptnml/p'
    rm -f config.json
}

rm -f "$OUT"/level-*
for low in 1 2 3 4 5; do
    pair $((low + 1)) $low 50 1 1
done
pair 7 6 20 1 1
pair 8 7 10 1 5
