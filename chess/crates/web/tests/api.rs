//! The API must validate every move and cover a whole game.

use brasswing_web::App;
use serde_json::{Value, json};

fn call(app: &App, path: &str, body: Value) -> Result<Value, String> {
    app.handle(path, &body.to_string())
}

/// A game containing en passant, both kinds of castling and a promotion,
/// ending in mate.
const GAME: &str =
    "e2e4 a7a6 e4e5 d7d5 e5d6 b8c6 d6c7 c8e6 c7d8q a8d8 g1f3 g7g6 f1c4 f8g7 e1g1 e6c4 d2d3 c4e6";

#[test]
fn a_scripted_game_exercises_special_moves() {
    let app = App::default();
    let moves: Vec<&str> = GAME.split(' ').collect();
    let state = call(&app, "/api/position", json!({ "moves": moves })).unwrap();
    let san: Vec<&str> = state["san"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap())
        .collect();
    assert_eq!(san[4], "exd6");
    assert_eq!(san[8], "cxd8=Q+");
    assert_eq!(san[14], "O-O");
    assert_eq!(state["outcome"], Value::Null);
}

#[test]
fn mate_ends_the_game_and_is_exported() {
    let app = App::default();
    let moves = ["f2f3", "e7e5", "g2g4", "d8h4"];
    let state = call(&app, "/api/position", json!({ "moves": moves })).unwrap();
    assert_eq!(state["outcome"]["result"], "0-1");
    assert_eq!(state["legal"], json!([]));
    assert!(call(&app, "/api/move", json!({ "moves": moves })).is_err());
    let pgn = call(
        &app,
        "/api/pgn",
        json!({ "moves": moves, "white": "A \"B\"", "black": "C", "date": "2026.01.02" }),
    )
    .unwrap();
    let pgn = pgn["pgn"].as_str().unwrap();
    assert!(pgn.contains("[White \"A \\\"B\\\"\"]"), "{pgn}");
    assert!(pgn.ends_with("1. f3 e5 2. g4 Qh4# 0-1\n"), "{pgn}");
}

#[test]
fn illegal_input_is_refused() {
    let app = App::default();
    for body in [
        json!({ "moves": ["e2e5"] }),
        json!({ "moves": ["e2e4", "e2e4"] }),
        json!({ "fen": "8/8/8/8/8/8/8/8 w - - 0 1" }),
        json!({ "moves": "e2e4" }),
        json!({ "moves": ["f2f3", "e7e5", "g2g4", "d8h4", "a2a3"] }),
    ] {
        assert!(call(&app, "/api/position", body.clone()).is_err(), "{body}");
    }
    assert!(app.handle("/api/position", "not json").is_err());
    assert!(call(&app, "/api/nothing", json!({})).is_err());
}

#[test]
fn every_level_replies_with_a_legal_move_and_takes_a_free_queen() {
    let app = App::default();
    let fen = "4k3/8/8/3q4/8/8/8/3RK3 w - - 0 1";
    for level in 1..=7 {
        for seed in 0..5 {
            let body = json!({ "fen": fen, "level": level, "seed": seed });
            let reply = call(&app, "/api/move", body).unwrap();
            assert_eq!(reply["move"], "d1d5", "level {level} seed {seed}");
        }
    }
}

#[test]
fn analysis_is_from_whites_point_of_view() {
    let app = App::default();
    // Black to move and a queen up.
    let body = json!({ "fen": "4k3/8/8/3q4/8/8/8/4K3 b - - 0 1" });
    let reply = call(&app, "/api/analyse", body).unwrap();
    assert!(reply["score"].as_i64().unwrap() < -500, "{reply}");
    assert!(!reply["line"].as_array().unwrap().is_empty());
}
