//! Plays how a bot of KovaaKs uses its movement abilities, and reads which of them are dashes.
//!
//! A bot tries its abilities in even steps (`FUN_1411da0c0`) while it wants to, which it draws anew
//! after a random time, whatever the tries are (`FUN_1411daf70`). Each try blocks the ability for a time, and each use takes
//! a charge and blocks it for another time (`FUN_1411f4da0`, `FUN_1411f4de0`). These times start in
//! the try, so one at their end comes too early. Charges come back evenly (`FUN_1411f56b0`).

use super::kovaaks::{Settings, Source, flag, floats, list, number};
use super::world::{Dash, Heading, Shove};

/// Shortest time in seconds between two tries, because there is one in a frame.
const FRAME: f64 = 0.01;

/// Smallest difference between two times that is not only rounding.
const TINY: f64 = 1e-6;

/// Number of uses after which the mean time between two of them is close enough.
const USES: usize = 600;

/// Most tries, after which a bot that hardly uses an ability counts as one that does not.
const TRIES: usize = 20_000_000;

/// How often a bot wants to use its abilities.
#[derive(Debug, Clone)]
pub(super) struct Wish {
    /// Time from one try to the next.
    pub(super) step: f64,
    /// Share of the draws after which it wants to.
    pub(super) chance: f64,
    /// Shortest and longest time until it draws anew.
    change: [f64; 2],
}

impl Wish {
    /// Reads the settings of a bot.
    pub(super) fn read(bot: &Settings) -> Self {
        Self {
            step: number_or(bot, "AbilityUseTimer", 0.1).max(FRAME),
            chance: number_or(bot, "UseAbilityFrequency", 1.0),
            change: [
                number_or(bot, "UseAbilityFreqMinTime", 0.3),
                number_or(bot, "UseAbilityFreqMaxTime", 0.6),
            ],
        }
    }
}

/// Whether a bot wants to use its abilities now.
#[derive(Debug, Default)]
pub(super) struct Mood {
    /// Whether it does.
    wants: bool,
    /// When it draws anew.
    next_draw: f64,
}

impl Mood {
    /// Makes all draws until now, and tells whether the bot wants to use its abilities.
    pub(super) fn wants(&mut self, now: f64, wish: &Wish, draws: &mut Draws) -> bool {
        while self.next_draw <= now {
            self.wants = draws.next() < wish.chance;
            self.next_draw += draws.between(wish.change).max(FRAME);
        }
        self.wants
    }
}

/// How often an ability is ready.
#[derive(Debug, Clone)]
pub(super) struct Ability {
    /// Most charges that it can have.
    charges: f64,
    /// Charges of a new bot.
    first: f64,
    /// Time until a charge is back.
    charge: f64,
    /// Time after a use in which it is not ready.
    delay: f64,
    /// Time after a try in which there is no other one.
    block: f64,
}

/// Whether an ability is ready now.
#[derive(Debug)]
pub(super) struct Stock {
    /// Charges that are there.
    charges: f64,
    /// Time after which the next try may come.
    next_try: f64,
    /// Time after which it is ready again.
    next_use: f64,
}

impl Stock {
    /// Returns the stock of a new bot.
    pub(super) fn new(ability: &Ability) -> Self {
        Self {
            charges: ability.first.min(ability.charges),
            next_try: -1.0,
            next_use: -1.0,
        }
    }

    /// Brings the charges back that come in some time. A little more than all of them are there one try after the last one
    /// came back.
    pub(super) fn fill(&mut self, ability: &Ability, time: f64) {
        let most = ability.charges + 3.0 * TINY;
        self.charges = (self.charges + time / ability.charge.max(TINY)).min(most);
    }

    /// Tries to use the ability, and tells whether that worked. If the only charge comes back exactly at a try, the
    /// lengths of the frames decide whether that is in time (docs/porting-followup.md, C-031).
    pub(super) fn is_used(&mut self, ability: &Ability, now: f64, draws: &mut Draws) -> bool {
        if now <= self.next_try + TINY {
            return false;
        }
        self.next_try = now + ability.block;
        let is_tied = ability.charges <= 1.0 && (self.charges - 1.0).abs() <= TINY;
        let is_late = is_tied && self.next_use >= 0.0 && draws.next() < 0.5;
        if self.charges < 1.0 - TINY || now <= self.next_use + TINY || is_late {
            return false;
        }
        self.next_use = now + ability.delay;
        self.charges = self.charges.min(ability.charges) - 1.0;
        true
    }
}

/// Numbers from 0 to 1 that look random but are the same each time.
pub(super) struct Draws(pub(super) u64);

impl Draws {
    /// Returns a number between two ends, or the first one if the second is lower.
    pub(super) fn between(&mut self, [min, max]: [f64; 2]) -> f64 {
        min + (max - min).max(0.0) * self.next()
    }

    /// Returns a number between two ends, whichever is higher, as `RandomFloatInRange` of the engine does. All draws of
    /// Aimbeast bots use that (`AB_M_BOT`).
    pub(super) fn in_range(&mut self, [first, second]: [f64; 2]) -> f64 {
        first + (second - first) * self.next()
    }

    /// Returns the next number.
    pub(super) fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mixed = (self.0 ^ (self.0 >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        let mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((mixed ^ (mixed >> 31)) >> 11) as f64 / (1u64 << 53) as f64
    }
}

impl Ability {
    /// Returns the ability without any time between two uses.
    pub(super) fn without_pause(&self) -> Self {
        Self {
            charge: 0.0,
            delay: 0.0,
            block: 0.0,
            ..self.clone()
        }
    }

    /// Reads the settings of an ability.
    pub(super) fn read(ability: &Settings) -> Self {
        Self {
            charges: number_or(ability, "MaxCharges", 1.0).max(1.0),
            first: number_or(ability, "ChargesOnSpawn", 1.0),
            charge: number(ability, "ChargeTimer"),
            delay: number(ability, "DelayAfterUse"),
            block: number(ability, "AIReuseTimer"),
        }
    }

    /// Plays the tries of a bot and returns the mean time between two uses, or none if it does not
    /// use the ability often enough to tell.
    fn mean_pause(&self, wish: &Wish) -> Option<f64> {
        let mut draws = Draws(0);
        let (mut mood, mut stock) = (Mood::default(), Stock::new(self));
        let mut uses = Vec::new();
        for index in 0..TRIES {
            let now = index as f64 * wish.step;
            stock.fill(self, wish.step);
            if !mood.wants(now, wish, &mut draws) || !stock.is_used(self, now, &mut draws) {
                continue;
            }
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
pub(super) fn number_or(settings: &Settings, key: &str, other: f64) -> f64 {
    if settings.contains_key(key) {
        number(settings, key)
    } else {
        other
    }
}

/// Tells whether a bot presses a key for a direction at all, whatever its speed is.
pub(super) fn has_keys(source: &Source, bot: &Settings) -> bool {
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

/// Returns the movement abilities of a character that its bots use.
pub(super) fn abilities<'a>(
    source: &'a Source,
    character: &'a Settings,
) -> impl Iterator<Item = &'a Settings> {
    let names = list(character, "AbilityProfileNames").into_iter();
    let names = names.filter_map(|name| name.strip_suffix(".abilmov"));
    let abilities = names.filter_map(|name| source.find("Movement Ability Profile", name));
    abilities.filter(|it| {
        let is_used = ["AIUseInCombat", "AIUseOutOfCombat"].map(|key| flag(it, key));
        is_used != [false; 2]
    })
}

/// Reads the dashes that a bot makes again and again without being hurt. One against its keys is
/// something else, and so is one that only lasts a moment.
pub fn read(source: &Source, bot: &Settings, character: &Settings) -> Vec<Dash> {
    let wish = Wish::read(bot);
    let states = states(source, bot, character);
    let has_keys = has_keys(source, bot);
    let abilities = abilities(source, character).filter(|it| {
        let places = ["AIUseOnGround", "AIUseInAir"].map(|key| flag(it, key));
        let mut places = places.iter().zip(states);
        places.any(|(used, is_there)| *used && is_there)
    });
    let dashes = abilities.filter_map(|it| {
        let [speed, time] = ["MainVelocity", "AbilityDuration"].map(|key| number(it, key));
        let is_along = flag(it, "MainVelocitySetToMovementKeys");
        if speed * time == 0.0 || wish.chance <= 0.0 || is_along && speed < 0.0 {
            return None;
        }
        Some(Dash {
            heading: match (is_along && has_keys, speed > 0.0) {
                (true, _) => Heading::Moving,
                (false, true) => Heading::Ahead,
                (false, false) => Heading::Back,
            },
            way: (speed * time).abs(),
            time,
            pause: Ability::read(it).mean_pause(&wish)?,
        })
    });
    dashes.collect()
}

/// Returns the health that the abilities of a character take from it at its first hit. They are not ready
/// again at the next one of a player who shoots fast (docs/porting-followup.md, C-061).
pub(super) fn price_of_hit(source: &Source, character: &Settings) -> f64 {
    let costly = abilities(source, character).filter(|it| {
        flag(it, "AIDamageReaction") && number(it, "AIDamageReactionIgnoreChance") < 1.0
    });
    costly.map(|it| -number(it, "HealthRestore").min(0.0)).sum()
}

/// Reads how a bot pushes others up or down with its melee abilities. Each use hits all that a ball
/// right in front of it touches.
pub(super) fn shoves(source: &Source, bot: &Settings, character: &Settings) -> Vec<Shove> {
    let wish = Wish::read(bot);
    let names = list(character, "AbilityProfileNames").into_iter();
    let names = names.filter_map(|name| name.strip_suffix(".abilmelee"));
    let abilities = names.filter_map(|name| source.find("Melee Ability Profile", name));
    let shoves = abilities.filter_map(|it| {
        let most = number(it, "FlatKnockbackVertical");
        let speed = (number_or(it, "FlatKnockbackVerticalMin", most) + most) / 2.0;
        if speed == 0.0 || wish.chance <= 0.0 {
            return None;
        }
        Some(Shove {
            strength: speed / Ability::read(it).mean_pause(&wish)?,
            reach: number(character, "MainBBRadius") + 2.0 * number(it, "HurtboxRadius"),
        })
    });
    shoves.collect()
}

/// The tries of some abilities whose times are easy to count by hand.
#[test]
fn tries_are_played() {
    for ([step, chance], [charges, charge, delay, block], expected) in [
        ([0.1, 1.0], [1.0, 3.0, 0.0, 0.1], 3.05),
        ([0.3, 1.0], [1.0, 3.0, 0.0, 0.0], 3.15),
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
            first: charges,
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
