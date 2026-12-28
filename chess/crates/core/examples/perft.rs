//! `cargo run --release -p brasswing-core --example perft -- <depth> [fen] [--divide]`

use brasswing_core::{Position, START_FEN, perft::perft};

fn main() {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let divide = args.iter().any(|a| a == "--divide");
    args.retain(|a| a != "--divide");
    let Some(depth) = args.first().and_then(|d| d.parse::<u32>().ok()) else {
        eprintln!("usage: perft <depth> [fen] [--divide]");
        std::process::exit(2);
    };
    let fen = args.get(1).map_or(START_FEN, String::as_str);
    let mut pos = match Position::from_fen(fen) {
        Ok(p) => p,
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(2);
        }
    };
    let start = std::time::Instant::now();
    let nodes = if divide && depth > 0 {
        let mut total = 0;
        for &mv in pos.legal_moves().iter() {
            pos.make(mv);
            let n = perft(&mut pos, depth - 1);
            pos.unmake();
            println!("{mv}: {n}");
            total += n;
        }
        total
    } else {
        perft(&mut pos, depth)
    };
    let secs = start.elapsed().as_secs_f64();
    println!(
        "nodes {nodes} time {secs:.3}s nps {:.0}",
        nodes as f64 / secs.max(1e-9)
    );
}
