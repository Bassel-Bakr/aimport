//! Tests for the window of the app.

use super::*;
use std::path::PathBuf;

/// Asks an app without scenarios for something, as the window does.
fn ask(target: &str) -> window::Response {
    let nowhere = PathBuf::from("no such folder");
    let app = App::open_steam(Some(&nowhere)).map(Arc::new);
    let request = window::http::Request::get(format!("aimport://localhost{target}"));
    let request = request.body(Vec::new()).expect("the request is valid");
    respond(answer(&app, &read(&request)))
}

/// Without scenarios, the window still has the page, which gets the reason.
#[test]
fn window_says_why_there_is_nothing() {
    let page = ask("/");
    assert_eq!(page.status(), 200);
    assert_eq!(page.headers()["content-type"], "text/html; charset=utf-8");
    let list = ask("/api/scenarios?id=1");
    assert_eq!(list.status(), 500);
    let text = String::from_utf8_lossy(list.body()).into_owned();
    assert!(
        text.contains("no scenarios of KovaaKs or Aimbeast"),
        "{text}"
    );
}

/// The window knows the parts of a request: the header of the page, the numbers and the content.
#[test]
fn window_reads_requests() {
    let request = window::http::Request::post("aimport://localhost/api/turn?run=7");
    let request = request.header(OWN_HEADER, "1").body(b"abc".to_vec());
    let read = read(&request.expect("the request is valid"));
    assert_eq!(
        (read.method.as_str(), read.path.as_str()),
        ("POST", "/api/turn")
    );
    assert_eq!(read.number("run"), Some(7.0));
    assert!(read.is_from_page);
    assert_eq!(read.content, b"abc");
}
