//! Reads the player, the bots and the weapons from the profile sections of a
//! KovaaKs scenario (docs/kovaaks-sce-format.md, sections 3.4 and 4.2 to 4.6).

/// Tests with the recorded tables.
#[cfg(test)]
mod tests;

use std::collections::BTreeSet;

use crate::flight::read::Journey;
use crate::flight::read::Means;
use crate::file::format::Line;
use crate::file::format::Section;
use crate::weapon::fuses::AT_ONCE;
use crate::file::kinds::ABILITIES;
use crate::file::kinds::BOT;
use crate::file::kinds::CHARACTER;
use crate::file::kinds::DASH;
use crate::file::kinds::DETAILS;
use crate::file::kinds::DODGE;
use crate::file::kinds::GUN;
use crate::file::kinds::Kind;
use crate::file::kinds::MELEE;
use crate::file::kinds::ROTATION;
use crate::file::kinds::SPRINT;
use crate::file::kinds::WEAPON;
use crate::map::read::distance_to_body;
use crate::map::read::has_enemies;
use crate::map::read::is_mate;
use crate::read::split_extension;
use crate::common::rise::Rise;
use crate::HEALTH_STEP;
use crate::OUT_OF_REACH;
use crate::STEEPEST_SLOPE;
use crate::weapon::aiming;
use crate::weapon::backfire;
use crate::flight::boosts;
use crate::dash::cooldowns;
use crate::crouch::read as crouching;
use crate::dash::read as dashes;
use crate::flight::drifts;
use crate::flight::read as flights;
use crate::weapon::fuses;
use crate::spawn::read as groups;
use crate::weapon::gunfire;
use crate::reaction::read as reactions;
use crate::score::read as rules;
use crate::dash::sprints;
use contracts::model::profiles::AirJumps;
use contracts::model::profiles::Bot;
use contracts::model::profiles::Change;
use contracts::model::profiles::Character;
use contracts::model::profiles::ClearView;
use contracts::model::profiles::Directions;
use contracts::model::profiles::FARTHEST;
use contracts::model::profiles::Falloff;
use contracts::model::profiles::First;
use contracts::model::profiles::Flight;
use contracts::model::profiles::Half;
use contracts::model::profiles::Head;
use contracts::model::profiles::Heading;
use contracts::model::profiles::Held;
use contracts::model::profiles::Hitbox;
use contracts::model::profiles::Jetpack;
use contracts::model::profiles::Jumps;
use contracts::model::profiles::Knockback;
use contracts::model::profiles::Magazine;
use contracts::model::profiles::Movement;
use contracts::model::profiles::Pattern;
use contracts::model::profiles::Player;
use contracts::model::profiles::Projectile;
use contracts::model::profiles::Push;
use contracts::model::profiles::Range;
use contracts::model::profiles::Reaction;
use contracts::model::profiles::Recoil;
use contracts::model::profiles::Shape;
use contracts::model::profiles::Slowdown;
use contracts::model::profiles::Spread;
use contracts::model::profiles::Start;
use contracts::model::profiles::Swing;
use contracts::model::profiles::WallTurn;
use contracts::model::profiles::Weapon;
use contracts::model::BotKind;
use contracts::model::Bots;
use contracts::model::HitDamage;
use contracts::model::Order;
use contracts::model::Scenario;
use contracts::model::Sourced;
use contracts::report::Report;
use geometry::space::Point;
use support::settings::MissingKey;
use support::settings::Settings;
use support::settings::parse_number;
use support::settings::parse_signed;
use support::settings::shorten;

/// Delay in seconds that nobody notices.
const FRAME: f64 = 0.02;

/// Shortest time in seconds between two tries of a bot to use an ability, because it only
/// tries once in a frame.
pub(crate) const SHORTEST_TRY: f64 = 0.01;

/// Time in seconds of one frame in the game. Players decide about it, and many who train to aim have
/// a screen for 240 frames in a second.
const PLAYED_FRAME: f64 = 1.0 / 240.0;

/// Share of the time between two tries that only comes from rounded numbers.
pub(crate) const ROUNDING: f64 = 1e-6;

/// Seconds of fuel that last for a whole run.
const ENDLESS: f64 = 100.0;

/// Distance in cm that a projectile must be able to fly, so that it can hit anybody.
const NEAREST: f64 = 100.0;

/// Part of the time between two shots that the time of another weapon may differ by without being a loss.
const SAME_PAUSE: f64 = 0.2;

/// Reason for a weapon that only shoots in the sights.
const NO_SIGHTS: &str = "it also shoots without aiming down the sights";

/// Reason for two weapons that become one.
const TOGETHER: &str = "it and the weapon that shoots with it are one, so a shot counts as one hit";

/// Reason for a profile that the file does not have.
const MISSING: &str = "the file has no profile with this name, so a plain one is used";

/// Reason for the bots of several rotations.
const ONE_ORDER: &str =
    "the bots of all slots follow each other in one order, which differs if some live longer";

/// Reason for slots with different bots of which some come from a rotation.
const MIXED: &str = "every slot can have any of the bots, so the number of each bot varies";

/// Reason for a player with the inverted rule for what is in view.
const INVERTED: &str = "new bots appear anywhere, not only where the player looks if possible";

/// Share of its radius that a body keeps away from others in any case.
const OWN_ROOM: f64 = 1.5;

/// Reason for a section of a kind that no known file has.
const UNKNOWN_SECTION: &str = "this section is not known";

/// Reason for melee abilities that hurt or push others, unless they are the pushes of a helper.
const MELEE_HITS: &str = "its melee hits on others are lost";

/// Reason for a character that hits or kills others to get health back.
const HEALING: &str = "its hits and kills give it no health back";

/// Reason for abilities of a bot that shoot, unless it only kills itself with them.
const GUN_ABILITIES: &str = "the shots of its abilities are lost";

/// Reason for a dash that is lost, because another one is converted.
const OTHER_DASH: &str = "another one of its dashes is converted instead, which moves it farther";

/// Distance in centimetres that a shot without a flight must reach to hit anybody.
const NO_REACH: f64 = 1.0;

/// Forgets for each bot that it hurts itself before it dies, if the player kills it with any hit anyway
/// and the points for its damage, if there are any, do not depend on the health that is left.
pub(crate) fn forget_steps(scenario: &mut Scenario) {
    let player = scenario.player.iter();
    let weapons = player.flat_map(|player| &player.value.weapons);
    let damages = weapons.map(|weapon| match &weapon.value {
        Weapon {
            damage,
            falloff: None,
            ..
        } => damage.body.min(damage.head),
        _ => 0.0,
    });
    let damage = damages.reduce(f64::min).unwrap_or_default();
    let points = &scenario.points;
    if points.per_damage.value != 0.0 && points.capped_damage.value {
        return;
    }
    let bots = &mut scenario.bots.value.kinds;
    for bot in bots.iter_mut().filter_map(|kind| kind.profile.as_mut()) {
        if bot.value.character.health <= damage {
            bot.caveats.retain(|caveat| *caveat != AT_ONCE);
        }
    }
}

/// Lets a bot fly at the player until it dies or stays there, instead of what its abilities do alone.
fn fly(bot: Sourced<Bot>, flight: Sourced<Journey>) -> Sourced<Bot> {
    let mut bot = bot.with(&flight);
    let Journey {
        approach,
        blast,
        shoots,
    } = flight.value;
    let is_done = |caveat| caveat == ABILITIES || caveat == GUN_ABILITIES;
    bot.caveats.retain(|caveat| !is_done(*caveat));
    gunfire::disarm(&mut bot, shoots);
    if !approach.stays() {
        bot.value.character.regeneration = -bot.value.character.health / approach.time();
    }
    bot.value.approach = Some(approach);
    bot.value.blast = blast;
    (bot.value.boost, bot.value.dash) = (None, None);
    bot
}

/// Returns the items of a list that are not empty.
pub(crate) fn split_names(list: &str) -> Vec<&str> {
    list.split(';').filter(|name| !name.is_empty()).collect()
}

/// Returns the names in a list with their weights. Names without a usable
/// weight have the weight 1, and those with the weight 0 are left out, unless
/// that leaves none.
fn weighted<'a>(profile: &'a Settings, names: &str, weights: &str) -> Vec<(&'a str, f64)> {
    let weights = profile.text(weights).split(';');
    let weights = weights.map(|weight| parse_number(weight).unwrap_or(1.0));
    let names = profile.text(names).split(';');
    let names = names.zip(weights.chain(std::iter::repeat(1.0)));
    let mut entries: Vec<_> = names.filter(|(name, _)| !name.is_empty()).collect();
    if entries.iter().all(|(_, weight)| *weight == 0.0) {
        entries.iter_mut().for_each(|(_, weight)| *weight = 1.0);
    }
    entries.retain(|(_, weight)| *weight > 0.0);
    entries
}

/// Reads a vector such as `X=3000.000 Y=0.000 Z=0.000`. Numbers that are missing
/// or not usable are 0.
pub(crate) fn vector(text: &str) -> Point {
    let axes = text.split_whitespace();
    let axes = axes.map(|axis| parse_signed(axis.split_once('=')?.1));
    let mut axes = axes.map(Option::unwrap_or_default);
    Point::from([(); 3].map(|()| axes.next().unwrap_or_default()))
}

/// Returns the name of a section.
fn section_name<'a>(section: &'a Section) -> &'a str {
    let mut lines = section.lines.iter().rev();
    let name = lines.find_map(|line| match line {
        Line::Pair { key, value } if key.eq_ignore_ascii_case("Name") => Some(value.as_ref()),
        _ => None,
    });
    name.unwrap_or_default()
}

/// Shows a section as a report does.
fn show(kind: &str, section: &Section) -> String {
    let name = match section_name(section) {
        "" => "(no name)",
        name => name,
    };
    format!("[{}] {}", shorten(kind), shorten(name))
}

/// The profile sections of a scenario.
pub(crate) struct Profiles<'a> {
    /// All sections in their order.
    sections: &'a [Section<'a>],
}

impl<'a> Profiles<'a> {
    /// Takes the sections of a file.
    pub fn new(sections: &'a [Section<'a>]) -> Self {
        Self { sections }
    }

    /// Finds a profile. An exact match of the name wins over one that only
    /// differs in case.
    pub fn section(&self, kind: &Kind, name: &str) -> Option<&'a Section<'a>> {
        let sections = self.sections.iter();
        let mut sections = sections.filter(|section| section.name == kind.name);
        let exact = sections.clone().find(|found| section_name(found) == name);
        exact.or_else(|| sections.find(|found| section_name(found).eq_ignore_ascii_case(name)))
    }

    /// Reads a profile, with everything that the model cannot have as caveats.
    /// If it is missing, the settings with its name are the sources, and
    /// everything is at its default.
    pub(crate) fn find(
        &self,
        kind: &'static Kind,
        name: &str,
        named_by: &[String],
    ) -> Sourced<Settings<'a>> {
        let section = self.section(kind, name);
        let profile = kind.read(section);
        match section {
            Some(section) => Sourced {
                sources: vec![show(kind.name, section)],
                caveats: profile.losses(),
                value: profile,
            },
            None => Sourced {
                sources: named_by.to_vec(),
                caveats: vec![MISSING],
                value: profile,
            },
        }
    }

    /// Reads the profile of a character.
    fn body(&self, name: &str, named_by: &[String]) -> Sourced<Settings<'a>> {
        let mut found = self.find(&CHARACTER, name, named_by);
        rules::forget_unused(&mut found);
        let jump = found.value.range("JumpVelocityMin", "JumpVelocityMax");
        let varies = found.value.is_default("JumpVelocity") && jump.min < jump.max;
        if varies {
            found.caveat("the height of its jumps varies, so the highest is used")
        } else {
            found
        }
    }

    /// Reads the settings of a character. If it is missing, they are at their
    /// defaults.
    pub fn character(&self, name: &str) -> Settings<'a> {
        CHARACTER.read(self.section(&CHARACTER, name))
    }

    /// Returns the names of the bots that can be in a slot.
    pub fn slot(&self, slot: &str) -> Vec<String> {
        let (name, extension) = split_extension(slot, &["bot", "rot"]);
        let is_rotation = extension.eq_ignore_ascii_case("rot");
        match is_rotation.then(|| self.rotation(name)).flatten() {
            Some(rotation) => {
                let kinds = rotation.value.kinds.into_iter();
                kinds.map(|kind| kind.name).collect()
            }
            None => vec![name.to_owned()],
        }
    }

    /// Reads the player.
    pub fn player(&self, top: &Settings) -> Sourced<Player> {
        let named_by = top.describe(&["PlayerProfile"]);
        let found = self.body(top.text("PlayerProfile"), &named_by);
        let profile = &found.value;
        let key = "InvinciblePlayer";
        let invincible = top.sourced(top.flag(key) || profile.flag(key), &[key]);
        let mut weapons: Vec<Sourced<Weapon>> = Vec::new();
        for name in split_names(profile.text("WeaponProfileNames")) {
            let weapon = self.weapon(name, &found.sources, profile);
            let losses = explosion_losses(self.section(&WEAPON, name), invincible.value);
            let weapon = losses.fold(weapon, Sourced::caveat);
            if !weapons.contains(&weapon) {
                weapons.push(weapon);
            }
        }
        let player = Player {
            character: character(top.text("PlayerProfile"), profile, invincible.value),
            weapons,
            clear_view: clear_view(profile),
        };
        let has_inverted = profile.flag("InvertBlockedSpawn") && blocks_view(profile);
        let keeps_away = profile.signed("BlockedSpawnRadius") > 0.0;
        let caveat = "nothing keeps other characters away from where the player appears";
        let caveat = keeps_away.then_some(caveat);
        let caveats = caveat.into_iter().chain(has_inverted.then_some(INVERTED));
        let heals = !invincible.value && heals(profile) && self.is_hurt(top, profile);
        let caveats = caveats.chain(heals.then_some(HEALING));
        let player = found.map(|_| player).with(&invincible);
        caveats.fold(player, Sourced::caveat)
    }

    /// Tells whether a player with these settings loses health by itself, or because a bot has a weapon
    /// or an ability that hurts.
    fn is_hurt(&self, top: &Settings, player: &Settings) -> bool {
        let slots = split_names(top.text("AddedBots"));
        let mut names = slots.into_iter().flat_map(|slot| self.slot(slot));
        let hurts = |name: String| {
            let bot = BOT.read(self.section(&BOT, &name));
            let body = self.character(bot.text("CharacterProfile"));
            let abilities = split_names(body.text("AbilityProfileNames")).into_iter();
            let mut abilities =
                abilities.map(|name| split_extension(name, &["abilmelee", "abilwep"]).1);
            self.shoots(&bot, &body) || abilities.any(|extension| !extension.is_empty())
        };
        player.signed("HealthRegenPerSec") < 0.0 || names.any(hurts)
    }

    /// Tells whether the shots of a weapon hurt or push somebody. One that the file does not have may
    /// do so.
    fn harms(&self, name: &str) -> bool {
        self.section(&WEAPON, name).is_none_or(|section| {
            let profile = WEAPON.read(Some(section));
            let explodes =
                profile.flag("Explosive") && profile.number("DamageAtCenter") != Some(0.0);
            weapon_damage(&profile).body > 0.0 || knockback(&profile).is_some() || explodes
        })
    }

    /// Returns the weapon that one with these settings shoots in the sights, if its own projectiles vanish before
    /// they can hit anybody (docs/porting-followup.md, C-087).
    fn only_in_sights<'s>(&self, profile: &Settings<'s>) -> Option<&'s str> {
        let names = split_names(profile.text("ADSShoot"));
        let name = names.first().copied().filter(|name| self.harms(name))?;
        let other = WEAPON.read(Some(self.section(&WEAPON, name)?));
        let is_only = profile.flag("CanAimDownSight") && vanishes(profile) && !vanishes(&other);
        is_only.then_some(name)
    }

    /// Returns the weapons that shoot together with one with these settings, if they can become a single one with
    /// it, and whether any other second weapon is lost.
    fn second_weapons(&self, profile: &Settings) -> (Vec<Settings<'_>>, bool) {
        let read = |key: &str| {
            let names = split_names(profile.text(key)).into_iter();
            let names = names.filter(|name| self.harms(name));
            let read = |name| self.section(&WEAPON, name).map(|it| WEAPON.read(Some(it)));
            names.map(read).collect::<Option<Vec<_>>>()
        };
        let together = read("AlsoShoot")
            .filter(|others| others.iter().all(|other| shoot_as_one(profile, other)));
        let is_same = !profile.flag("CanAimDownSight")
            || read("ADSShoot")
                .is_some_and(|others| others.iter().all(|other| do_the_same(profile, other)));
        let is_lost = together.is_none() || !is_same;
        (together.unwrap_or_default(), is_lost)
    }

    /// Reads a weapon of a character with these settings.
    pub(crate) fn weapon(
        &self,
        name: &str,
        named_by: &[String],
        player: &Settings,
    ) -> Sourced<Weapon> {
        let found = self.find(&WEAPON, name, named_by);
        let profile = &found.value;
        if let Some(other) = self.only_in_sights(profile) {
            let other = self.weapon(other, named_by, player);
            return other.with(&found).caveat(NO_SIGHTS);
        }
        let is_projectile = is_projectile(profile);
        let number = |key| profile.number(key).unwrap_or_default();
        let shots = |key| number(key) / number("AmmoPerShot").max(1.0);
        let reach = number("MaxHitscanRange");
        let pause = number("TimeBetweenShots");
        let recoil = recoil(profile, pause);
        let has_recoil = recoil.up != Range::default() || recoil.sideways != Range::default();
        let growths = |keys: [&str; 2]| keys.map(|key| Growth::read(profile.text(key)));
        let angles =
            |growths: &[Growth; 2]| growths.each_ref().map(|it| it.last(pause, PLAYED_FRAME));
        let upright = growths(["SpreadSSH", "SpreadMSH"]);
        let [standing, moving] = angles(&upright);
        let crouched = angles(&growths(["SpreadSCH", "SpreadMCH"]));
        let in_sights = angles(&growths(["SpreadSSA", "SpreadMSA"]));
        let spreads =
            [[standing, moving], in_sights].map(|[standing, moving]| Spread { standing, moving });
        let aiming = aiming::read(profile, self.section(&WEAPON, name), spreads);
        let (seconds, loses_other) = self.second_weapons(profile);
        let aiming_losses = aiming::losses(profile, &aiming, spreads, loses_other);
        let mut weapon = Weapon {
            name: name.to_owned(),
            damage: weapon_damage(profile),
            falloff: falloff(profile),
            reach: (!is_projectile && reach < OUT_OF_REACH).then_some(reach),
            bullets: number("ShotsPerClick").max(1.0),
            shot_interval: pause,
            is_automatic: profile.text("Category").eq_ignore_ascii_case("FullyAuto"),
            magazine: (shots("MagazineMax") > 0.0 && number("AmmoPerShot") > 0.0).then(|| {
                Magazine {
                    shots: shots("MagazineMax"),
                    reload_time: number("ReloadTimeFromEmpty"),
                    shots_per_hit: 0.0,
                    shots_per_kill: shots("AmmoReloadedOnKill"),
                }
            }),
            projectile: is_projectile.then(|| projectile(profile)),
            spread: spreads[0],
            recoil: has_recoil.then_some(recoil),
            knockback: knockback(profile),
            stun: Some(number("StunDuration")).filter(|time| *time > 0.0),
            slowdown: slowdown(profile),
            aiming,
        };
        for second in &seconds {
            add_weapon(&mut weapon, second);
        }
        let is_charged = profile.text("Category") == "Charge";
        let grows = upright
            .iter()
            .any(|it| it.last(pause, PLAYED_FRAME) > it.first());
        let has_spread = weapon.spread != Spread::default();
        let is_square = has_spread && !profile.flag("CircularSpread");
        let can_walk = player.number("MaxSpeed") != Some(0.0);
        let mut factors = ["AccelSpeedModifier", "MaxSpeedModifier"].into_iter();
        let slows = can_walk && factors.any(|key| !profile.is_default(key));
        let mut weapon = aiming_losses
            .into_iter()
            .fold(found.map(|_| weapon), Sourced::caveat);
        if !seconds.is_empty() {
            weapon = weapon.caveat(TOGETHER);
        }
        if is_charged {
            weapon = weapon.caveat("it shoots at once instead of charging first");
        }
        if grows {
            let caveat = "the spread is always as large as after many shots instead of growing";
            weapon = weapon.caveat(caveat);
        }
        if is_square {
            weapon = weapon.caveat("the spread is a circle instead of a square");
        }
        if player.flag("CanCrouch") && crouched != [standing, moving] {
            weapon = weapon.caveat("the spread stays the same while the player crouches");
        }
        if slows {
            weapon = weapon.caveat("how it changes the player's speed is not converted yet");
        }
        weapon
    }

    /// Reads the bot in each slot. The weight of a bot is its number of slots,
    /// and the bots of a rotation share theirs.
    pub fn bots(&self, top: &Settings) -> Result<Sourced<Bots>, MissingKey> {
        let key = "AddedBots";
        let slots = split_names(top.text(key));
        let mut bots = top.sourced(Bots::default(), &[key]);
        let named_by = bots.sources.clone();
        let mut groups = Vec::new();
        let are_ordered = self.one_order(&slots).is_some();
        for slot in &slots {
            let (name, extension) = split_extension(slot, &["bot", "rot"]);
            let rotation = extension.eq_ignore_ascii_case("rot");
            let rotation = rotation.then(|| self.rotation(name)).flatten();
            groups.push(self.spawn_groups(name, rotation.as_ref()));
            match rotation {
                Some(rotation) if rotation.value.order == Order::InTurn && slots.len() == 1 => {
                    bots.value = rotation.value.clone();
                    bots = bots.with(&rotation);
                }
                Some(rotation) => {
                    for kind in &rotation.value.kinds {
                        bots.value.add(&kind.name, kind.weight);
                    }
                    bots = bots.with(&rotation);
                    bots.value.order = Order::Random;
                    if rotation.value.order == Order::InTurn && !are_ordered {
                        bots = bots.caveat("bots of a rotation appear at random, not in turn");
                    }
                }
                None => bots.value.add(name, 1.0),
            }
            bots.value.count += 1;
        }
        if bots.value.kinds.is_empty() {
            return Err(MissingKey(key));
        }
        let is_mixed = slots
            .iter()
            .any(|slot| !slot.eq_ignore_ascii_case(slots[0]));
        if is_mixed && !are_ordered && bots.value.order == Order::Random {
            bots = bots.caveat(MIXED);
        }
        if let Some(kinds) = self.one_order(&slots) {
            bots.value.kinds = kinds;
            bots.value.order = Order::InTurn;
            bots = bots.caveat(ONE_ORDER);
        }
        let names: Vec<_> = bots
            .value
            .kinds
            .iter()
            .map(|kind| kind.name.clone())
            .collect();
        for kind in &mut bots.value.kinds {
            let mut bot = self.bot(&kind.name, &named_by, top);
            let others = names.iter().filter(|name| **name != kind.name);
            let has_enemies = has_enemies(top, self, &kind.name, others.map(String::as_str));
            if !has_enemies {
                bot.value.pushes.clear();
            }
            self.arm(&mut bot, &kind.name, top, has_enemies);
            kind.profile = Some(bot);
        }
        groups::apply(&mut bots.value, &groups);
        keep_targets(&mut bots.value.kinds);
        Ok(bots)
    }

    /// Returns the names of the bots that a slot can have with their spawn groups: those of its
    /// rotation, or the one with its name.
    fn spawn_groups(&self, name: &str, rotation: Option<&Sourced<Bots>>) -> Vec<(String, i32)> {
        let kinds = rotation.map(|rotation| rotation.value.kinds.iter());
        let names = kinds.map(|kinds| kinds.map(|kind| kind.name.clone()).collect());
        let names: Vec<String> = names.unwrap_or_else(|| vec![name.to_owned()]);
        let group = |name: &String| self.find(&BOT, name, &[]).value.signed("SpawnGroup") as i32;
        let groups = names.iter().map(group).collect::<Vec<_>>();
        names.into_iter().zip(groups).collect()
    }

    /// Returns the bots of several slots in the order in which they appear, as long as all of them live equally
    /// long. This needs a rotation in each slot, and all of the same length without any chance.
    fn one_order(&self, slots: &[&str]) -> Option<Vec<BotKind>> {
        let turns = slots.iter().map(|slot| {
            let (name, extension) = split_extension(slot, &["bot", "rot"]);
            let is_rotation = extension.eq_ignore_ascii_case("rot");
            let found = is_rotation.then(|| self.rotation(name)).flatten()?.value;
            (found.order == Order::InTurn).then_some(found.kinds)
        });
        let turns: Vec<_> = turns.collect::<Option<_>>()?;
        let count = turns.first()?.len();
        let is_even = slots.len() > 1 && turns.iter().all(|kinds| kinds.len() == count);
        let order = (0..count).flat_map(|turn| turns.iter().map(move |kinds| kinds[turn].clone()));
        is_even.then(|| order.collect())
    }

    /// Reads the bots of a rotation, with weights that add up to 1. They only
    /// appear in turn if no weight matters.
    fn rotation(&self, name: &str) -> Option<Sourced<Bots>> {
        self.section(&ROTATION, name)?;
        let found = self.find(&ROTATION, name, &[]);
        let entries = weighted(&found.value, "ProfileNames", "ProfileWeights");
        let total: f64 = entries.iter().map(|(_, weight)| weight).sum();
        let first = entries.first()?.1;
        let is_even = entries.iter().all(|(_, weight)| *weight == first);
        let is_random = found.value.flag("Randomized");
        let kinds = entries.iter().map(|(name, weight)| BotKind {
            name: (*name).to_owned(),
            weight: weight / total,
            profile: None,
        });
        let bots = Bots {
            kinds: kinds.collect(),
            order: if !is_random && is_even {
                Order::InTurn
            } else {
                Order::Random
            },
            ..Bots::default()
        };
        let first = entries.first()?.0;
        let has_others = entries.iter().any(|(name, _)| *name != first);
        let repeats = is_random && has_others && !found.value.flag("AllowRepeatEntries");
        let mut bots = found.map(|_| bots);
        if repeats {
            bots = bots.caveat("a bot of the rotation may appear twice in a row here");
        }
        Some(if is_random || is_even {
            bots
        } else {
            bots.caveat("bots of a rotation appear at random by their weight, not in turn")
        })
    }

    /// Reads a bot. Hits on one in the player's team do not count.
    fn bot(&self, name: &str, named_by: &[String], top: &Settings) -> Sourced<Bot> {
        let found = self.find(&BOT, name, named_by);
        let profile = &found.value;
        let body_name = profile.text("CharacterProfile");
        let body = self.body(body_name, &found.sources);
        let key = "InvincibleBots";
        let invincible = top.sourced(top.flag(key) || body.value.flag(key), &[key]);
        let mut character = character(body_name, &body.value, invincible.value);
        let sprints = self.abilities(&found, &body.value, &SPRINT, "abilsprint");
        let sprints = sprints::apply(&sprints, profile, &mut character);
        let abilities = self.abilities(&found, &body.value, &DASH, "abilmov");
        let needs_keys = dashes::needs_keys(&abilities, profile)
            || !character.movement.floats() && boosts::needs_keys(&abilities, profile);
        let patterns = self.patterns(&found, &body.value, &mut character, needs_keys);
        let run = top.number("Timelimit").unwrap_or_default();
        let side = self.only_side(&patterns, &found.sources, run);
        let is_mate = is_mate(top, self, name);
        let teams = ["PlayerTeam", "BotTeams"];
        let teams = top.sourced((), if is_mate { &teams } else { &[] });
        let scores = !is_mate && !profile.flag("DisableScoring");
        let mut bot = Bot {
            patterns,
            character,
            patterns_in_order: !profile.flag("RandomizeDodgeProfiles"),
            pattern_time: profile.range("DodgeProfileMinChangeTime", "DodgeProfileMaxChangeTime"),
            waits: profile.flag("StandStillUntilHurt"),
            keeps_view: profile.flag("NoAiming"),
            blocks: !body.value.flag("DisableCharacterCollision"),
            respawn_delay: body.value.range("MinRespawnDelay", "MaxRespawnDelay"),
            free_radius: free_radius(&body.value),
            free_box: None,
            is_helper: is_mate || (!scores && invincible.value),
            pushes: self.pushes(profile, &body.value),
            boost: None,
            dash: None,
            freeze: None,
            approach: None,
            gun: None,
            blast: 0.0,
            scores,
        };
        let dodges = self.dodges(profile);
        cooldowns::apply(&mut bot, profile, &dodges);
        let guns = self.guns(&found, &body.value);
        let fuse = fuses::read(guns, profile, &bot.character)
            .or_else(|| fuses::drain(&abilities, profile, &bot.character))
            .or_else(|| reactions::fuse(&dodges, &bot.character));
        if let Some(fuse) = &fuse {
            let fuse = &fuse.value;
            bot.character.health = fuse.health;
            bot.character.regeneration = -fuse.health / fuse.life;
            bot.blast = fuse.blast;
        }
        bot.boost = boosts::read(&abilities, profile, &bot, side);
        let drift = drifts::read(&abilities, profile, &mut bot);
        bot.dash = drift.or_else(|| dashes::read(abilities, profile, &bot));
        let heals = !invincible.value && heals(&body.value) && self.shoots(profile, &body.value);
        let caveats = jetpack_caveats(&bot, &body.value).chain(air_jump_caveat(&bot, &body.value));
        let boost = bot.boost.as_ref().map(|it| &it.sources);
        let dash = bot.dash.as_ref().map(|it| &it.sources);
        let fuse_sources = fuse.as_ref().map(|it| &it.sources);
        let converted = [boost, dash, fuse_sources].into_iter().flatten().flatten();
        let converted: Vec<_> = converted.cloned().collect();
        let lost = self.lost_abilities(&bot, [profile, &body.value], &converted);
        let mut bot = found.map(|_| bot).with(&body).with(&invincible);
        if let Some(fuse) = &fuse {
            bot = bot.with(fuse);
        }
        if let Some(sprints) = &sprints {
            bot = bot.with(sprints);
        }
        bot.caveats.retain(|caveat| *caveat != ABILITIES);
        for (ability, reason) in lost {
            bot = bot.with(&ability);
            if let Some(reason) = reason.filter(|it| !bot.caveats.contains(it)) {
                bot = bot.caveat(reason);
            }
        }
        let bot = bot.with(&teams);
        let caveats = caveats.chain(heals.then_some(HEALING));
        caveats.fold(bot, Sourced::caveat)
    }

    /// Reads the settings of the movement profiles of a bot.
    fn dodges(&self, bot: &Settings) -> Vec<Settings<'a>> {
        if bot.flag("NoDodging") {
            return Vec::new();
        }
        let entries = weighted(bot, "DodgeProfileNames", "DodgeProfileWeights").into_iter();
        let profiles = entries.map(|(name, _)| self.find(&DODGE, name, &[]).value);
        profiles.collect()
    }

    /// Tells whether a bot with this character ever shoots one of its weapons.
    fn shoots(&self, bot: &Settings, body: &Settings) -> bool {
        gunfire::read(self, bot, body).is_some()
    }

    /// Reads what a bot shoots, and adds it to the bot.
    fn arm(&self, bot: &mut Sourced<Bot>, name: &str, top: &Settings, has_enemies: bool) {
        let settings = BOT.read(self.section(&BOT, name));
        let body = self.character(settings.text("CharacterProfile"));
        let gun = gunfire::read(self, &settings, &body);
        let foes = gunfire::Foes {
            player: !is_mate(top, self, name),
            bots: has_enemies,
        };
        let costs_points = top.signed("ScoreLossPerDamageTaken") != 0.0;
        gunfire::arm(bot, gun, &self.player(top).value, costs_points, foes);
    }

    /// Reads the melee abilities of a bot with this character that push others.
    fn pushes(&self, bot: &Settings, body: &Settings) -> Vec<Push> {
        let abilities = split_names(body.text("AbilityProfileNames")).into_iter();
        let abilities = abilities.map(|name| split_extension(name, &["abilmelee"]));
        let melee = abilities.filter(|(_, extension)| !extension.is_empty());
        let melee = melee.map(|(name, _)| MELEE.read(self.section(&MELEE, name)));
        melee
            .filter_map(|ability| push(&ability, bot, body))
            .collect()
    }

    /// Reads the abilities of a kind with this extension of a bot with this character that the
    /// scenario has.
    fn abilities(
        &self,
        bot: &Sourced<Settings>,
        body: &Settings,
        kind: &'static Kind,
        extension: &str,
    ) -> Vec<Sourced<Settings<'a>>> {
        let abilities = split_names(body.text("AbilityProfileNames")).into_iter();
        let abilities = abilities.map(|name| split_extension(name, &[extension]));
        let abilities = abilities.filter(|(name, extension)| {
            !extension.is_empty() && self.section(kind, name).is_some()
        });
        let abilities = abilities.map(|(name, _)| self.find(kind, name, &bot.sources));
        abilities.collect()
    }

    /// Returns the abilities of a bot with these settings and this character that are not converted,
    /// each with the reason why it is lost if it is. Those that the scenario lacks or that never do
    /// anything are left out, and so are those that the sources of converted parts name.
    fn lost_abilities(
        &self,
        bot: &Bot,
        [profile, body]: [&Settings; 2],
        converted: &[String],
    ) -> Vec<(Sourced<Settings<'a>>, Option<&'static str>)> {
        let names = split_names(body.text("AbilityProfileNames")).into_iter();
        let lost = names.filter_map(|name| self.lost_ability(name, bot, [profile, body]));
        let lost = lost.filter(|(ability, _)| {
            let mut sources = ability.sources.iter();
            !sources.any(|source| converted.contains(source))
        });
        lost.collect()
    }

    /// Reads an ability of a bot with these settings and this character by the name in its list, if
    /// the scenario has it, it is no sprint, and it can do anything, with the reason why it is lost. A
    /// melee ability of a helper is converted with its pushes.
    fn lost_ability(
        &self,
        name: &str,
        bot: &Bot,
        [profile, body]: [&Settings; 2],
    ) -> Option<(Sourced<Settings<'a>>, Option<&'static str>)> {
        let extensions = ["abilmov", "abilmelee", "abilwep"];
        let (stem, extension) = split_extension(name, &extensions);
        let kind = match extension {
            "abilmov" => &DASH,
            "abilmelee" => &MELEE,
            "abilwep" => &GUN,
            _ => return None,
        };
        self.section(kind, stem)?;
        let ability = self.find(kind, stem, &[]);
        let settings = &ability.value;
        let is_used = dashes::hurts(settings) || dashes::is_used(settings, profile);
        let is_helper = bot.is_helper;
        let pushes = extension == "abilmelee" && push(settings, profile, body).is_some();
        let reason = match extension {
            "abilmov" if !does_something(settings) || !dashes::can_work(settings, bot) => None,
            "abilmov" if bot.dash.is_some() && dashes::is_any_dash(settings, profile) => {
                Some(OTHER_DASH)
            }
            "abilmov" => Some(ABILITIES),
            "abilmelee" if is_helper && pushes => None,
            "abilmelee" => (pushes || settings.signed("HurtboxDamage") > 0.0).then_some(MELEE_HITS),
            _ => {
                let weapon = split_extension(settings.text("WeaponProfile"), &["wep"]).0;
                let weapon = WEAPON.read(self.section(&WEAPON, weapon));
                (!reaches_nobody(&weapon)).then_some(GUN_ABILITIES)
            }
        };
        let is_kept = reason.is_some() || is_helper && pushes;
        (is_used && is_kept).then_some((ability, reason))
    }

    /// Lets the bots of a scenario fly that do so until they die. That depends on their distance from
    /// the player, who must stay in one place.
    pub fn add_flights(&self, scenario: &mut Scenario) {
        let player = scenario.player.as_ref();
        let player = player.map(|player| &player.value.character);
        let Some(player) = player.filter(|player| player.movement.speed == 0.0) else {
            return;
        };
        let map = scenario.geometry.as_ref().map(|map| &map.value);
        for kind in &mut scenario.bots.value.kinds {
            let distance = map.and_then(|map| map.distances(&kind.name));
            let (Some(distance), Some(bot)) = (distance, &kind.profile) else {
                continue;
            };
            let contact = bot.value.character.hitbox.radius + player.hitbox.radius;
            if let Some(flight) = self.flight(&kind.name, &bot.value, [distance.mean(), contact]) {
                kind.profile = kind.profile.take().map(|bot| fly(bot, flight));
            }
        }
    }

    /// Reads the flight of a bot from a distance to the player, whom it touches at another one.
    fn flight(&self, name: &str, bot: &Bot, distances: [f64; 2]) -> Option<Sourced<Journey>> {
        let found = self.find(&BOT, name, &[]);
        let body = self.body(found.value.text("CharacterProfile"), &found.sources);
        let weapons = split_names(body.value.text("WeaponProfileNames"));
        let weapon = weapons.first().filter(|_| found.value.flag("UseWeapons"));
        let means = Means {
            moves: self.abilities(&found, &body.value, &DASH, "abilmov"),
            guns: self.guns(&found, &body.value),
            weapon: weapon.map(|name| self.find(&WEAPON, name, &body.sources)),
        };
        let abilities = split_names(body.value.text("AbilityProfileNames")).len();
        let strikes = self.abilities(&found, &body.value, &MELEE, "abilmelee");
        let is_whole = means.moves.len() + means.guns.len() + strikes.len() == abilities;
        let flight = flights::read(means, &found.value, &bot.character, distances);
        flight.filter(|_| is_whole)
    }

    /// Reads the abilities of a bot with this character that shoot a weapon, each with that weapon.
    fn guns(&self, bot: &Sourced<Settings>, body: &Settings) -> Vec<[Sourced<Settings<'a>>; 2]> {
        let abilities = split_names(body.text("AbilityProfileNames")).into_iter();
        let abilities = abilities.map(|name| split_extension(name, &["abilwep"]));
        let abilities = abilities.filter(|(name, extension)| {
            !extension.is_empty() && self.section(&GUN, name).is_some()
        });
        let abilities = abilities.map(|(name, _)| {
            let ability = self.find(&GUN, name, &bot.sources);
            let name = split_extension(ability.value.text("WeaponProfile"), &["wep"]).0;
            let weapon = self.find(&WEAPON, name, &ability.sources);
            [ability, weapon]
        });
        abilities.collect()
    }

    /// Returns the side to which a bot moves for a whole run, if its only movement pattern always
    /// starts with the same one and keeps it for that long.
    fn only_side(
        &self,
        patterns: &[Sourced<Pattern>],
        named_by: &[String],
        run: f64,
    ) -> Option<Heading> {
        let [pattern] = patterns else {
            return None;
        };
        let pattern = &pattern.value;
        let turns = pattern.forward.is_some() || pattern.distance.is_some();
        let swing = pattern.sideways.filter(|_| !turns)?;
        let profile = self.find(&DODGE, &pattern.name, named_by).value;
        let (side, time) = match profile.text("InitialRightMovementState") {
            "Random" => return None,
            "Left" => (Heading::Left, swing.there),
            _ => (Heading::Right, swing.back),
        };
        (time.min >= run).then_some(side)
    }

    /// Reads the movement patterns of a bot, or none if it neither moves nor crouches, unless
    /// something else needs their directions. One that crouches with all of them always has the speed
    /// for that.
    fn patterns(
        &self,
        bot: &Sourced<Settings>,
        body: &Settings,
        character: &mut Character,
        needs_keys: bool,
    ) -> Vec<Sourced<Pattern>> {
        if bot.value.flag("NoDodging") {
            return Vec::new();
        }
        let entries = weighted(&bot.value, "DodgeProfileNames", "DodgeProfileWeights");
        let changes = entries.len() > 1;
        let patterns = entries.into_iter().map(|(name, weight)| {
            let mut found = self.find(&DODGE, name, &bot.sources);
            reactions::forget_short_ways(&mut found);
            let pattern = pattern(name, weight, &found.value, &character.movement);
            (found, pattern)
        });
        let patterns: Vec<_> = patterns.collect();
        let is_constant = |(found, pattern): &(Sourced<Settings>, Pattern)| {
            crouching::is_constant(&found.value, body, pattern.jumps.is_some())
        };
        if !patterns.is_empty() && patterns.iter().all(is_constant) {
            crouching::slow_down(&mut character.movement, body);
        }
        let patterns = patterns.into_iter().map(|(found, pattern)| {
            let jumps = pattern.jumps.is_some();
            let (crouching, losses) = crouching::read(&found.value, body, character, jumps);
            let pattern = Pattern {
                crouching,
                time: pattern.time.filter(|_| changes),
                reaction: pattern
                    .reaction
                    .filter(|it| changes || it.change != Change::Pattern),
                ..pattern
            };
            let caveats = vertical_caveat(&found.value, body)
                .into_iter()
                .chain(losses);
            let found = found.map(|_| pattern);
            caveats.fold(found, Sourced::caveat)
        });
        let mut patterns: Vec<_> = patterns.collect();
        let mut others = patterns.iter().map(|pattern| &pattern.value);
        let is_still = |it: &Pattern| {
            let has_keys = needs_keys && it.has_direction();
            !has_keys && it.jumps.is_none() && it.upward.is_none() && it.crouching.is_none()
        };
        if character.movement.speed == 0.0 && others.all(is_still) {
            patterns.clear();
        }
        patterns
    }

    /// Reports the sections that the scenario does not have. The writer reports
    /// the others.
    pub fn account_for_all(&self, scenario: &Scenario, report: &mut Report) {
        let used = used_sections(scenario);
        let losses = losses(scenario);
        let mut left_out: Vec<(&str, Vec<String>)> = Vec::new();
        for section in self.sections {
            let shown = show(&section.name, section);
            if used.contains(&shown) {
                continue;
            }
            match left_out.iter_mut().find(|(kind, _)| *kind == section.name) {
                Some((_, all)) => all.push(shown),
                None => left_out.push((&section.name, vec![shown])),
            }
        }
        for (kind, sections) in left_out {
            let count = format!("[{}] {} not used", shorten(kind), sections.len());
            match left_out_reason(kind, &losses) {
                Some(reason) => report.add(&sections, None, &[reason]),
                None => report.add(&[count], None, &["nothing in the new scenario needs them"]),
            }
        }
        report.expect(used.into_iter().collect());
        if !self.sections.is_empty() {
            report.add(&[], None, &[DETAILS]);
        }
    }
}

/// Makes all bots targets if every one is a helper, because then they help nobody.
fn keep_targets(kinds: &mut [BotKind]) {
    let bots = kinds.iter_mut().filter_map(|kind| kind.profile.as_mut());
    let mut bots: Vec<_> = bots.map(|bot| &mut bot.value).collect();
    if bots.iter().all(|bot| bot.is_helper) {
        bots.iter_mut().for_each(|bot| bot.is_helper = false);
    }
}

/// Lists the sections that a scenario comes from.
fn used_sections(scenario: &Scenario) -> BTreeSet<String> {
    let mut sources = scenario.bots.sources.clone();
    if let Some(player) = &scenario.player {
        sources.extend_from_slice(&player.sources);
        for weapon in &player.value.weapons {
            sources.extend_from_slice(&weapon.sources);
        }
    }
    let kinds = scenario.bots.value.kinds.iter();
    for bot in kinds.filter_map(|kind| kind.profile.as_ref()) {
        sources.extend_from_slice(&bot.sources);
        for pattern in &bot.value.patterns {
            sources.extend_from_slice(&pattern.sources);
        }
        if let Some(boost) = &bot.value.boost {
            sources.extend_from_slice(&boost.sources);
        }
        if let Some(dash) = &bot.value.dash {
            sources.extend_from_slice(&dash.sources);
        }
        if let Some(gun) = &bot.value.gun {
            sources.extend_from_slice(&gun.sources);
        }
    }
    let maps = scenario.geometry.iter().map(|map| &map.value);
    let groups = maps.flat_map(|map| &map.spawn_groups);
    for path in groups.filter_map(|group| group.path.as_ref()) {
        sources.extend_from_slice(&path.sources);
    }
    sources.retain(|source| source.starts_with('['));
    sources.into_iter().collect()
}

/// Returns what is lost of the player and the bots of a scenario.
fn losses(scenario: &Scenario) -> Vec<&'static str> {
    let kinds = scenario.bots.value.kinds.iter();
    let bots = kinds.filter_map(|kind| kind.profile.as_ref());
    let bots = bots.flat_map(|bot| &bot.caveats);
    let player = scenario.player.iter().flat_map(|player| &player.caveats);
    player.chain(bots).copied().collect()
}

/// Says why a kind of section is never converted. There is no reason if it is, or if the losses
/// of the scenario show that it does not need such a section.
fn left_out_reason(kind: &str, losses: &[&'static str]) -> Option<&'static str> {
    if [&BOT, &ROTATION, &CHARACTER, &DODGE, &WEAPON]
        .iter()
        .any(|known| known.name == kind)
    {
        return None;
    }
    let reason = match kind {
        "Aim Profile" => return gunfire::loss(losses),
        "Weapon Ability Profile"
        | "Movement Ability Profile"
        | "Melee Ability Profile"
        | "Sprint Ability Profile" => ABILITIES,
        _ => UNKNOWN_SECTION,
    };
    (reason == UNKNOWN_SECTION || losses.contains(&reason)).then_some(reason)
}

/// Tells whether points in or out of the player's view are blocked.
fn blocks_view(player: &Settings) -> bool {
    let keys = ["BlockSpawnDistance", "BlockSpawnFOV"];
    keys.iter().all(|key| player.signed(key) > 0.0)
}

/// Reads the part of the player's view in which no bot appears.
fn clear_view(player: &Settings) -> Option<ClearView> {
    let is_clear = blocks_view(player) && !player.flag("InvertBlockedSpawn");
    is_clear.then(|| ClearView {
        angle: player.signed("BlockSpawnFOV"),
        reach: player.signed("BlockSpawnDistance"),
    })
}

/// Returns the radius around the middle of a body in which no other one like it appears. The game
/// measures from the spawn points, which are farther away from the bodies above them.
fn free_radius(body: &Settings) -> f64 {
    let own = OWN_ROOM * body.number("MainBBRadius").unwrap_or_default();
    let radius = body.signed("BlockedSpawnRadius").max(own);
    let distance = distance_to_body(body);
    (radius.powi(2) - distance.powi(2)).max(0.0).sqrt()
}

/// Reads what the player and the bots have in common.
fn character(name: &str, profile: &Settings, invincible: bool) -> Character {
    Character {
        name: name.to_owned(),
        hitbox: hitbox(profile),
        eye_height: vector(profile.text("CameraOffset")).z + Rise::read(profile).camera(),
        health: profile.number("MaxHealth").unwrap_or_default(),
        regeneration: profile.signed("HealthRegenPerSec"),
        hit_pause: hit_pause(profile),
        invincible,
        knockback: profile.number("DamageKnockbackFactor").unwrap_or_default(),
        movement: movement(profile),
    }
}

/// Tells whether a character gets health back for its hits or kills.
fn heals(profile: &Settings) -> bool {
    let mut keys = ["HealthRegainedonkill", "LifeStealPercent"].into_iter();
    keys.any(|key| !profile.is_default(key))
}

/// Reads how much of its gain of health a character loses by a hit. Without a delay, hits do not
/// touch the gain. With one, the steps start again after it, so half a step is lost on top.
fn hit_pause(profile: &Settings) -> f64 {
    let delay = profile.number("HealthRegenDelay").unwrap_or_default();
    if delay > 0.0 {
        delay + HEALTH_STEP / 2.0
    } else {
        0.0
    }
}

/// Reads the main hitbox. A ball ignores its height.
fn hitbox(profile: &Settings) -> Hitbox {
    let number = |key| profile.number(key).unwrap_or_default();
    let radius = number("MainBBRadius");
    let shape = match profile.text("MainBBType") {
        "Spheroid" => Shape::Sphere,
        "Cuboid" => Shape::Box,
        _ => Shape::Cylinder,
    };
    let given_height = number("MainBBHeight");
    let height = if shape == Shape::Sphere {
        radius * 2.0
    } else {
        given_height
    };
    let head_radius = number("MainBBHeadRadius");
    let gap = profile.signed("MainBBHeadOffset") + (given_height - height) / 2.0;
    Hitbox {
        shape,
        radius,
        height,
        head: profile.flag("MainBBHasHead").then_some(Head {
            radius: head_radius,
            offset: gap + head_radius,
        }),
        only_headshots: profile.flag("HeadshotOnly"),
    }
}

/// Reads how a character moves. One that cannot jump off the ground has no jumps in the air
/// either, and a flying one has all of its acceleration whatever its control in the air is
/// (docs/porting-followup.md, C-002).
pub(crate) fn movement(profile: &Settings) -> Movement {
    let flies = profile.flag("IsFlyer");
    let number = |key| profile.number(key).unwrap_or_default();
    let old_jump = profile.number("JumpVelocity");
    let jump_speed = old_jump.unwrap_or_else(|| number("JumpVelocityMax"));
    let air_jumps = AirJumps {
        count: number("AirJumpCount") as u32,
        speed: number("AirJumpVelocity"),
    };
    let movement = Movement {
        speed: number("MaxSpeed"),
        directions: directions(profile),
        crouch_speed: number("MaxCrouchSpeed"),
        acceleration: number("Acceleration"),
        friction: number("Friction"),
        braking_friction: number("BrakingFrictionFactor"),
        braking_deceleration: number("BrakingDeceleration"),
        air_control: if flies { 1.0 } else { number("AirControl") },
        air_friction: number("AerialFriction"),
        keeps_direction: false,
        gravity: number("Gravity"),
        jump_speed,
        air_jumps: Some(air_jumps).filter(|air| air.count > 0 && jump_speed > 0.0),
        keeps_jumping: profile.flag("CanPogoJump"),
        fall_speed: Some(number("TerminalVelocity")).filter(|speed| *speed > 0.0),
        step_height: number("StepUpHeight"),
        steepest_slope: STEEPEST_SLOPE,
        bounces: profile.flag("BounceOffWalls"),
        flight: flies.then(|| Flight {
            up_speed: number("FlightVelocityUp"),
            down_speed: number("FlightVelocityDown"),
            up_acceleration: number("FlightAccelUp"),
            down_acceleration: number("FlightAccelDown"),
        }),
        jetpack: profile.flag("HasJetpack").then(|| Jetpack {
            acceleration: number("JetpackThrust"),
            speed: number("JetpackMaxZVelocity"),
            air_control: number("JetpackAirControlWithThrust"),
            delay: number("JetpackActivationDelay"),
        }),
    };
    rules::apply(profile, movement)
}

/// Reads how the direction changes the speed and the way of a character. Ahead,
/// nothing does, and on a way back and sideways a third of what is lost on the way
/// back comes again (docs/porting-followup.md, C-008).
fn directions(profile: &Settings) -> Directions {
    let factor = |key| profile.number(key).unwrap_or(1.0);
    let back = factor("BackSpeedMult");
    let part = match factor("ForwardSpeedBias") {
        bias if bias > 0.0 => bias,
        _ => 1.0,
    };
    Directions {
        sideways: factor("StrafeSpeedMult"),
        back,
        back_sideways: back + (1.0 - back) / 3.0,
        ahead_part: part,
        back_part: part,
    }
}

/// Tells whether a movement ability moves a bot or changes its health.
fn does_something(ability: &Settings) -> bool {
    let keys = ["MainVelocity", "UpVelocity", "HealthRestore"];
    keys.iter().any(|key| ability.signed(key) != 0.0)
}

/// Tells whether a weapon hits nobody: what it shoots does not fly, does not explode, and does not
/// reach far enough.
fn reaches_nobody(weapon: &Settings) -> bool {
    let flies = weapon.text("Type").eq_ignore_ascii_case("Projectile");
    let reach = weapon.number("MaxHitscanRange").unwrap_or_default();
    !flies && !weapon.flag("Explosive") && reach < NO_REACH
}

/// Reads the pushes of a melee ability, if it has any. They reach all that touches a ball
/// right in front of the bot (docs/porting-followup.md, C-010).
fn push(ability: &Settings, bot: &Settings, body: &Settings) -> Option<Push> {
    let number = |settings: &Settings, key| settings.number(key).unwrap_or_default();
    let upward = ability.range("FlatKnockbackVerticalMin", "FlatKnockbackVertical");
    let sideways = ability.range("FlatKnockbackHorizontalMin", "FlatKnockbackHorizontal");
    let interval = push_interval(ability, bot);
    let push = Push {
        up: upward.mean() / interval,
        aside: Range::new(sideways.min / interval, sideways.max / interval),
        reach: number(body, "MainBBRadius") + 2.0 * number(ability, "HurtboxRadius"),
    };
    (push.up != 0.0 || push.aside != Range::default()).then_some(push)
}

/// Returns the time between two uses of an ability. A bot uses it at its first try after
/// the other timers have ended.
fn push_interval(ability: &Settings, bot: &Settings) -> f64 {
    let number = |key| ability.number(key).unwrap_or_default();
    let step = bot.number("AbilityUseTimer").unwrap_or_default();
    let step = step.max(SHORTEST_TRY);
    let timers = ["AIReuseTimer", "DelayAfterUse", "AbilityDuration"].map(number);
    let blocked = timers.into_iter().fold(0.0, f64::max);
    let charge = (number("ChargeTimer") / step - ROUNDING).ceil();
    step * tries_after(blocked, step).max(charge)
}

/// Returns which try is the first one after a time that started at a try, with this time between two
/// tries. One at the end of the time comes too early.
pub(crate) fn tries_after(time: f64, step: f64) -> f64 {
    (time / step + ROUNDING).floor() + 1.0
}

/// Reads a movement pattern for a bot that moves in some way. It jumps and uses
/// a jetpack with the same input, and flies up and down with the inputs for
/// jumping and crouching.
fn pattern(name: &str, weight: f64, profile: &Settings, movement: &Movement) -> Pattern {
    let swing = |toggle, keys: [&str; 2], factors: [&str; 2]| {
        let time = profile.range(keys[0], keys[1]);
        let factor = |key| profile.number(key).unwrap_or(1.0);
        profile.flag(toggle).then(|| Swing {
            there: time.times(factor(factors[0])),
            back: time.times(factor(factors[1])),
            pause: Range::default(),
        })
    };
    let sideways = swing(
        "ToggleLeftRight",
        ["MinLRTimeChange", "MaxLRTimeChange"],
        ["LeftStrafeTimeMult", "RightStrafeTimeMult"],
    );
    let [min, max] = ["MinTargetDistance", "MaxTargetDistance"].map(|key| profile.signed(key));
    let distance = Range::new(min, max.max(min));
    let keeps_distance = distance.min > 0.0 || distance.max < FARTHEST;
    let can_jump = movement.jetpack.is_some() || movement.jump_speed > 0.0;
    Pattern {
        name: name.to_owned(),
        weight,
        time: own_time(profile),
        sideways: sideways.map(|swing| Swing {
            pause: profile.range("StrafeSwapMinPause", "StrafeSwapMaxPause"),
            ..swing
        }),
        forward: swing(
            "ToggleForwardBack",
            ["MinFBTimeChange", "MaxFBTimeChange"],
            ["ForwardTimeMult", "BackTimeMult"],
        ),
        upward: movement.flight.and_then(|_| upward(profile)),
        slope: None,
        first: first(profile),
        jumps: jumps(profile).filter(|_| movement.flight.is_none() && can_jump),
        crouching: None,
        distance: keeps_distance.then_some(distance),
        turns: returns(profile, profile.flag("ToggleLeftRight")),
        walls: at_walls(profile),
        reaction: reaction(profile).filter(|_| movement.speed > 0.0),
    }
}

/// Returns how long a bot takes a pattern that has its own time for that. Only its longest time
/// decides whether it does (docs/porting-followup.md, C-013).
fn own_time(profile: &Settings) -> Option<Range> {
    let [min, max] = ["MinProfileChangeTime", "MaxProfileChangeTime"];
    let counts = profile.number(max).is_some_and(|max| max > 0.0);
    counts.then(|| profile.range(min, max))
}

/// Returns when a bot turns around because of a wall. It reacts either to each touch, or to its own low
/// speed.
fn at_walls(profile: &Settings) -> Option<WallTurn> {
    let is_touch = profile.flag("CounterStrafeOnCollision");
    let speed = profile.number("BlockedMovementPercent");
    let speed = speed.filter(|speed| !is_touch && *speed > 0.0);
    (is_touch || speed.is_some()).then(|| WallTurn {
        delay: profile.range("BlockedMovementReactionMin", "BlockedMovementReactionMax"),
        speed,
        gap: 0.0,
        ahead: false,
    })
}

/// Reads how a bot reacts to hits, if it does that more than once and it can show
/// (docs/porting-followup.md, C-014).
fn reaction(profile: &Settings) -> Option<Reaction> {
    let number = |key| profile.number(key).unwrap_or_default();
    let reaction = Reaction {
        change: change_by_hits(profile)?,
        chance: 1.0 - number("DamageReactionChanceToIgnore").min(1.0),
        delay: profile.range("DamageReactionMinimumDelay", "DamageReactionMaximumDelay"),
        cooldown: number("DamageReactionCooldown"),
        damage: number("DamageReactionThreshold"),
        memory: number("DamageReactionResetTimer"),
    };
    (reaction.chance > 0.0 && reaction.cooldown > 0.0).then_some(reaction)
}

/// Reads what hits make a bot do. Only the first of several switches counts, and a change of the
/// profile needs the one for the direction too.
fn change_by_hits(profile: &Settings) -> Option<Change> {
    let switch = |end| profile.flag(&format!("DamageReaction{end}"));
    let strafes = profile.text("TargetStrafeOverride");
    let follows = ["Mimic", "Oppose"]
        .into_iter()
        .any(|name| strafes.eq_ignore_ascii_case(name));
    match (switch("ChangesDirection"), switch("ChangesFB")) {
        (true, _) if follows => Some(Change::Unfollow),
        (true, _) if switch("TriggersProfileChange") => Some(Change::Pattern),
        (true, _) => profile.flag("ToggleLeftRight").then_some(Change::Sideways),
        (false, true) => profile.flag("ToggleForwardBack").then_some(Change::Forward),
        (false, false) => None,
    }
}

/// Returns the first directions of a bot, which a missing setting means too.
fn first(profile: &Settings) -> First {
    let start = |toggle, key, there, back, usual| {
        let half = match profile.text(key) {
            "Random" => return None,
            text if text == there => Half::There,
            text if text == back => Half::Back,
            _ => usual,
        };
        let returns = returns(profile, toggle == "ToggleLeftRight");
        profile.flag(toggle).then_some(Start { half, returns })
    };
    let sideways = "InitialRightMovementState";
    let forward = "InitialForwardMovementState";
    First {
        sideways: start("ToggleLeftRight", sideways, "Left", "Right", Half::Back),
        forward: start("ToggleForwardBack", forward, "Forward", "Back", Half::There),
        upward: None,
    }
}

/// Tells whether a bot takes its first direction to the sides, or ahead and back, again in each life
/// and with each change of its profile.
fn returns(profile: &Settings, sideways: bool) -> bool {
    profile.text(if sideways {
        "InitialLeftRightStrafeResetBehavior"
    } else {
        "InitialForwardBackStrafeResetBehavior"
    }) == "EverySpawn"
}

/// Reads how a bot that does not fly uses its jump key, if it does. If it takes turns with the
/// key for crouching, its chances do not matter (docs/porting-followup.md).
fn jumps(profile: &Settings) -> Option<Jumps> {
    if let Some(Swing { there, pause, .. }) = turns(profile) {
        return Some(Jumps {
            interval: there,
            held: Held::InTurns { pause },
        });
    }
    let chance = profile.number("JumpFrequency")?.min(1.0);
    (chance > 0.0).then(|| Jumps {
        interval: profile.range("MinJumpTime", "MaxJumpTime"),
        held: Held::ByChance(chance),
    })
}

/// Reads the times of a bot that holds its keys for jumping and crouching in turns.
pub(crate) fn turns(profile: &Settings) -> Option<Swing> {
    let time = profile.range("ToggleUpDownMinTime", "ToggleUpDownMaxTime");
    profile.flag("AlterateJumpCrouchInput").then(|| Swing {
        there: time,
        back: time,
        pause: profile.range("UpDownSwapPauseMinTime", "UpDownSwapPauseMaxTime"),
    })
}

/// Says what is lost of how a bot flies up and down, if it flies.
fn vertical_caveat(profile: &Settings, body: &Settings) -> Option<&'static str> {
    let is_used = |key| profile.signed(key) > 0.0;
    let in_turns = profile.flag("AlterateJumpCrouchInput");
    match (is_used("JumpFrequency"), is_used("CrouchInAirFrequency")) {
        _ if in_turns || !body.flag("IsFlyer") => None,
        (true, true) => Some("it flies up and down in turn instead of by chance"),
        (false, false) => None,
        _ => Some("a bot that only flies up or only down stays at its height"),
    }
}

/// Says what is lost if the jumps in the air also turn the movement of a bot.
fn air_jump_caveat(bot: &Bot, body: &Settings) -> Option<&'static str> {
    let mut patterns = bot.patterns.iter();
    let has_jumps = bot.character.movement.air_jumps.is_some()
        && patterns.any(|pattern| pattern.value.jumps.is_some());
    let turns = has_jumps && bot.moves_level() && body.signed("AirJumpExtraControl") != 0.0;
    turns.then_some("its jumps in the air do not turn it to its new direction at once")
}

/// Says what is lost of the jetpack of a bot, if it uses one.
fn jetpack_caveats(bot: &Bot, body: &Settings) -> impl Iterator<Item = &'static str> + use<> {
    let mut patterns = bot.patterns.iter();
    let is_used = bot.character.movement.jetpack.is_some()
        && patterns.any(|pattern| pattern.value.jumps.is_some());
    let number = |key| body.number(key).unwrap_or_default();
    let starts_late = number("JetpackActivationDelay") > FRAME;
    let ends = number("JetpackFullFuelTime") < ENDLESS;
    [
        (starts_late, "its jetpack starts without a delay"),
        (ends, "the fuel of its jetpack never ends"),
    ]
    .into_iter()
    .filter(move |(is_lost, _)| is_used && *is_lost)
    .map(|(_, caveat)| caveat)
}

/// Reads how a flying bot moves up and down, if it does both.
fn upward(profile: &Settings) -> Option<Swing> {
    let inputs = ["JumpFrequency", "CrouchInAirFrequency"];
    let does_both = inputs.iter().all(|key| profile.signed(key) > 0.0);
    let by_chance = does_both.then(|| Swing {
        there: profile.range("MinJumpTime", "MaxJumpTime"),
        back: profile.range("MinCrouchTime", "MaxCrouchTime"),
        pause: Range::default(),
    });
    turns(profile).or(by_chance)
}

/// Reads the recoil of a weapon with this time between its shots. A new shot drops what is left of
/// the last kick.
fn recoil(profile: &Settings, pause: f64) -> Recoil {
    let peak = profile.number("TimeToRecoilPeak").unwrap_or_default();
    let share = if peak > pause { pause / peak } else { 1.0 };
    Recoil {
        up: profile.range("MinRecoilUp", "MaxRecoilUp").times(share),
        sideways: profile
            .range("MinRecoilHoriz", "MaxRecoilHoriz")
            .times(share),
        returns: profile.flag("RecoilAutoReset"),
    }
}

/// Tells whether a weapon shoots projectiles that take time to fly.
fn is_projectile(profile: &Settings) -> bool {
    profile.text("Type").eq_ignore_ascii_case("Projectile")
}

/// Tells whether the projectiles of a weapon vanish before they can hit anybody.
fn vanishes(profile: &Settings) -> bool {
    let time = profile.get("MaxTravelTime").and_then(parse_number);
    let reach = time.map(|time| projectile(profile).speed * time);
    is_projectile(profile) && reach.is_some_and(|reach| reach < NEAREST)
}

/// Tells whether a second weapon hits the same as another one with each of its shots, so that both can become one.
fn shoot_as_one(first: &Settings, second: &Settings) -> bool {
    let pause = |profile: &Settings| profile.number("TimeBetweenShots").unwrap_or_default();
    let is_straight = |key| Growth::read(second.text(key)).last(pause(first), PLAYED_FRAME) == 0.0;
    let are_plain = [first, second].into_iter().all(|profile| {
        !is_projectile(profile)
            && !profile.flag("Explosive")
            && profile.number("ShotsPerClick").unwrap_or(1.0) <= 1.0
            && falloff(profile).is_none()
    });
    let is_ready = pause(second) <= pause(first);
    are_plain && is_ready && ["SpreadSSH", "SpreadMSH"].into_iter().all(is_straight)
}

/// Tells whether the hits of a weapon do the same as those of another one, about as often.
fn do_the_same(first: &Settings, second: &Settings) -> bool {
    let pause = |profile: &Settings| profile.number("TimeBetweenShots").unwrap_or_default();
    let hits = |profile: &Settings| {
        let bullets = profile.number("ShotsPerClick").unwrap_or(1.0).max(1.0);
        (weapon_damage(profile), knockback(profile), bullets)
    };
    let are_plain = [first, second]
        .into_iter()
        .all(|profile| !is_projectile(profile) && !profile.flag("Explosive"));
    let is_as_fast = (pause(second) - pause(first)).abs() <= pause(first) * SAME_PAUSE;
    are_plain && is_as_fast && hits(first) == hits(second)
}

/// Adds the damage and the push of a second weapon to a weapon that shoots at the same time.
fn add_weapon(weapon: &mut Weapon, second: &Settings) {
    let damage = weapon_damage(second);
    weapon.damage.body += damage.body;
    weapon.damage.head += damage.head;
    weapon.knockback = match (weapon.knockback, knockback(second)) {
        (Some(own), Some(other)) => Some(own.and(other)),
        (own, other) => own.or(other),
    };
}

/// Reads the damage of a bullet.
fn weapon_damage(profile: &Settings) -> HitDamage {
    let body = profile.number("DamagePerShot").unwrap_or_default();
    let factor = if profile.flag("HeadshotCapable") {
        profile.number("HeadshotMultiplier").unwrap_or(1.0)
    } else {
        1.0
    };
    HitDamage {
        body,
        head: body * factor,
    }
}

/// Reads how a hit pushes its target. Only a part of that depends on the damage
/// (docs/porting-followup.md, C-009).
fn knockback(profile: &Settings) -> Option<Knockback> {
    let damage = weapon_damage(profile);
    let level = ["FlatKnockbackHorizontalMin", "FlatKnockbackHorizontal"];
    let up = ["FlatKnockbackVerticalMin", "FlatKnockbackVertical"];
    let knockback = Knockback {
        ground: damage.body * profile.signed("KnockbackFactor"),
        air: damage.body * profile.signed("KnockbackFactorAir"),
        head_factor: if damage.body > 0.0 {
            damage.head / damage.body
        } else {
            1.0
        },
        level: profile.range(level[0], level[1]),
        up: profile.range(up[0], up[1]),
    };
    knockback.if_any()
}

/// Reads how a hit slows down its target. It only does that if both factors are below 1.
fn slowdown(profile: &Settings) -> Option<Slowdown> {
    let time = profile.number("TaggingDuration")?;
    let factor = profile.number("TaggingHitFactor")?;
    let least = profile.number("TaggingMaxFactor")?;
    let slows = time > 0.0 && factor < 1.0 && least < 1.0;
    slows.then_some(Slowdown::Gradual {
        factor,
        least,
        time,
    })
}

/// Reads how a weapon loses damage, if that starts within reach.
fn falloff(profile: &Settings) -> Option<Falloff> {
    let number = |key| profile.number(key).unwrap_or_default();
    let falloff = Falloff {
        start: number("DamageFalloffStartDistance"),
        end: number("DamageFalloffStopDistance"),
        damage: profile.number("DamageAtMaxRange")?,
    };
    let matters = falloff.start < OUT_OF_REACH && falloff.damage != number("DamagePerShot");
    matters.then_some(falloff)
}

/// Lists what is lost about the explosions of a weapon. They are always there at walls, and for
/// projectiles that hit a bot only with a switch (docs/porting-followup.md, C-029).
fn explosion_losses(
    section: Option<&Section>,
    is_invincible: bool,
) -> impl Iterator<Item = &'static str> {
    let profile = WEAPON.read(section);
    let number = |key| profile.number(key).unwrap_or_default();
    let [center, edge] = ["DamageAtCenter", "DamageAtEdge"].map(number);
    let explodes = profile.flag("Explosive") && number("Radius") > 0.0;
    let is_projectile = profile.text("Type").eq_ignore_ascii_case("Projectile");
    let hits = profile.flag("ExplodesOnContactWithEnemy");
    let hurts_player = center.max(edge) * number("SelfDamageMultiplier") > 0.0 && !is_invincible;
    let varies = [center, edge] != [number("DamagePerShot"); 2];
    let losses = [
        (
            !is_projectile,
            "its bullets do not explode, because only projectiles do",
        ),
        (is_projectile && !hits, backfire::WALL),
        (is_projectile && hurts_player, backfire::PLAYER),
        (
            is_projectile && hits && varies,
            "explosions do the same damage at any distance",
        ),
    ];
    let losses = losses.into_iter();
    losses.filter_map(move |(is_lost, loss)| (explodes && is_lost).then_some(loss))
}

/// Reads what a weapon shoots.
fn projectile(profile: &Settings) -> Projectile {
    let number = |key| profile.number(key).unwrap_or_default();
    let speeds = ["MuzzleVelocityMin", "MuzzleVelocityMax"];
    let speeds = speeds.map(|key| vector(profile.text(key)).length());
    let trails = ["ParticleProjectileTrail", "ProjectileTrail"].map(|key| profile.text(key));
    Projectile {
        speed: Range::new(speeds[0], speeds[1]).mean(),
        gravity: number("GravityScale"),
        radius: number("ProjectileEnemyHitRadius"),
        explosion_radius: if profile.flag("Explosive") && profile.flag("ExplodesOnContactWithEnemy")
        {
            number("Radius")
        } else {
            0.0
        },
        has_trail: trails
            .into_iter()
            .any(|trail| !["", "None"].contains(&trail)),
    }
}

/// How the angle of a spread changes, in degrees (docs/porting-followup.md, C-003).
#[derive(Default)]
struct Growth {
    /// What each shot adds, after it has used the angle.
    per_shot: f64,
    /// What each second takes away.
    recovery: f64,
    /// Smallest angle. A negative one counts as 0.
    min: f64,
    /// Largest angle. If it is not above 0, the angle is always the smallest one.
    max: f64,
}

impl Growth {
    /// Reads the four numbers. There is no spread if one is missing or not usable.
    fn read(spread: &str) -> Self {
        let numbers = spread.split(',').take(4).map(parse_signed);
        match numbers.collect::<Option<Vec<_>>>().as_deref() {
            Some(&[per_shot, recovery, min, max]) => Self {
                per_shot,
                recovery,
                min,
                max,
            },
            _ => Self::default(),
        }
    }

    /// Returns the angle of the first shot.
    fn first(&self) -> f64 {
        self.min.max(0.0)
    }

    /// Returns the angle after many shots with this time between them. The first frame after a shot
    /// is cut off at the largest angle, so the recovery does not count in it.
    fn last(&self, pause: f64, frame: f64) -> f64 {
        let lost = self.recovery * (pause - frame).max(0.0);
        if self.max > 0.0 && self.per_shot > self.recovery * pause {
            (self.max - lost).min(self.max).max(self.first())
        } else {
            self.first()
        }
    }
}

