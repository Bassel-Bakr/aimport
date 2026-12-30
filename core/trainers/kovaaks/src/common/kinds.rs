//! Names of the kinds of a bot that the reader has divided, because it moves in different ways.

/// What stands between the name of a bot and the slope along which it flies.
pub(crate) const SLOPE: &str = " (slope ";

/// What stands between the name of a bot and the number of the path that it follows.
pub(crate) const PATH: &str = " (path ";

/// Returns the name that a bot has in the file, without a way that it goes.
pub(crate) fn own_name(name: &str) -> &str {
    let mut ways = [SLOPE, PATH].into_iter();
    ways.find_map(|way| Some(name.rsplit_once(way)?.0))
        .unwrap_or(name)
}
