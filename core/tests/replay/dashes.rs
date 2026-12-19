//! Plays how a bot of KovaaKs uses its movement abilities, and reads which of them are dashes.
//!
//! A bot tries its abilities in even steps (`FUN_1411da0c0`) while it wants to, which it draws anew
//! after a random time, whatever the tries are (`FUN_1411daf70`). Each try blocks the ability for a time, and each use takes
//! a charge and blocks it for another time (`FUN_1411f4da0`, `FUN_1411f4de0`). These times start in
//! the try, so one at their end comes too early. Charges come back evenly (`FUN_1411f56b0`).

use super::kovaaks::{Settings, Source, flag, floats, list, number};
use super::world::{Dash, Heading};

/// Shortest time in seconds between two tries, because there is one in a frame.
const FRAME: f64 = 0.01;

/// Smallest difference between two times that is not only rounding.
const TINY: f64 = 1e-6;

/// Number of uses after which the mean time between two of them is close enough.
const USES: usize = 600;

/// Most tries, after which a bot that hardly uses an ability counts as one that does not.
const TRIES: usize = 20_000_000;

/// How often a bot wants to use its abilities.
struct Wish {
    /// Time from one try to the next.
    step: f64,
    /// Share of the draws after which it wants to.
    chance: f64,
    /// Shortest and longest time until it draws anew.
    change: [f64; 2],
}

/// How often an ability is ready.
struct Ability {
    /// Most charges that it can have.
    charges: f64,
    /// Time until a charge is back.
    charge: f64,
    /// Time after a use in which it is not ready.
    delay: f64,
    /// Time after a try in which there is no other one.
    block: f64,
}

/// Numbers from 0 to 1 that look random but are the same each time.
struct Draws(u64);

impl Draws {
    /// Returns the next number.
    fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mixed = (self.0 ^ (self.0 >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        let mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((mixed ^ (mixed >> 31)) >> 11) as f64 / (1u64 << 53) as f64
    }
}

impl Ability {
    /// Plays the tries of a bot and returns the mean time between two uses, or none if it does not
    /// use the ability often enough to tell.
    fn mean_pause(&self, wish: &Wish) -> Option<f64> {
        let mut draws = Draws(0);
        let (mut charges, mut wants) = (self.charges, false);
        let [mut next_draw, mut next_try, mut next_use] = [0.0, -1.0, -1.0];
        let mut uses = Vec::new();
        for index in 0..TRIES {
            let now = index as f64 * wish.step;
            charges = (charges + wish.step / self.charge.max(TINY)).min(self.charges);
            while next_draw <= now {
                wants = draws.next() < wish.chance;
                let [min, max] = wish.change;
                next_draw += (min + (max - min).max(0.0) * draws.next()).max(FRAME);
            }
            if !wants || now <= next_try + TINY {
                continue;
            }
            next_try = now + self.block;
            if charges < 1.0 - TINY || now <= next_use + TINY {
                continue;
            }
            next_use = now + self.delay;
            charges -= 1.0;
            uses.push(now);
            if uses.len() > USES {
                let first = uses[USES / 3];
                return Some((now - first) / (USES - USES / 3) as f64);
            }
        }
        None
    }
}

/// Reads a number, or another one if the setting is not there.
fn number_or(settings: &Settings, key: &str, other: f64) -> f64 {
    if settings.contains_key(key) {
        number(settings, key)
    } else {
        other
    }
}

/// Tells whether a bot presses a key for a direction at all, whatever its speed is.
fn has_keys(source: &Source, bot: &Settings) -> bool {
    let names = list(bot, "DodgeProfileNames").into_iter();
    let mut patterns = names.filter_map(|name| source.find("Dodge Profile", name));
    let turns = |it: &Settings| {
        let toggles = ["ToggleLeftRight", "ToggleForwardBack"];
        let keeps_distance =
            number(it, "MinTargetDistance") > 0.0 || number(it, "MaxTargetDistance") < 10_000.0;
        keeps_distance || toggles.iter().any(|key| flag(it, key))
    };
    !flag(bot, "NoDodging") && patterns.any(turns)
}

/// Tells whether a bot is ever on the ground and ever in the air.
fn states(source: &Source, bot: &Settings, character: &Settings) -> [bool; 2] {
    let names = list(bot, "DodgeProfileNames").into_iter();
    let mut patterns = names.filter_map(|name| source.find("Dodge Profile", name));
    let jumps = !flag(bot, "NoDodging") && patterns.any(|it| number(it, "JumpFrequency") > 0.0);
    [!floats(character), floats(character) || jumps]
}

/// Reads the dashes that a bot makes again and again without being hurt. One against its keys is
/// something else, and so is one that only lasts a moment.
pub fn read(source: &Source, bot: &Settings, character: &Settings) -> Vec<Dash> {
    let wish = Wish {
        step: number_or(bot, "AbilityUseTimer", 0.1).max(FRAME),
        chance: number_or(bot, "UseAbilityFrequency", 1.0),
        change: [
            number_or(bot, "UseAbilityFreqMinTime", 0.3),
            number_or(bot, "UseAbilityFreqMaxTime", 0.6),
        ],
    };
    let states = states(source, bot, character);
    let has_keys = has_keys(source, bot);
    let names = list(character, "AbilityProfileNames").into_iter();
    let names = names.filter_map(|name| name.strip_suffix(".abilmov"));
    let abilities = names.filter_map(|name| source.find("Movement Ability Profile", name));
    let abilities = abilities.filter(|it| {
        let places = ["AIUseOnGround", "AIUseInAir"].map(|key| flag(it, key));
        let is_used = ["AIUseInCombat", "AIUseOutOfCombat"].map(|key| flag(it, key));
        is_used != [false; 2]
            && places
                .iter()
                .zip(states)
                .any(|(used, is_there)| *used && is_there)
    });
    let dashes = abilities.filter_map(|it| {
        let [speed, time] = ["MainVelocity", "AbilityDuration"].map(|key| number(it, key));
        let is_along = flag(it, "MainVelocitySetToMovementKeys");
        if speed * time == 0.0 || wish.chance <= 0.0 || is_along && speed < 0.0 {
            return None;
        }
        let ability = Ability {
            charges: number_or(it, "MaxCharges", 1.0).max(1.0),
            charge: number(it, "ChargeTimer"),
            delay: number(it, "DelayAfterUse"),
            block: number(it, "AIReuseTimer"),
        };
        Some(Dash {
            heading: match (is_along && has_keys, speed > 0.0) {
                (true, _) => Heading::Moving,
                (false, true) => Heading::Ahead,
                (false, false) => Heading::Back,
            },
            way: (speed * time).abs(),
            time,
            pause: ability.mean_pause(&wish)?,
        })
    });
    dashes.collect()
}

/// The tries of some abilities whose times are easy to count by hand.
#[test]
fn tries_are_played() {
    for ([step, chance], [charges, charge, delay, block], expected) in [
        ([0.1, 1.0], [1.0, 3.0, 0.0, 0.1], 3.0),
        ([0.1, 1.0], [1.0, 2.5, 0.0, 1.0], 3.3),
        ([0.1, 1.0], [2.0, 2.5, 0.0, 1.0], 2.5),
        ([0.1, 1.0], [1.0, 0.5, 2.0, 0.1], 2.2),
        ([0.01, 1.0], [1.0, 0.0, 0.0, 0.01], 0.02),
        ([0.1, 0.5], [1.0, 3.0, 0.0, 0.01], 3.325),
    ] {
        let wish = Wish {
            step,
            chance,
            change: [0.3, 0.5],
        };
        let ability = Ability {
            charges,
            charge,
            delay,
            block,
        };
        let found = ability.mean_pause(&wish).expect("the ability is used");
        assert!(
            (found - expected).abs() < 0.03 * expected,
            "{found} {expected}"
        );
    }
}
