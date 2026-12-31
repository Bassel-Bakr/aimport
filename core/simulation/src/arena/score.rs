//! Counts the points of the player as the game does (0x141297d80, 0x141134090, 0x141137770 and 0x14107c2c0 in KovaaKs,
//! docs/porting-followup.md, C-107).

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

use super::Arena;
use super::health::single;
use crate::SIMULATION;
use crate::clocks::Clock;
use contracts::run::Sums;
use geometry::maths::Maths;

/// What gives and takes points in a scenario (+0x130 of the scenario).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Worth {
    /// The points for a kill.
    pub kill: f64,
    /// Those for a hit.
    pub hit: f64,
    /// Those for a point of damage.
    pub damage: f64,
    /// Those for a projectile that hits somebody directly.
    pub direct: f64,
    /// Those for one that hits somebody in the air.
    pub midair: f64,
    /// Those for a second of the game that is left.
    pub second: f64,
    /// Those for a centimetre that the player goes.
    pub way: f64,
    /// The most points for that. 0 does not limit them.
    pub most_for_way: f64,
    /// What a miss takes away.
    pub miss: f64,
    /// What it takes away to reload.
    pub reload: f64,
    /// What a projectile takes away that hits the player directly.
    pub directed: f64,
    /// What a point of damage to the player takes away.
    pub taken: f64,
    /// What a projectile of the player takes away that hits somebody in the air (`ScoreLossPerMidairDirected`, which counts the same hits as
    /// [`Worth::midair`]).
    pub midaired: f64,
    /// What a death takes away.
    pub death: f64,
    /// By which powers of the accuracy, of the part of the possible damage and of the part of the kills in kills and deaths the points are
    /// multiplied.
    pub powers: [f64; 3],
    /// Whether damage counts that is more than the health that is left (`EnableOverDamage`).
    pub counts_all: bool,
    /// Which steps of the player count.
    pub step: Step,
    /// For how many seconds after the target has changed its keys those count, too, that fitted before.
    pub grace: f64,
    /// What strafes give, if they do.
    pub strafes: Option<Strafes>,
}

/// Which steps of the player give points, by his keys and those of whom he hit last (`DistanceScoreCondition`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Step {
    /// All of them.
    #[default]
    Any,
    /// Those with the same key to a side.
    LooseAntiMirror,
    /// Those with the other key to a side.
    LooseMirror,
    /// Those with the other key to a side, and the other one ahead or back.
    StrictAntiMirror,
    /// Those with the same key to a side, and the other one ahead or back.
    StrictMirror,
}

impl Step {
    /// Returns how the keys ahead and to the right have to be compared to those of the target: the same with 1, the others with -1. With 0,
    /// they do not matter (0x141137770).
    fn signs(self) -> [f64; 2] {
        match self {
            Self::Any => [0.0, 0.0],
            Self::LooseAntiMirror => [0.0, 1.0],
            Self::LooseMirror => [0.0, -1.0],
            Self::StrictAntiMirror => [-1.0, -1.0],
            Self::StrictMirror => [-1.0, 1.0],
        }
    }
}

/// What the strafes of a player give (the settings `MBS*`).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Strafes {
    /// After how many seconds the factor changes. No strafe counts for longer than the last one.
    pub ends: [f64; 3],
    /// The points for a second of a strafe that ends before the first of these times, before the second one, or later.
    pub factors: [f64; 3],
    /// Whether the keys ahead and back count instead of those to the sides.
    pub is_ahead: bool,
    /// Whether they only count while somebody can see a bot.
    pub needs_bot: bool,
    /// The most points for all of them. 0 does not limit them.
    pub most: f64,
}

impl Strafes {
    /// Returns the points for a second of a strafe that took some time.
    fn factor(&self, time: f64) -> f64 {
        let place = self.ends[..2].iter().position(|end| time < single(*end));
        self.factors[place.unwrap_or(2)]
    }

    /// Returns the points of all strafes with those of one more (0x14107a9f0).
    fn add(&self, sum: f64, more: f64) -> f64 {
        let sum = single(sum + single(more));
        if self.most > SIMULATION.arena_score.least {
            sum.min(self.most)
        } else {
            sum
        }
    }
}

/// What the player has done so far, as far as it counts.
#[derive(Debug, Clone, Default)]
pub struct Score {
    /// How many of his bullets counted, and how many hits (+0x290 and +0x288 of his weapons).
    shots: [u32; 2],
    /// The damage that he did, and that he could have done (+0xa20 of the character, and +0x2ac of his weapons).
    damage: [f64; 2],
    /// How many of his projectiles hit somebody directly, and how many of these somebody in the air (+0xa10 and +0xa18).
    direct: [u32; 2],
    /// How many projectiles hit him directly (+0xa14).
    directed: u32,
    /// Whom he hit last (+0x6c0 of his controller).
    target: Option<usize>,
    /// How far he went, as far as that counts (+0x5fc).
    way: f64,
    /// Where he was when that was asked last (+0x5f0).
    last: [f64; 2],
    /// When that is asked next.
    due: f64,
    /// The keys of the target ahead and to the right then (+0x684 and +0x680).
    keys: [f64; 2],
    /// For how long the keys count, too, that fitted before the target changed its own (+0x68c and +0x688).
    grace: Option<f64>,
    /// The points for his strafes (+0x100 of what counts them).
    strafes: f64,
    /// How long the strafe of now takes (+0xd8).
    time: f64,
    /// The key of the last strafe, or 0 before the first one (+0x108).
    side: f64,
    /// Whether that goes on (+0x104).
    is_strafing: bool,
}

/// Returns a key as a whole number.
fn whole(key: f64) -> f64 {
    (key + SIMULATION.arena_score.half).floor()
}

impl Score {
    /// Notices which keys the target holds now. For some time after it has changed them, the old ones count as well (0x1411376c0 and
    /// 0x141139380).
    fn heed(&mut self, worth: &Worth, target: [f64; 2]) {
        let [heeds_ahead, _] = worth.step.signs();
        let [ahead, right] = target.map(whole);
        let keys = [
            if heeds_ahead == 0.0 {
                self.keys[0]
            } else {
                ahead
            },
            right,
        ];
        if keys == self.keys {
            let left = self.grace.map(|left| left - SIMULATION.arena_score.every);
            self.grace = left.filter(|left| *left > 0.0);
        } else {
            (self.keys, self.grace) = (keys, Some(worth.grace));
        }
    }

    /// Tells whether a step counts with these keys of the player and of his target. Just after the target has changed its keys, the opposite does
    /// as well. Only then, the game does not round the key of the target for [`Step::LooseMirror`], and rounds it before it takes the opposite for
    /// [`Step::LooseAntiMirror`] (0x141137770).
    fn fits(&self, worth: &Worth, own: [f64; 2], target: [f64; 2]) -> bool {
        let signs = worth.step.signs();
        let fits = |way: f64| {
            let axes = signs.iter().zip(own.iter().zip(target));
            axes.into_iter().all(|(sign, (own, other))| {
                *sign == 0.0 || whole(way * sign * other) == whole(*own)
            })
        };
        let fitted = || match worth.step {
            Step::LooseMirror => target[1] == whole(own[1]),
            Step::LooseAntiMirror => -whole(target[1]) == whole(own[1]),
            _ => fits(-1.0),
        };
        fits(1.0) || self.grace.is_some() && fitted()
    }

    /// Adds the way to where the player is now, if his keys let it count. Without a target that these need, nothing happens, so the next
    /// step counts from where the last one ended (0x141137770, 0x141134090 and 0x141138770).
    fn walk(&mut self, worth: &Worth, own: [f64; 2], target: Option<[f64; 2]>, place: [f64; 2]) {
        let mut counts = worth.step == Step::Any;
        if !counts {
            let Some(target) = target else { return };
            self.heed(worth, target);
            counts = self.fits(worth, own, target);
        }
        let [x, y] = std::mem::replace(&mut self.last, place);
        if counts {
            self.way = single(self.way + single((place[0] - x).hypotenuse(place[1] - y)));
        }
    }

    /// Lets a strafe go on for a frame with a key, or begins and ends one (0x14107c2c0).
    fn strafe(&mut self, strafes: &Strafes, key: f64, is_watched: bool, frame: f64) {
        let side = whole(key);
        if self.is_strafing {
            let factor = if -side == self.side {
                strafes.factor(self.time)
            } else if side == 0.0 {
                return;
            } else if is_watched {
                let [.., longest] = strafes.ends;
                self.time = single(self.time + frame).min(single(longest));
                return;
            } else {
                strafes
                    .factors
                    .into_iter()
                    .fold(f64::NEG_INFINITY, f64::max)
            };
            self.strafes = strafes.add(self.strafes, self.time * factor);
            self.is_strafing = false;
        }
        self.begin_strafe(key, is_watched);
    }

    /// Begins a strafe if the key is the other one than that of the last strafe. The first one can have any key (0x14107bb80).
    fn begin_strafe(&mut self, key: f64, is_watched: bool) {
        let side = whole(key);
        let is_new = if self.side == 0.0 {
            key.abs() > SIMULATION.arena_score.dead
        } else {
            -side == self.side
        };
        if is_new && is_watched {
            (self.side, self.time, self.is_strafing) = (side, 0.0, true);
        }
    }

    /// Returns what the game shows of his shots (0x14106b300, and the widgets `SessionStatistics` and `ChallengeEndScore`).
    pub(super) fn sums(&self) -> Sums {
        let ([shots, hits], [damage, possible]) = (self.shots, self.damage);
        Sums {
            shots,
            hits,
            damage,
            possible,
        }
    }

    /// Returns the points for the way of the player (0x1411de770).
    fn way(&self, worth: &Worth) -> f64 {
        let points = self.way * worth.way;
        if points < 0.0 {
            0.0
        } else if worth.most_for_way.abs() > SIMULATION.arena_score.least {
            points.min(worth.most_for_way)
        } else {
            points
        }
    }
}

/// Returns a part of a whole, or 0 without one (0x142d31d90).
fn part(part: f64, whole: f64) -> f64 {
    if whole == 0.0 { 0.0 } else { part / whole }
}

impl Arena<'_> {
    /// Begins to count how far the player goes (0x1411326c0).
    pub(super) fn begin_score(&mut self) {
        self.score.due = SIMULATION.arena_score.every;
        if let Some(player) = self.player {
            Clock::Way.list(player, &self.ledger).set(0, self.score.due);
        }
    }

    /// Counts the way of the player from here on, because he has just been put here (0x141136990).
    pub(super) fn begin_way(&mut self, index: usize) {
        if self.player == Some(index) {
            let middle = self.all[index].figure.middle();
            self.score.last = [middle.x, middle.y];
        }
    }

    /// Looks how far the player went, which a timer does all the time (0x141137770).
    pub(super) fn measure_way(&mut self, index: usize, timer: usize) {
        let keys = |index: usize| self.all[index].figure.mind.held().ways;
        let (own, target) = (keys(index), self.score.target.map(keys));
        let middle = self.all[index].figure.middle();
        self.score
            .walk(&self.stage.limits.worth, own, target, [middle.x, middle.y]);
        self.score.due += SIMULATION.arena_score.every;
        Clock::Way
            .list(index, &self.ledger)
            .again(timer, self.score.due);
    }

    /// Lets the strafes of the player go on for a frame (0x14107c2c0, 0x14107ae60 and 0x14107b100).
    pub(super) fn count_strafes(&mut self) {
        let Some((player, strafes)) = self.player.zip(self.stage.limits.worth.strafes) else {
            return;
        };
        let mut bots = self.all.iter().filter(|being| being.wits.is_some());
        let is_watched =
            !strafes.needs_bot || bots.any(|bot| !bot.has_left && !bot.figure.is_hidden());
        let [ahead, right] = self.all[player].figure.mind.held().ways;
        let key = if strafes.is_ahead { ahead } else { right };
        self.score
            .strafe(&strafes, key, is_watched, self.beat_of(player));
    }

    /// Notices whom the player has hit last (0x14106bbf0).
    pub(super) fn mark(&mut self, by: usize, victim: usize) {
        if self.player == Some(by) {
            self.score.target = Some(victim);
        }
    }

    /// Forgets a character that waits for its next life, if it is the one that the player has hit last (0x141134070). One that has lost its last
    /// life stays the target, with the keys that it held then.
    pub(super) fn unmark(&mut self, index: usize) {
        self.score.target.take_if(|target| *target == index);
    }

    /// Tells whether something that a weapon does counts, which has to be one of those that the player can have in his hands
    /// (0x14106b300).
    fn counts_weapon(&self, [index, weapon]: [usize; 2]) -> bool {
        self.player == Some(index) && weapon < self.all[index].arms.slots()
    }

    /// Counts a bullet that could do some damage (0x14108ef50 and 0x141093290).
    pub(super) fn count_bullet(&mut self, by: [usize; 2], possible: f64) {
        if self.counts_weapon(by) {
            self.score.shots[0] += 1;
            let sum = &mut self.score.damage[1];
            *sum = single(*sum + single(possible));
        }
    }

    /// Counts a hit (0x141088cb0, 0x14108aca0 and 0x141078350).
    pub(super) fn count_mark(&mut self, by: [usize; 2]) {
        if self.counts_weapon(by) {
            self.score.shots[1] += 1;
        }
    }

    /// Counts the damage of a hit, but not more than the health that the victim has now, unless the scenario wants that (0x141084a50).
    pub(super) fn count_damage(&mut self, by: usize, victim: usize, damage: f64) {
        if self.player == Some(by) && self.is_mark(by, victim) {
            let left = self.all[victim].health.left;
            let is_whole = self.stage.limits.worth.counts_all;
            let more = if is_whole { damage } else { damage.min(left) };
            let sum = &mut self.score.damage[0];
            *sum = single(*sum + single(more));
        }
    }

    /// Counts a projectile that hits somebody of another team directly (0x141077e00).
    pub(super) fn count_direct(&mut self, by: usize, victim: usize) {
        let being = &self.all[victim];
        if being.member.traits.is_uncounted || self.seen[by].is_mate(&self.seen[victim]) {
            return;
        }
        let is_midair = !being.figure.stands();
        if self.player == Some(victim) {
            self.score.directed += 1;
        }
        if self.player == Some(by) {
            self.score.direct[0] += 1;
            self.score.direct[1] += u32::from(is_midair);
        }
    }

    /// Returns what the game shows of the shots of the player, as they were when the run ended.
    pub(crate) fn all_sums(&self) -> Sums {
        self.result
            .map_or_else(|| self.score.sums(), |(_, sums)| sums)
    }

    /// Returns the points of the player so far, or those with which the run has ended (0x141297d80).
    pub(crate) fn points(&self) -> Option<f64> {
        if let Some((points, _)) = self.result {
            return points;
        }
        let player = &self.all[self.player?];
        let (limits, score) = (&self.stage.limits, &self.score);
        let worth = &limits.worth;
        let [shots, hits, direct, midair, directed, kills, deaths] = [
            score.shots[0],
            score.shots[1],
            score.direct[0],
            score.direct[1],
            score.directed,
            player.kills,
            player.lives.deaths,
        ]
        .map(f64::from);
        let [damage, possible] = score.damage;
        let speed = if limits.speed == 0.0 {
            1.0
        } else {
            limits.speed
        };
        let gains = midair * worth.midair
            + kills * worth.kill
            + damage * worth.damage
            + hits * worth.hit
            + direct * worth.direct
            + self.left.max(0.0) * speed * worth.second
            + score.way(worth)
            + score.strafes;
        let losses = (shots - hits) * worth.miss
            + player.arms.reloaded() * worth.reload
            + directed * worth.directed
            + player.health.taken * worth.taken
            + midair * worth.midaired
            + deaths * worth.death;
        let shares = [
            part(hits, shots),
            part(damage, possible),
            part(kills, kills + deaths),
        ];
        let powers = shares
            .into_iter()
            .zip(worth.powers)
            .filter(|(_, power)| *power != 0.0);
        let factor: f64 = powers.map(|(share, power)| share.power(power)).product();
        Some((gains - losses) * factor * self.adapted.worth())
    }
}

#[cfg(test)]
mod tests;
