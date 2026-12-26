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
