//! The command layer over HTTP, for working on the interface in a browser and for checking it automatically. It is a
//! development tool: the desktop program has no server in it.
//!
//!     cargo run --release -p prism-sem-app --example serve [-- --port 4327 --ui app/ui/dist --recovery <folder>]
//!
//! `POST /api/<command>` runs one command and answers `{"ok": value}` or `{"error": message}`; any other GET serves the
//! built interface. It listens on 127.0.0.1 only, and runs a command only for its own page: the request must name this
//! server as its host (which stops DNS rebinding), come from no other origin, and carry the token written in the page.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use prism_sem_app::{run, Session};
use tiny_http::{Header, Method, Request, Response, Server};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let value = |flag: &str| args.iter().position(|a| a == flag).and_then(|k| args.get(k + 1)).cloned();
    let port: u16 = value("--port").and_then(|p| p.parse().ok()).unwrap_or(4327);
    let ui = PathBuf::from(value("--ui").unwrap_or_else(|| "app/ui/dist".into()));
    let session = Arc::new(Mutex::new(value("--recovery").map_or_else(Session::default, |d| Session::with_recovery(d.into()))));
    let token = new_token();
    let server = Arc::new(Server::http(("127.0.0.1", port)).expect("the port is in use"));
    eprintln!("Prism SEM on http://127.0.0.1:{port}");
    // Several workers, so progress and Stop are answered while a model is being estimated.
    let workers: Vec<_> = (0..4)
        .map(|_| {
            let (server, session, ui, token) = (server.clone(), session.clone(), ui.clone(), token.clone());
            std::thread::spawn(move || {
                while let Ok(request) = server.recv() {
                    answer(request, &session, &ui, &token, port);
                }
            })
        })
        .collect();
    for w in workers {
        let _ = w.join();
    }
}

/// A random token for this run of the server.
fn new_token() -> String {
    use std::hash::{BuildHasher, Hasher};
    let part = |k: u32| {
        let mut h = std::collections::hash_map::RandomState::new().build_hasher();
        h.write_u32(k);
        format!("{:016x}", h.finish())
    };
    part(0) + &part(1)
}

fn trusted(request: &Request, token: &str, port: u16) -> bool {
    let get = |name: &str| request.headers().iter().find(|h| h.field.as_str().as_str().eq_ignore_ascii_case(name)).map(|h| h.value.as_str().to_string());
    let hosts = [format!("127.0.0.1:{port}"), format!("localhost:{port}")];
    get("Host").is_some_and(|h| hosts.contains(&h)) && get("Origin").is_none_or(|o| hosts.iter().any(|h| o == format!("http://{h}"))) && get("X-Prism-Token").as_deref() == Some(token)
}

fn header(k: &str, v: &str) -> Header {
    Header::from_bytes(k.as_bytes(), v.as_bytes()).expect("a header")
}

fn answer(mut request: Request, session: &Mutex<Session>, ui: &Path, token: &str, port: u16) {
    let url = request.url().split('?').next().unwrap_or("/").to_string();
    let response = match url.strip_prefix("/api/").filter(|_| request.method() == &Method::Post) {
        Some(_) if !trusted(&request, token, port) => Response::from_string("Refused.").with_status_code(403),
        Some(command) => {
            let mut body = String::new();
            let _ = request.as_reader().read_to_string(&mut body);
            let args = serde_json::from_str(&body).unwrap_or(serde_json::Value::Null);
            let answer = match run(session, command, args) {
                Ok(v) => serde_json::json!({ "ok": v }),
                Err(e) => serde_json::json!({ "error": e }),
            };
            Response::from_string(answer.to_string()).with_header(header("Content-Type", "application/json"))
        }
        None => file(ui, &url, token),
    };
    let _ = request.respond(response);
}

fn file(root: &Path, url: &str, token: &str) -> Response<std::io::Cursor<Vec<u8>>> {
    let rel = url.trim_start_matches('/');
    if rel.split('/').any(|part| part == ".." || part.contains([':', '\\'])) {
        return Response::from_string("Not found").with_status_code(404);
    }
    let path = Some(root.join(rel)).filter(|p| p.is_file()).unwrap_or_else(|| root.join("index.html"));
    let Ok(mut bytes) = std::fs::read(&path) else { return Response::from_string("The interface isn't built. Run npm run build in app/ui.").with_status_code(404) };
    let kind = match path.extension().and_then(|e| e.to_str()) {
        Some("html") => {
            bytes = String::from_utf8_lossy(&bytes).replacen("</head>", &format!("<meta name=\"prism-token\" content=\"{token}\"></head>"), 1).into_bytes();
            "text/html; charset=utf-8"
        }
        Some("js") => "text/javascript",
        Some("css") => "text/css",
        Some("svg") => "image/svg+xml",
        Some("woff2") => "font/woff2",
        _ => "application/octet-stream",
    };
    Response::from_data(bytes).with_header(header("Content-Type", kind))
}
