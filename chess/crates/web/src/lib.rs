//! The JSON API behind the browser app.
//!
//! The server keeps no game state: each request carries the starting position
//! and the moves so far, and every move is checked against the legal move list
//! before use.

use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use brasswing_core::san::{PgnTags, pgn};
use brasswing_core::{Color, Move, Outcome, Position};
use brasswing_search::{Info, Limits, Searcher, level};
use serde::Deserialize;
use serde_json::{Value, json};

const MAX_PLIES: usize = 2_000;
const ANALYSIS_TIME: Duration = Duration::from_millis(1_000);
const HASH_MB: usize = 32;

#[derive(Deserialize)]
pub struct Request {
    /// Starting position; the normal start if absent.
    fen: Option<String>,
    #[serde(default)]
    moves: Vec<String>,
    #[serde(default)]
    level: Option<u8>,
    #[serde(default)]
    seed: u64,
    #[serde(default)]
    white: String,
    #[serde(default)]
    black: String,
    #[serde(default)]
    date: String,
}

struct Game {
    start: Position,
    position: Position,
    moves: Vec<Move>,
    san: Vec<String>,
}

fn replay(request: &Request) -> Result<Game, String> {
    let start = match &request.fen {
        Some(f) => Position::from_fen(f).map_err(|e| e.to_string())?,
        None => Position::startpos(),
    };
    if request.moves.len() > MAX_PLIES {
        return Err("game too long".into());
    }
    let mut position = start.clone();
    let mut moves = Vec::new();
    let mut san = Vec::new();
    for text in &request.moves {
        if position.outcome().is_some() {
            return Err("moves after the game ended".into());
        }
        let mv = position
            .parse_move(text)
            .ok_or_else(|| format!("illegal move '{text}'"))?;
        san.push(position.san(mv));
        position.make(mv);
        moves.push(mv);
    }
    Ok(Game {
        start,
        position,
        moves,
        san,
    })
}

fn outcome_json(outcome: Outcome) -> Value {
    let reason = match outcome {
        Outcome::Checkmate {
            winner: Color::White,
        } => "White wins by checkmate",
        Outcome::Checkmate { .. } => "Black wins by checkmate",
        Outcome::Stalemate => "Draw by stalemate",
        Outcome::InsufficientMaterial => "Draw by insufficient material",
        Outcome::FiftyMoveRule => "Draw by the 50-move rule",
        Outcome::ThreefoldRepetition => "Draw by threefold repetition",
    };
    json!({ "result": outcome.result_str(), "reason": reason })
}

fn state_json(game: &Game) -> Value {
    let pos = &game.position;
    let outcome = pos.outcome();
    let legal: Vec<String> = if outcome.is_some() {
        Vec::new()
    } else {
        pos.legal_moves().iter().map(|m| m.to_uci()).collect()
    };
    let check = pos
        .in_check()
        .then(|| brasswing_core::types::square_name(pos.king_square(pos.side_to_move())));
    json!({
        "fen": pos.to_fen(),
        "turn": if pos.side_to_move() == Color::White { "w" } else { "b" },
        "startTurn": if game.start.side_to_move() == Color::White { "w" } else { "b" },
        "startNumber": game.start.fullmove_number(),
        "legal": legal,
        "san": game.san,
        "check": check,
        "outcome": outcome.map(outcome_json),
    })
}

/// An analysis result, scored from White's point of view.
fn info_json(position: &Position, info: &Info) -> Value {
    let sign = if position.side_to_move() == Color::White {
        1
    } else {
        -1
    };
    let mut pos = position.clone();
    let line: Vec<String> = info
        .pv
        .iter()
        .map(|&mv| {
            let san = pos.san(mv);
            pos.make(mv);
            san
        })
        .collect();
    json!({
        "score": info.score * sign,
        "mate": info.mate_in().map(|m| m * sign),
        "depth": info.depth,
        "nodes": info.nodes,
        "line": line,
    })
}

/// The searchers are created on first use: the browser build runs several
/// instances of this, and most never search.
#[derive(Default)]
pub struct App {
    player: Mutex<Option<Searcher>>,
    analyst: Mutex<Option<Searcher>>,
}

fn search(
    searcher: &Mutex<Option<Searcher>>,
    pos: &Position,
    limits: Limits,
    fresh: bool,
) -> Option<Info> {
    // A panic in an earlier search must not disable the server.
    let mut s = searcher.lock().unwrap_or_else(|e| e.into_inner());
    let s = s.get_or_insert_with(|| Searcher::new(HASH_MB, Arc::new(AtomicBool::new(false))));
    if fresh {
        s.clear();
    }
    s.search(pos, limits, |_| {})
}

impl App {
    /// Handle one API call, returning the reply or a message for a 400 response.
    pub fn handle(&self, path: &str, body: &str) -> Result<Value, String> {
        let request: Request = serde_json::from_str(body).map_err(|e| e.to_string())?;
        let game = replay(&request)?;
        match path {
            "/api/position" => Ok(state_json(&game)),
            "/api/levels" => Ok(json!(
                level::LEVELS.iter().map(|l| l.name).collect::<Vec<_>>()
            )),
            "/api/move" => {
                if game.position.outcome().is_some() {
                    return Err("the game is over".into());
                }
                let n = request.level.unwrap_or(level::MAX).clamp(1, level::MAX);
                let limits = level::limits(n, request.seed);
                let info = search(&self.player, &game.position, limits, n < level::MAX)
                    .ok_or("no legal move")?;
                Ok(json!({ "move": info.pv[0].to_uci() }))
            }
            "/api/analyse" => {
                if game.position.outcome().is_some() {
                    return Ok(Value::Null);
                }
                let limits = Limits {
                    hard_time: Some(ANALYSIS_TIME),
                    ..Limits::default()
                };
                let info =
                    search(&self.analyst, &game.position, limits, false).ok_or("no legal move")?;
                Ok(info_json(&game.position, &info))
            }
            "/api/pgn" => {
                let tags = PgnTags {
                    white: &request.white,
                    black: &request.black,
                    date: &request.date,
                };
                Ok(json!({ "pgn": pgn(&game.start, &game.moves, &tags) }))
            }
            _ => Err("unknown endpoint".into()),
        }
    }
}
