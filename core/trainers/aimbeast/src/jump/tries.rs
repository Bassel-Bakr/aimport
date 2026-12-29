//! The tries of a bot to jump, which the game makes with each movement profile.

use crate::AIMBEAST;
use crate::file::files::Profile;
use crate::jump::hops::{pauses, restarts};
use contracts::scenario::profiles::{Bot, Held, Jumps, Movement, Pattern, Range, Stay, stay};
use geometry::maths::Maths;

/// Tells whether a bot must let go of its jump key before it can jump again.
fn must_release(movement: &Movement) -> bool {
    movement.air_jumps.is_some_and(|air| air.count > 0) || !movement.keeps_jumping
}

/// Returns the time between two tries of a bot to jump with a movement profile, and the chance of
/// each. One that jumps at each landing does so however long it keeps the profile.
pub(crate) fn tries(pattern: &Pattern, bot: &Bot) -> Option<[f64; 2]> {
    let jumps = pattern.jumps?;
    let must_release = must_release(&bot.character.movement);
    let is_always = jumps.held == Held::ByChance(1.0) && !must_release;
    let stay = stay(
        &bot.patterns,
        bot.pattern_time,
        bot.patterns_in_order,
        pattern,
    );
    Some(match stay.filter(|_| !is_always) {
        Some(stay) => tries_in(stay, jumps, must_release),
        None => endless_tries(jumps, must_release),
    })
}

/// Returns the time between two tries of a bot to jump, and the chance of each, if it only keeps
/// its movement profile for some time. That is a number of whole times and a half one, so on
/// average as many tries happen until the next profile, whether that comes early or late. There
/// are at least as many as [`endless_tries`] would have, and more if the chance would be too high.
///
/// The neutral scenario decides about the key after the first decision with the profile, and then after each
/// interval. Since the next profile cuts an interval short, the first one adds half a decision. It
/// only leads to a jump if the key was up with the profile before.
fn tries_in(stay: Stay, jumps: Jumps, must_release: bool) -> [f64; 2] {
    let Stay { changes, left, .. } = stay;
    let time = stay.time.mean();
    let decisions =
        (left / jumps.round().max(AIMBEAST.common_lifts.rounding) + changes / 2.0).max(changes);
    let [tries, jumps] = match jumps.held {
        Held::InTurns { .. } => {
            return [
                (time / (decisions + 0.5)).max(AIMBEAST.common_lifts.shortest_jump),
                1.0,
            ];
        }
        Held::ByChance(chance) if must_release => {
            let is_up = changes * (1.0 - stay.held) + (decisions - changes) * (1.0 - chance);
            [
                (decisions / AIMBEAST.jump_tries.intervals)
                    .max(chance * is_up / AIMBEAST.jump_tries.most),
                chance * is_up,
            ]
        }
        Held::ByChance(chance) => {
            let tries = decisions / (1.0 - chance);
            [tries, tries * chance]
        }
    };
    let most = time / AIMBEAST.common_lifts.shortest_jump - 0.5;
    let tries = (tries - AIMBEAST.common_lifts.rounding)
        .ceil()
        .min(most)
        .max(1.0);
    [
        time / (tries + 0.5),
        (jumps / tries).min(1.0 - AIMBEAST.common_lifts.rounding),
    ]
}

/// Returns the time between two tries to jump, and the chance of each, for a bot that keeps its
/// movement profile. If that time would be too short for the game, a longer one has the chance of
/// all tries in it.
fn endless_tries(Jumps { interval, held }: Jumps, must_release: bool) -> [f64; 2] {
    let time = interval.mean();
    let [time, chance] = match held {
        Held::InTurns { pause } => [2.0 * (time + pause.mean()), 1.0],
        Held::ByChance(chance) if must_release => [
            AIMBEAST.jump_tries.intervals * time,
            AIMBEAST.jump_tries.intervals * chance * (1.0 - chance),
        ],
        Held::ByChance(chance) => [time * (1.0 - chance), chance],
    };
    if time >= AIMBEAST.common_lifts.shortest_jump || chance == 1.0 {
        return [time.max(AIMBEAST.common_lifts.shortest_jump), chance];
    }
    let all = 1.0 - (1.0 - chance).power(AIMBEAST.common_lifts.shortest_jump / time);
    [
        AIMBEAST.common_lifts.shortest_jump,
        all.min(1.0 - AIMBEAST.common_lifts.rounding),
    ]
}

/// How a movement profile lets a bot try to jump.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Tries {
    /// Time between two tries.
    pub(crate) timer: f64,
    /// Chance of each.
    pub(crate) chance: f64,
    /// How many jumps the bot has in the air until it lands.
    pub(crate) air_jumps: u32,
    /// Time until the bot swaps its movement profile, if it does. Then the first try needs the
    /// whole time again.
    pub swap_time: Option<Range>,
    /// Times until a try from the ground and until one in the air.
    pub pauses: [Range; 2],
    /// Whether each landing starts the timer anew.
    pub restarts: bool,
}

impl Tries {
    /// Reads the tries of a movement profile for a bot whose jumps have some speed, if its timer ever ends. If it has another
    /// time for those in the air, that one counts for a bot that has some.
    pub fn read(profile: &Profile, speed: f64) -> Option<Self> {
        let pauses = pauses(profile);
        let [on_ground, in_air] = pauses.map(|pause| pause.mean());
        let air_jumps = if in_air > 0.0 {
            (profile.number("JumpMaxCount") as u32).saturating_sub(1)
        } else {
            0
        };
        let timer = if air_jumps > 0 { in_air } else { on_ground };
        (profile.flag("CanJump?") && speed > 0.0 && on_ground > 0.0).then(|| Self {
            timer,
            chance: profile.number("JumpChance").min(1.0),
            air_jumps,
            swap_time: None,
            pauses,
            restarts: restarts(profile),
        })
    }

    /// Tells whether there is no shorter time between two tries.
    fn is_shortest(self) -> bool {
        self.timer <= AIMBEAST.common_lifts.shortest_jump + AIMBEAST.common_lifts.rounding
    }

    /// Tells whether only a bot that jumps at each landing can have this chance. In the
    /// shortest time, only a key that is never up is sure to make it jump, and in a longer one
    /// only a key that is held in turns.
    pub(crate) fn keeps_jumping(self) -> bool {
        self.air_jumps == 0
            && self.chance > AIMBEAST.jump_tries.most
            && self.is_shortest() == (self.chance == 1.0)
    }

    /// Returns when a bot that jumps as often holds its key, if it keeps its movement profile like
    /// this or for good.
    pub(crate) fn jumps(self, keeps_jumping: bool, stay: Option<Stay>) -> Jumps {
        let is_always = self.chance == 1.0 && self.keeps_jumping();
        let [time, chance] = if self.chance == 1.0 {
            [self.timer, 1.0]
        } else if keeps_jumping {
            [self.timer / (1.0 - self.chance), self.chance]
        } else {
            self.presses()
        };
        let stay = stay.zip(self.swap_time).filter(|_| !is_always);
        let [time, chance] = stay.map_or([time, chance], |(stay, swap_time)| {
            let part = whole_times(swap_time, self.timer) * self.timer / swap_time.mean();
            keys_in(stay, time / part, chance, keeps_jumping)
        });
        let (time, held) = if chance == 1.0 && !is_always {
            let pause = Range::default();
            (time / 2.0, Held::InTurns { pause })
        } else {
            (time, Held::ByChance(chance))
        };
        Jumps {
            interval: Range::new(time, time),
            held,
        }
    }

    /// Returns the interval and the chance of a bot that must release its key before it jumps
    /// again. A chance and its opposite lead to the same jumps, and this is the lower one.
    fn presses(self) -> [f64; 2] {
        if self.chance <= AIMBEAST.jump_tries.most {
            let root = (1.0 - self.chance / AIMBEAST.jump_tries.most).sqrt();
            [
                self.timer / AIMBEAST.jump_tries.intervals,
                0.5 * (1.0 - root),
            ]
        } else if self.is_shortest() {
            let tries =
                (1.0 - self.chance).logarithm() / (1.0 - AIMBEAST.jump_tries.most).logarithm();
            [self.timer / tries / AIMBEAST.jump_tries.intervals, 0.5]
        } else {
            [self.timer / (4.0 * self.chance), 0.5]
        }
    }
}

/// Returns the interval and the chance to hold the key of a bot that only keeps its movement profile
/// for some time, from those that lead to as many jumps if it keeps it for good. This is the way
/// back of [`tries_in`]. Each change of the profile has a decision, even if that is too many.
fn keys_in(stay: Stay, endless: f64, chance: f64, keeps_jumping: bool) -> [f64; 2] {
    let time = stay.time.mean();
    let decisions = time / endless;
    if !decisions.is_normal() {
        return [0.0; 2];
    }
    let most = decisions.max(stay.changes);
    let chance = if chance == 1.0 {
        1.0
    } else if keeps_jumping {
        let jumps = decisions * chance / (1.0 - chance);
        jumps / (jumps + most)
    } else {
        chance_in(stay, most, decisions * chance * (1.0 - chance))
    };
    [stay.left / (most - stay.changes / 2.0), chance]
}

/// Returns the chance to hold the key by which a bot that must release it jumps this often with this
/// many decisions, while it keeps its movement profile. Before the first one, its key is up unless the
/// profile before holds it, and later by the opposite of the chance. Of two chances that lead to the
/// same jumps, this is the lower one.
fn chance_in(Stay { changes, held, .. }: Stay, decisions: f64, jumps: f64) -> f64 {
    let later = decisions - changes;
    let most = changes * (1.0 - held) + later;
    let root = (most * most - 4.0 * later * jumps).max(0.0).sqrt();
    2.0 * jumps / (most + root)
}

/// Returns how many whole times end within one from a range on average. One that would end together with it does not.
fn whole_times(range: Range, time: f64) -> f64 {
    let count = |end: f64| ((end / time - AIMBEAST.common_lifts.rounding).ceil() - 1.0).max(0.0);
    let sum = |end: f64| {
        let count = count(end);
        count * (end - time * (count + 1.0) / 2.0)
    };
    if range.max - range.min > AIMBEAST.common_lifts.rounding {
        (sum(range.max) - sum(range.min)) / (range.max - range.min)
    } else {
        count(range.max)
    }
}
