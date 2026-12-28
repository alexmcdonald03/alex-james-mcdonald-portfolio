//! Drives the built engine binary over its standard streams.

use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::time::Duration;

use brasswing_core::Position;

struct Uci {
    child: Child,
    input: ChildStdin,
    output: BufReader<ChildStdout>,
}

impl Uci {
    fn start() -> Uci {
        let mut child = Command::new(env!("CARGO_BIN_EXE_brasswing"))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let input = child.stdin.take().unwrap();
        let output = BufReader::new(child.stdout.take().unwrap());
        Uci {
            child,
            input,
            output,
        }
    }

    fn send(&mut self, line: &str) {
        writeln!(self.input, "{line}").unwrap();
    }

    fn wait_for(&mut self, prefix: &str) -> String {
        loop {
            let mut line = String::new();
            assert!(
                self.output.read_line(&mut line).unwrap() > 0,
                "engine exited"
            );
            if line.starts_with(prefix) {
                return line.trim().to_string();
            }
        }
    }

    fn bestmove(&mut self) -> String {
        self.wait_for("bestmove")[9..].to_string()
    }
}

impl Drop for Uci {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[test]
fn handshake_search_and_stop() {
    let mut e = Uci::start();
    e.send("uci");
    e.wait_for("uciok");
    e.send("setoption name Hash value 2");
    e.send("isready");
    e.wait_for("readyok");

    e.send("position startpos moves e2e4 e7e5");
    e.send("go depth 4");
    let mv = e.bestmove();
    let mut p = Position::startpos();
    for m in ["e2e4", "e7e5"] {
        p.make(p.parse_move(m).unwrap());
    }
    assert!(p.parse_move(&mv).is_some(), "{mv}");

    e.send("go infinite");
    std::thread::sleep(Duration::from_millis(100));
    e.send("isready");
    e.wait_for("readyok");
    e.send("stop");
    assert!(p.parse_move(&e.bestmove()).is_some());

    // A search that finishes by itself must still wait for "stop".
    e.send("position fen 6k1/5ppp/8/8/8/8/8/R5K1 w - - 0 1");
    e.send("go infinite");
    std::thread::sleep(Duration::from_millis(100));
    e.send("stop");
    assert_eq!(e.bestmove(), "a1a8");
}

#[test]
fn illegal_input_is_never_accepted() {
    let mut e = Uci::start();
    for bad in [
        "position startpos moves e2e5",
        "position startpos moves e2e4 e2e4",
        "position fen 8/8/8/8/8/8/8/8 w - - 0 1",
        "position nonsense",
    ] {
        e.send("position startpos");
        e.send(bad);
        e.wait_for("info string error");
        e.send("go depth 1");
        assert_eq!(e.bestmove(), "0000", "{bad}");
    }
    e.send("position fen 7k/5Q2/6K1/8/8/8/8/8 b - - 0 1");
    e.send("go depth 3");
    assert_eq!(e.bestmove(), "0000");
}

#[test]
fn survives_a_nearly_flagged_clock() {
    let mut e = Uci::start();
    e.send("position startpos");
    for go in [
        "go wtime 1 btime 1",
        "go wtime -5 btime -5",
        "go movetime 1",
    ] {
        e.send(go);
        assert_ne!(e.bestmove(), "0000", "{go}");
    }
}
