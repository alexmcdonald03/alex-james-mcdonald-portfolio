//! Turns opening lines (UCI moves, one line each) into an EPD opening book,
//! rejecting illegal moves and duplicate positions.
//! `cargo run -p brasswing-tools --bin book -- match/books/openings.txt > match/books/openings.epd`

use std::collections::HashSet;

use brasswing_core::Position;

fn main() {
    let Some(path) = std::env::args().nth(1) else {
        eprintln!("usage: book <lines.txt>");
        std::process::exit(2);
    };
    let text = std::fs::read_to_string(&path).expect("cannot read input");
    let mut seen = HashSet::new();
    for (number, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let mut pos = Position::startpos();
        for word in line.split_whitespace() {
            let Some(mv) = pos.parse_move(word) else {
                eprintln!("{path}:{}: illegal move {word}", number + 1);
                std::process::exit(1);
            };
            pos.make(mv);
        }
        if !seen.insert(pos.hash()) {
            eprintln!("{path}:{}: duplicate position", number + 1);
            std::process::exit(1);
        }
        println!("{}", pos.to_fen());
    }
    eprintln!("{} openings", seen.len());
}
