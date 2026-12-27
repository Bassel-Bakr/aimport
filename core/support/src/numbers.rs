//! The numbers of this crate, which are in `constants/support.json` (docs/constants.md).

use constants::Numbers;
use serde::Deserialize;

/// All numbers of this crate.
pub static SUPPORT: Numbers<Support> = Numbers::new("support");

/// All numbers of this crate, by the module that uses them.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Support {
    /// Those of `draft`.
    pub draft: Draft,
    /// Those of `parallel`.
    pub parallel: Parallel,
    /// Those of `settings`.
    pub settings: Settings,
}

/// The numbers of `draft`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Draft {
    /// Longest text of a setting.
    pub longest: usize,
    /// Smallest length that somebody can give an item.
    pub smallest: f64,
    /// Farthest place of an item from the middle of the map.
    pub farthest: f64,
    /// Half the length of the box that stands for something without a size.
    pub mark: f64,
    /// Gap between something and its copy.
    pub gap: f64,
    /// How long something new is in each direction.
    pub new: f64,
}

/// The numbers of `parallel`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Parallel {
    /// Number of cores that are left free for others.
    pub free_cores: usize,
}

/// The numbers of `settings`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    /// Longest part of a value that a report shows.
    pub shown_characters: usize,
}
