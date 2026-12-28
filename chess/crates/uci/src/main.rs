//! The Universal Chess Interface front end.

use std::io::BufRead;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::JoinHandle;
use std::time::Duration;

use brasswing_core::perft::perft;
use brasswing_core::{Color, Position};
use brasswing_search::{Info, Limits, Searcher, level, time};

const NAME: &str = "Brasswing";
const DEFAULT_HASH_MB: usize = 16;
const MAX_HASH_MB: usize = 4096;
const DEFAULT_OVERHEAD_MS: u64 = 20;

struct Engine {
    /// `None` only if the previous position command was rejected, so that we
    /// never answer for a position the interface did not mean.
    position: Option<Position>,
    stop: Arc<AtomicBool>,
    /// The searcher is lent to the search thread and returned when it ends.
    idle: Option<Searcher>,
    running: Option<JoinHandle<Searcher>>,
    overhead: Duration,
    hash_mb: usize,
    /// Below `level::MAX` the engine is deliberately weakened.
    level: u8,
    /// Varies the weakened play from game to game.
    seed: u64,
}

impl Engine {
    fn new() -> Engine {
        Engine {
            position: Some(Position::startpos()),
            stop: Arc::new(AtomicBool::new(false)),
            idle: None,
            running: None,
            overhead: Duration::from_millis(DEFAULT_OVERHEAD_MS),
            hash_mb: DEFAULT_HASH_MB,
            level: level::MAX,
            seed: new_seed(),
        }
    }

    /// Stop any search and wait for it, then give access to the searcher.
    fn searcher(&mut self) -> &mut Searcher {
        self.finish();
        self.idle
            .get_or_insert_with(|| Searcher::new(self.hash_mb, self.stop.clone()))
    }

    fn finish(&mut self) {
        if let Some(handle) = self.running.take() {
            self.stop.store(true, Ordering::Relaxed);
            // If the search thread panicked, a fresh searcher is made later.
            self.idle = handle.join().ok();
        }
    }

    fn set_position(&mut self, args: &[&str]) {
        self.position = match parse_position(args) {
            Ok(p) => Some(p),
            Err(e) => {
                println!("info string error: {e}");
                None
            }
        };
    }

    fn set_option(&mut self, args: &[&str]) {
        // setoption name <words...> [value <words...>]
        let value_at = args.iter().position(|&a| a == "value");
        let name_end = value_at.unwrap_or(args.len());
        let name = args.get(1..name_end).unwrap_or(&[]).join(" ");
        let value = value_at.map_or(String::new(), |i| args[i + 1..].join(" "));
        match name.to_ascii_lowercase().as_str() {
            "hash" => {
                if let Ok(mb) = value.parse::<usize>() {
                    let mb = mb.clamp(1, MAX_HASH_MB);
                    self.hash_mb = mb;
                    self.searcher().resize_hash(mb);
                }
            }
            "clear hash" => self.searcher().clear(),
            "move overhead" => {
                if let Ok(ms) = value.parse::<u64>() {
                    self.overhead = Duration::from_millis(ms.min(5_000));
                }
            }
            "threads" => {}
            "skill level" => {
                if let Ok(n) = value.parse::<u8>() {
                    self.level = n.clamp(1, level::MAX);
                }
            }
            _ => println!("info string unknown option '{name}'"),
        }
    }

    fn go(&mut self, args: &[&str]) {
        self.finish();
        let Some(pos) = self.position.clone() else {
            println!("bestmove 0000");
            return;
        };
        if args.first() == Some(&"perft") {
            if let Some(d) = args.get(1).and_then(|d| d.parse().ok()) {
                println!("nodes {}", perft(&mut pos.clone(), d));
            }
            return;
        }
        let (mut limits, infinite) = parse_limits(args, pos.side_to_move(), self.overhead);
        let weakened = self.level < level::MAX;
        if weakened {
            level::weaken(&mut limits, self.level, self.seed);
        }
        self.searcher();
        if weakened {
            // Knowledge kept from earlier moves would add strength.
            self.searcher().clear();
        }
        let mut searcher = self.idle.take().expect("searcher was just created");
        let stop = self.stop.clone();
        stop.store(false, Ordering::Relaxed);
        self.running = Some(std::thread::spawn(move || {
            let best = searcher.search(&pos, limits, print_info);
            // The protocol forbids answering an infinite search before "stop".
            while infinite && !stop.load(Ordering::Relaxed) {
                std::thread::sleep(Duration::from_millis(2));
            }
            match best.and_then(|i| i.pv.first().copied()) {
                Some(mv) => println!("bestmove {mv}"),
                None => println!("bestmove 0000"),
            }
            searcher
        }));
    }
}

fn new_seed() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos() as u64)
}

fn parse_position(args: &[&str]) -> Result<Position, String> {
    let moves_at = args.iter().position(|&a| a == "moves");
    let setup = &args[..moves_at.unwrap_or(args.len())];
    let mut pos = match setup.first() {
        Some(&"startpos") => Position::startpos(),
        Some(&"fen") => Position::from_fen(&setup[1..].join(" ")).map_err(|e| e.to_string())?,
        _ => return Err("expected 'startpos' or 'fen'".into()),
    };
    if let Some(i) = moves_at {
        for text in &args[i + 1..] {
            let mv = pos
                .parse_move(text)
                .ok_or_else(|| format!("illegal move '{text}' in {}", pos.to_fen()))?;
            pos.make(mv);
        }
    }
    Ok(pos)
}

fn parse_limits(args: &[&str], side: Color, overhead: Duration) -> (Limits, bool) {
    let number = |key: &str| -> Option<i64> {
        let i = args.iter().position(|&a| a == key)?;
        args.get(i + 1)?.parse().ok()
    };
    // Some interfaces report a slightly negative clock.
    let millis = |key| number(key).map(|n| Duration::from_millis(n.max(0) as u64));

    let infinite = args.contains(&"infinite") || args.contains(&"ponder");
    let mut limits = Limits {
        depth: number("depth")
            .or(number("mate").map(|m| m * 2))
            .map(|d| d.clamp(1, 255) as u32),
        nodes: number("nodes").map(|n| n.max(1) as u64),
        ..Limits::default()
    };
    let (time_key, inc_key) = match side {
        Color::White => ("wtime", "winc"),
        Color::Black => ("btime", "binc"),
    };
    if let Some(t) = millis("movetime") {
        limits.hard_time = Some(t.saturating_sub(overhead).max(Duration::from_millis(1)));
    } else if let Some(remaining) = millis(time_key) {
        let b = time::budget(
            remaining,
            millis(inc_key).unwrap_or_default(),
            number("movestogo").map(|n| n.max(1) as u32),
            overhead,
        );
        limits.soft_time = Some(b.soft);
        limits.hard_time = Some(b.hard);
    }
    (limits, infinite)
}

fn print_info(info: &Info) {
    let score = match info.mate_in() {
        Some(m) => format!("mate {m}"),
        None => format!("cp {}", info.score),
    };
    let ms = info.time.as_millis();
    let nps = (info.nodes as f64 / info.time.as_secs_f64().max(1e-6)) as u64;
    let pv: Vec<String> = info.pv.iter().map(|m| m.to_uci()).collect();
    println!(
        "info depth {} seldepth {} score {score} nodes {} nps {nps} hashfull {} time {ms} pv {}",
        info.depth,
        info.seldepth,
        info.nodes,
        info.hashfull,
        pv.join(" ")
    );
}

fn main() {
    let mut engine = Engine::new();
    for line in std::io::stdin().lock().lines() {
        let Ok(line) = line else { break };
        let words: Vec<&str> = line.split_whitespace().collect();
        let Some((&command, args)) = words.split_first() else {
            continue;
        };
        match command {
            "uci" => {
                println!("id name {NAME} {}", env!("CARGO_PKG_VERSION"));
                println!("id author the Brasswing authors");
                println!(
                    "option name Hash type spin default {DEFAULT_HASH_MB} min 1 max {MAX_HASH_MB}"
                );
                println!("option name Clear Hash type button");
                println!(
                    "option name Skill Level type spin default {0} min 1 max {0}",
                    level::MAX
                );
                println!("option name Threads type spin default 1 min 1 max 1");
                println!(
                    "option name Move Overhead type spin default {DEFAULT_OVERHEAD_MS} min 0 max 5000"
                );
                println!("uciok");
            }
            "isready" => {
                if engine.running.is_none() {
                    engine.searcher();
                }
                println!("readyok");
            }
            "ucinewgame" => {
                engine.seed = new_seed();
                engine.searcher().clear();
            }
            "setoption" => engine.set_option(args),
            "position" => engine.set_position(args),
            "go" => engine.go(args),
            "stop" => engine.finish(),
            "d" => match &engine.position {
                Some(p) => println!("fen {}\nkey {:016x}", p.to_fen(), p.hash()),
                None => println!("info string no valid position"),
            },
            "quit" => break,
            _ => println!("info string unknown command '{command}'"),
        }
    }
    engine.finish();
}
