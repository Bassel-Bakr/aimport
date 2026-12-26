//! The window of the app on a computer, with Tauri (docs/app.md). It shows a page and passes its requests on, and knows
//! nothing about what they mean.

use std::sync::Arc;
use std::thread;

pub use tauri::http;

use tauri::webview::{Color, NewWindowResponse};
use tauri::{AppHandle, Builder, Manager, Url, WebviewUrl, WebviewWindowBuilder};

/// A request of the page.
pub type Request = http::Request<Vec<u8>>;

/// The answer to it.
pub type Response = http::Response<Vec<u8>>;

/// The protocol that only the window can use.
const SCHEME: &str = "aimport";

/// The address of the page.
const PAGE: &str = "aimport://localhost/";

/// The host of the page on Windows, where such a protocol becomes a part of the host.
const HOST: &str = "aimport.localhost";

/// The dark background of the page, so that the window is not white until the page is there.
const DARK: Color = Color(10, 10, 10, 255);

/// The name of the window for Tauri.
const LABEL: &str = "main";

/// Width and height of the window at first, and the smallest ones.
const SIZES: [[f64; 2]; 2] = [[1440.0, 900.0], [640.0, 480.0]];

/// The requests with which the page says that something in it fills the screen, or no longer.
const FILLS: [(&str, bool); 2] = [("/window/full", true), ("/window/usual", false)];

/// Lets the page send them, because the browser inside the window only fills the window itself.
const WATCH: &str = "addEventListener('fullscreenchange', () => \
                     fetch(document.fullscreenElement ? '/window/full' : '/window/usual'));";

/// Shows a page in a window until somebody closes it. Each request gets its answer in a thread of its own, and `open` gets
/// the links to other pages.
pub fn show(
    title: &str,
    answer: impl Fn(&Request) -> Response + Send + Sync + 'static,
    open: impl Fn(&str) + Send + 'static,
) -> Result<(), String> {
    let answer = Arc::new(answer);
    let title = title.to_owned();
    let page = Url::parse(PAGE).map_err(|error| error.to_string())?;
    let builder = Builder::default()
        .register_asynchronous_uri_scheme_protocol(SCHEME, move |context, request, responder| {
            let (answer, app) = (Arc::clone(&answer), context.app_handle().clone());
            thread::spawn(move || {
                let filled = fill(&app, request.uri().path());
                responder.respond(filled.unwrap_or_else(|| answer(&request)));
            });
        })
        .setup(move |app| {
            let [[width, height], [least_width, least_height]] = SIZES;
            WebviewWindowBuilder::new(app, LABEL, WebviewUrl::CustomProtocol(page))
                .title(title)
                .inner_size(width, height)
                .min_inner_size(least_width, least_height)
                .center()
                .background_color(DARK)
                .disable_drag_drop_handler()
                .initialization_script(WATCH)
                .on_navigation(is_page)
                .on_new_window(move |address, _| {
                    if is_link(&address) {
                        open(address.as_str());
                    }
                    NewWindowResponse::Deny
                })
                .build()?;
            Ok(())
        });
    let run = builder.run(tauri::generate_context!());
    run.map_err(|error| error.to_string())
}

/// Tells whether an address is in the page.
fn is_page(address: &Url) -> bool {
    address.scheme() == SCHEME || address.host_str() == Some(HOST)
}

/// Tells whether an address is one for the browser of the user.
fn is_link(address: &Url) -> bool {
    address.scheme() == "https" && !is_page(address)
}

/// Lets the window fill the screen or no longer, if a request says so.
fn fill(app: &AppHandle, path: &str) -> Option<Response> {
    let (_, is_full) = FILLS.into_iter().find(|(wanted, _)| *wanted == path)?;
    let window = app.get_webview_window(LABEL)?;
    let status = match window.set_fullscreen(is_full) {
        Ok(()) => http::StatusCode::NO_CONTENT,
        Err(_) => http::StatusCode::INTERNAL_SERVER_ERROR,
    };
    let mut response = Response::default();
    *response.status_mut() = status;
    Some(response)
}

#[cfg(test)]
mod tests;
