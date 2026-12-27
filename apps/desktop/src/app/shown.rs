//! Shows the app in a window of its own (docs/app.md).

use crate::DESKTOP;
use std::path::Path;
use std::sync::Arc;

use super::server::{Answer, OWN_HEADER, Request};
use super::{App, open, page};

/// The title of the window, with the version.
const TITLE: &str = concat!("AimPort ", env!("CARGO_PKG_VERSION"));

/// Shows the app until somebody closes its window. If it cannot start, the page says why.
pub fn show(steam: Option<&Path>) -> Result<(), String> {
    let app = App::open_steam(steam).map(Arc::new);
    let answer = move |request: &window::Request| respond(answer(&app, &read(request)));
    window::show(TITLE, DESKTOP.app_shown.sizes, answer, open)
}

/// Answers a request. Without the app, there is only the page and the reason.
fn answer(app: &Result<Arc<App>, String>, request: &Request) -> Answer {
    match app {
        Ok(app) => app.answer(request),
        Err(reason) => page::find(&request.path).unwrap_or_else(|| Answer::error(reason)),
    }
}

/// Reads a request of the window.
fn read(request: &window::Request) -> Request {
    let target = request.uri().path_and_query();
    let target = target.map_or("/", |target| target.as_str());
    let is_from_page = request.headers().contains_key(OWN_HEADER);
    let content = request.body().clone();
    Request::new(request.method().as_str(), target, is_from_page, content)
}

/// Turns an answer into one for the window.
fn respond(answer: Answer) -> window::Response {
    let mut builder = window::http::Response::builder().status(answer.number());
    for (name, value) in answer.headers() {
        builder = builder.header(name, value);
    }
    builder.body(answer.content).unwrap_or_default()
}

#[cfg(test)]
mod tests;
