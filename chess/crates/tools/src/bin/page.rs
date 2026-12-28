//! Join the browser app and the WebAssembly engine into one HTML file.
//!
//! Usage: page <engine.wasm> <static dir> <out.html>

use std::fs;

const DESCRIPTION: &str = "Play chess against Brasswing, an original engine that runs in \
your browser. Choose a side and one of eight difficulty levels, undo moves, watch the \
evaluation and best line, and copy the game as PGN.";

fn base64(data: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for chunk in data.chunks(3) {
        let mut word = [0u8; 4];
        word[1..=chunk.len()].copy_from_slice(chunk);
        let n = u32::from_be_bytes(word);
        for i in 0..4 {
            if i <= chunk.len() {
                out.push(ALPHABET[(n >> (18 - 6 * i)) as usize & 63] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

fn replace(page: &str, from: &str, to: &str) -> String {
    assert!(page.contains(from), "index.html no longer contains {from}");
    page.replacen(from, to, 1)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [wasm, dir, out] = args.as_slice() else {
        panic!("usage: page <engine.wasm> <static dir> <out.html>");
    };
    let read = |name: &str| fs::read_to_string(format!("{dir}/{name}")).expect(name);
    let wasm = base64(&fs::read(wasm).expect("engine.wasm"));

    let page = replace(
        &read("index.html"),
        "<title>Brasswing chess</title>",
        &format!(
            "<title>Brasswing chess</title>\n  <meta name=\"claude:search\" content=\"{DESCRIPTION}\">"
        ),
    );
    let page = replace(
        &page,
        "<link rel=\"stylesheet\" href=\"/style.css\">",
        &format!("<style>\n{}</style>", read("style.css")),
    );
    let page = replace(
        &page,
        "<script src=\"/app.js\"></script>",
        &format!(
            "<script>window.ENGINE_WASM = \"{wasm}\";</script>\n  <script>\n{}</script>\n  <script>\n{}</script>",
            read("engine.js"),
            read("app.js"),
        ),
    );
    fs::write(out, page).expect("write page");
}
