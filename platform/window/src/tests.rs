//! Tests for the window.

use super::*;

/// The window only shows the page, not other addresses.
#[test]
fn window_stays_at_the_page() {
    let is_shown = |address: &str| is_page(&Url::parse(address).expect("the address is valid"));
    assert!(is_shown(PAGE));
    assert!(is_shown("http://aimport.localhost/index.html"));
    assert!(!is_shown("https://example.com/"));
    assert!(!is_shown("http://localhost:4747/"));
}

/// Only links to other pages on the web go to the browser, not the page itself, files or programs.
#[test]
fn links_open_in_the_browser() {
    let is_opened = |address: &str| is_link(&Url::parse(address).expect("the address is valid"));
    assert!(is_opened("https://github.com/Bassel-Bakr/aimport"));
    assert!(!is_opened(PAGE));
    assert!(!is_opened("https://aimport.localhost/index.html"));
    assert!(!is_opened("file:///C:/Windows/notepad.exe"));
    assert!(!is_opened("ms-settings:display"));
}
