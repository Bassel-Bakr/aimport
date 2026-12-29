//! Tests of the archive of an installed game.

use super::unlock;
use std::path::Path;

/// A computer without the game has no models, and the reason is one that a player understands.
#[test]
fn a_missing_game_gives_a_reason() {
    let found = unlock(Path::new("there/is/no/such/archive.pak"));
    assert!(found.is_err_and(|reason| reason.contains("not installed")));
}
