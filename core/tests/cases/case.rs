//! What the file of a case says (docs/tests.md).

use crate::claims::Claim;
use crate::conversion::Conversion;
use aimbeast::Aimbeast;
use contracts::trainer::Trainer;
use kovaaks::Kovaaks;
use serde::Deserialize;
use serde_json::Value;
use std::collections::BTreeMap;

/// The settings of a file, a section or a thing.
pub type Settings = BTreeMap<String, Value>;

/// A game.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub enum Game {
    /// KovaaKs.
    KovaaKs,
    /// Aimbeast.
    Aimbeast,
}

/// How sure the result of a case is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub enum State {
    /// It was worked out from the code of the game before the run.
    #[serde(rename = "from the game")]
    FromTheGame,
    /// Nobody has compared it with the game.
    #[serde(rename = "unchecked")]
    Unchecked,
    /// The simulation does something else than the case says.
    #[serde(rename = "suspicious")]
    Suspicious,
}

/// Something in the map.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Thing {
    /// What it is, by its name in the game.
    pub thing: String,
    /// Where it is.
    pub at: [f64; 3],
    /// How many times as large as usual it is along its axes.
    #[serde(default = "Thing::usual")]
    pub size: [f64; 3],
    /// Its pitch, yaw and roll in degrees.
    #[serde(default)]
    pub turn: [f64; 3],
    /// Its own settings.
    #[serde(default)]
    pub settings: Settings,
}

impl Thing {
    /// Returns the size of a thing that the case says nothing about.
    fn usual() -> [f64; 3] {
        [1.0; 3]
    }
}

/// Something that the player does for a while. Without an end, it takes one picture.
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Act {
    /// When it begins, in seconds.
    pub at: f64,
    /// When it ends, in seconds.
    pub until: Option<f64>,
    /// The place in the list of a bot that dies at once.
    pub kills: Option<usize>,
    /// The place in the list of a bot that loses one point of health.
    pub scratches: Option<usize>,
    /// How far the keys lead ahead and to the right.
    pub keys: [f64; 2],
    /// Where the player looks, to the right of the x axis and up, in degrees.
    pub looks: Option<[f64; 2]>,
    /// Whether the player holds the key for jumping.
    pub jumps: bool,
    /// Whether the player holds the key for crouching.
    pub crouches: bool,
    /// Whether the player holds the trigger.
    pub fires: bool,
    /// Whether the player holds the key for reloading.
    pub reloads: bool,
    /// The keys of the abilities, with a bit for each.
    pub skills: u32,
    /// Whether the player holds the key for a blink.
    pub blinks: bool,
}

/// A case.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Case {
    /// What the game does there.
    pub tests: String,
    /// How sure the result is.
    pub state: State,
    /// Where the code of the game says that.
    #[serde(default, rename = "where")]
    pub place: String,
    /// What is suspicious, or what is missing to work the result out.
    #[serde(default)]
    pub why: String,
    /// Its game.
    pub game: Game,
    /// The settings of its files. The scenario itself is `scenario`.
    pub files: BTreeMap<String, Settings>,
    /// What is in the map.
    #[serde(default)]
    pub map: Vec<Thing>,
    /// Text that takes the place of the whole file, for files that are broken.
    #[serde(default)]
    pub text: Option<String>,
    /// How long it is played.
    pub seconds: f64,
    /// The number from which all chance comes.
    #[serde(default)]
    pub seed: u64,
    /// What the player does.
    #[serde(default)]
    pub player: Vec<Act>,
    /// What has to come out.
    #[serde(default)]
    pub expects: Vec<Claim>,
    /// What has to come out of its conversion.
    #[serde(default)]
    pub conversion: Option<Conversion>,
}

impl Case {
    /// Checks that the case says how sure it is.
    pub fn check(&self) -> Result<(), String> {
        let is_sure = self.state == State::FromTheGame;
        if is_sure == self.place.is_empty() {
            return Err("`where` belongs to a result from the game, and only to that".to_owned());
        }
        if self.state == State::Suspicious && self.why.is_empty() || is_sure && !self.why.is_empty()
        {
            return Err(
                "`why` says what is suspicious or missing, and a result from the game has none"
                    .to_owned(),
            );
        }
        if self.expects.is_empty() || self.tests.is_empty() {
            return Err("it does not say what has to come out".to_owned());
        }
        Ok(())
    }

    /// Returns its game.
    pub fn trainer(&self) -> &'static dyn Trainer {
        match self.game {
            Game::KovaaKs => &Kovaaks,
            Game::Aimbeast => &Aimbeast,
        }
    }

    /// Returns the game of its conversion.
    pub fn other(&self) -> &'static dyn Trainer {
        match self.game {
            Game::KovaaKs => &Aimbeast,
            Game::Aimbeast => &Kovaaks,
        }
    }
}
