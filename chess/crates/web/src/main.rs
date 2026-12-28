//! Local web server for playing against the engine.
//! `cargo run --release -p brasswing-web [-- port]`

use std::io::Read;
use std::sync::Arc;

use brasswing_web::App;
use tiny_http::{Header, Method, Request, Response, Server};

const DEFAULT_PORT: u16 = 8080;
const MAX_BODY: u64 = 64 * 1024;

const FILES: [(&str, &str, &str); 3] = [
    ("/", "text/html", include_str!("../static/index.html")),
    (
        "/app.js",
        "text/javascript",
        include_str!("../static/app.js"),
    ),
    (
        "/style.css",
        "text/css",
        include_str!("../static/style.css"),
    ),
];

fn respond(request: Request, status: u16, content_type: &str, body: String) {
    let header = Header::from_bytes("Content-Type", format!("{content_type}; charset=utf-8"))
        .expect("static header is valid");
    let response = Response::from_string(body)
        .with_status_code(status)
        .with_header(header);
    // The browser may have gone away; there is nothing to do about that.
    let _ = request.respond(response);
}

/// Only this machine's own browser may call the API. This stops another web page
/// from reaching the server through DNS rebinding.
fn host_is_local(request: &Request) -> bool {
    request
        .headers()
        .iter()
        .find(|h| h.field.equiv("Host"))
        .is_some_and(|h| {
            let host = h.value.as_str();
            let name = host.rsplit_once(':').map_or(host, |(name, _)| name);
            matches!(name, "localhost" | "127.0.0.1")
        })
}

fn handle(app: &App, mut request: Request) {
    let path = request.url().split('?').next().unwrap_or("").to_string();
    if !host_is_local(&request) {
        return respond(request, 403, "text/plain", "forbidden".into());
    }
    if *request.method() == Method::Get {
        return match FILES.iter().find(|f| f.0 == path) {
            Some(&(_, kind, content)) => respond(request, 200, kind, content.into()),
            None => respond(request, 404, "text/plain", "not found".into()),
        };
    }
    let mut body = String::new();
    if *request.method() != Method::Post
        || request
            .as_reader()
            .take(MAX_BODY)
            .read_to_string(&mut body)
            .is_err()
    {
        return respond(request, 400, "text/plain", "bad request".into());
    }
    match app.handle(&path, &body) {
        Ok(value) => respond(request, 200, "application/json", value.to_string()),
        Err(message) => {
            let body = serde_json::json!({ "error": message }).to_string();
            respond(request, 400, "application/json", body)
        }
    }
}

fn main() {
    let port = match std::env::args().nth(1) {
        Some(p) => p.parse().unwrap_or_else(|_| {
            eprintln!("usage: brasswing-web [port]");
            std::process::exit(2);
        }),
        None => DEFAULT_PORT,
    };
    let server = match Server::http(("127.0.0.1", port)) {
        Ok(s) => Arc::new(s),
        Err(e) => {
            eprintln!("cannot listen on port {port}: {e}");
            std::process::exit(1);
        }
    };
    println!("Brasswing is ready: open http://localhost:{port}");
    let app = Arc::new(App::default());
    for request in server.incoming_requests() {
        let app = app.clone();
        std::thread::spawn(move || handle(&app, request));
    }
}
