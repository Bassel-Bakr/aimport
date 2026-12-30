//! Reads how a bot uses the abilities of its character, for a scenario that is played (docs/porting-followup.md, C-031, C-047).

use super::plain;
use crate::KOVAAKS;
use crate::file::kinds::{DASH, GUN, Kind, MELEE, RECALL, SPRINT};
use crate::file::names::split_extension;
use crate::file::profiles::Profiles;
use constants::Numbers;
use contracts::scenario::profiles::Range;
use simulation::zones::skills::{
    Dash, Deed, Recall, Shoot, Skills, Sprint, Strike, Using, Wishing,
};
use support::settings::Settings;

/// The rules by which bots decide when they try their abilities (docs/logic.md).
static WISHES: Numbers<Wishing> = Numbers::new("kovaaks/wishes");

/// The rules by which they use each of them (docs/logic.md).
static ABILITIES: Numbers<Using> = Numbers::new("kovaaks/abilities");

/// The setting of a character with the names of its abilities.
const NAMES: &str = "AbilityProfileNames";

/// Reads the rules.
pub(crate) fn load() {
    WISHES.load();
    ABILITIES.load();
}

/// The settings of an ability or of a bot with their names in the rules.
type Named = Vec<(&'static str, f64)>;

/// Returns how a character uses its abilities in a game with frames of some seconds, which a bot with this profile leads or a player. The game fills the list of a character with
/// those that do nothing (0x141053330), and leaves out what the scenario does not have.
pub(crate) fn skills_of(
    profiles: &Profiles,
    bot: Option<&Settings>,
    body: &Settings,
    beat: f64,
) -> Skills {
    let names = body.text(NAMES).split(';');
    let abilities = names.filter_map(|name| {
        if name.is_empty() {
            Some((Deed::Nothing, empty()))
        } else {
            ability(profiles, name)
        }
    });
    let mut abilities: Vec<_> = abilities.collect();
    number_guns(&mut abilities);
    if bot.is_none() {
        abilities
            .iter_mut()
            .for_each(|(_, settings)| ignore_hits(settings));
    }
    let count = abilities.len().max(KOVAAKS.play.abilities);
    abilities.resize_with(count, || (Deed::Nothing, empty()));
    let rules = (&*WISHES, &*ABILITIES);
    let tries = bot.map_or_else(Vec::new, |bot| tries(bot, body));
    Skills::new(rules, &tries, abilities.into_iter(), beat)
}

/// Lets hits do nothing to an ability of a player. Only the controller of a bot tells abilities about them (0x14106bbf0 and 0x14102cc10).
fn ignore_hits(settings: &mut Named) {
    let counts = settings
        .iter_mut()
        .filter(|(name, _)| *name == "hit.counts");
    counts.for_each(|(_, value)| *value = 0.0);
}

/// Gives each ability that shoots the number of its weapon, in the order of the list.
fn number_guns(abilities: &mut [(Deed, Named)]) {
    let shoots = abilities.iter_mut().filter_map(|(deed, _)| match deed {
        Deed::Shoot(shoot) => Some(shoot),
        _ => None,
    });
    for (arm, shoot) in shoots.enumerate() {
        shoot.arm = arm;
    }
}

/// Returns the names of the weapons that the abilities of a character shoot, in the order of their numbers.
pub(crate) fn guns(profiles: &Profiles, body: &Settings) -> Vec<String> {
    let names = body.text(NAMES).split(';');
    let guns = names.filter_map(|name| {
        let (stem, extension) = split_extension(name, &["abilwep"]);
        let gun = (!extension.is_empty())
            .then(|| plain::find(profiles, &GUN, stem))
            .flatten()?;
        Some(gun.text("WeaponProfile").to_owned())
    });
    guns.collect()
}

/// Returns the settings of an ability that does nothing. They are those of a new movement ability, but it never has a charge
/// (0x1410540a0).
fn empty() -> Named {
    let mut settings = settings(&DASH.plain(None), Deed::Nothing);
    let charges = settings
        .iter_mut()
        .filter(|(name, _)| ["charge.most", "charge.first"].contains(name));
    charges.for_each(|(_, value)| *value = 0.0);
    settings
}

/// Returns 1 if something is so, and else 0.
fn is(value: bool) -> f64 {
    f64::from(u8::from(value))
}

/// Reads when a bot tries its abilities. Without these, which a player does not have, nobody ever tries them.
fn tries(bot: &Settings, body: &Settings) -> Named {
    let wish = bot.range("UseAbilityFreqMinTime", "UseAbilityFreqMaxTime");
    vec![
        ("block.time", body.signed("BlockAbilityOnStartDuration")),
        ("try.time", bot.signed("AbilityUseTimer")),
        ("wish.chance", bot.signed("UseAbilityFrequency")),
        ("wish.min", wish.min),
        ("wish.max", wish.max),
    ]
}

/// How the names of some abilities end, the kind of their sections, and what reads them.
type Reader = (&'static str, &'static Kind, fn(&Settings) -> Deed);

/// Reads an ability by its name in the list of a character, if the scenario has it.
fn ability(profiles: &Profiles, name: &str) -> Option<(Deed, Named)> {
    let kinds: [Reader; 5] = [
        ("abilmov", &DASH, dash),
        ("abilsprint", &SPRINT, sprint),
        ("abilmelee", &MELEE, strike),
        ("abilwep", &GUN, shoot),
        ("abilrecall", &RECALL, recall),
    ];
    let extensions = kinds.map(|(extension, ..)| extension);
    let (stem, extension) = split_extension(name, &extensions);
    let mut kinds = kinds.into_iter();
    let (_, kind, deed) = kinds.find(|(other, ..)| other.eq_ignore_ascii_case(extension))?;
    let ability = plain::find(profiles, kind, stem)?;
    let deed = deed(&ability);
    Some((deed, settings(&ability, deed)))
}

/// Reads when a bot uses an ability.
fn settings(ability: &Settings, deed: Deed) -> Named {
    let number = |key| ability.signed(key);
    let percent = |key| number(key) * KOVAAKS.play.percent;
    let flag = |key| is(ability.flag(key));
    let [least, most] = KOVAAKS.common_ability.usual_delay;
    let delay = |key, usual| ability.number(key).unwrap_or(usual);
    let delay = Range {
        min: delay("AIDamageReactionMinDelay", least),
        max: delay("AIDamageReactionMaxDelay", most),
    };
    vec![
        ("charge.most", number("MaxCharges")),
        ("charge.first", number("ChargesOnSpawn")),
        ("charge.time", number("ChargeTimer")),
        ("charge.back", number("ChargesRefundedOnKill")),
        ("use.gap", number("DelayAfterUse")),
        ("time", duration(ability, deed)),
        (
            "ends_by_frames",
            is(matches!(deed, Deed::Dash(_) | Deed::Recall(_))),
        ),
        ("goes_back", is(matches!(deed, Deed::Recall(_)))),
        (
            "is_push",
            is(matches!(deed, Deed::Dash(dash) if dash.time == 0.0)),
        ),
        ("is_automatic", flag("FullyAuto")),
        ("in_combat", flag("AIUseInCombat")),
        ("out_of_combat", flag("AIUseOutOfCombat")),
        ("on_ground", flag("AIUseOnGround")),
        ("in_air", flag("AIUseInAir")),
        ("try.gap", number("AIReuseTimer")),
        ("own.min", percent("AIMinSelfHealth")),
        ("own.max", percent("AIMaxSelfHealth")),
        ("target.min", percent("AIMinTargHealth")),
        ("target.max", percent("AIMaxTargHealth")),
        ("away.min", number("AIMinTargDist")),
        ("away.max", number("AIMaxTargDist")),
        ("angle.most", number("AIMaxTargFOV")),
        ("hit.counts", flag("AIDamageReaction")),
        ("hit.ignored", number("AIDamageReactionIgnoreChance")),
        ("hit.delay.min", delay.min),
        ("hit.delay.max", delay.max),
        ("hit.least", number("AIDamageReactionThreshold")),
        ("hit.memory", number("AIDamageReactionResetTimer")),
    ]
}

/// Returns how long an ability lasts. One that shoots only pulls the trigger for a moment.
fn duration(ability: &Settings, deed: Deed) -> f64 {
    if matches!(deed, Deed::Shoot(_)) {
        0.0
    } else {
        ability.signed("AbilityDuration")
    }
}

/// Reads what a movement ability does.
fn dash(ability: &Settings) -> Deed {
    let number = |key| ability.signed(key);
    let factor = number("CancelDashVelocityFactor");
    let stops = ability.flag("CancelDashOnGreaterThan45Collisions");
    Deed::Dash(Dash {
        time: number("AbilityDuration"),
        speed: number("MainVelocity"),
        up: number("UpVelocity"),
        follows_keys: ability.flag("MainVelocitySetToMovementKeys"),
        climbs: ability.flag("MainVelocityCanGoVertical"),
        keeps_way: ability.flag("LockDirectionForDuration"),
        is_weightless: ability.flag("NegateGravityForDuration"),
        left: number("EndVelocityFactor"),
        stopped: stops.then_some(factor),
        keeps_view: ability.flag("AbilityBlocksTurning"),
        keeps_keys: ability.flag("AbilityBlocksMovement"),
        health: number("HealthRestore"),
        strike: ability.flag("Hurtbox").then(|| hurtbox(ability)),
        stops_attacks: ability.flag("AbilityBlocksAttack"),
        yields: ability.flag("AttackCancelsAbility"),
        reloads: ability.flag("AbilityReloadsWeapon"),
    })
}

/// Reads what a sprint does.
fn sprint(ability: &Settings) -> Deed {
    let ways = [
        "45DegreeSprint",
        "90DegreeSprint",
        "135DegreeSprint",
        "180DegreeSprint",
    ];
    Deed::Sprint(Sprint {
        factor: ability.signed("SpeedModifier"),
        ways: ways.map(|way| ability.flag(way)),
        ends_by_keys: ability.flag("TapToSprint"),
        leads_ahead: ability.flag("Block45DegreesWhenSprinting"),
        stops_attacks: ability.flag("BlockAttackWhileSprinting"),
        yields: ability.flag("AbilityBlockedWhenAttacking"),
        time: ability.signed("AbilityDuration"),
    })
}

/// Reads what a melee ability does.
fn strike(ability: &Settings) -> Deed {
    let number = |key| ability.signed(key);
    let level = ["FlatKnockbackHorizontalMin", "FlatKnockbackHorizontal"];
    let up = ["FlatKnockbackVerticalMin", "FlatKnockbackVertical"];
    Deed::Strike(Strike {
        flat: [level, up].map(|ends| ends.map(number)),
        pause: number("BlockAttackTimer"),
        waits: ability.flag("AbilityBlockedWhenAttacking"),
        ..hurtbox(ability)
    })
}

/// Reads what an ability does that shoots. The number of its weapon comes later.
fn shoot(ability: &Settings) -> Deed {
    Deed::Shoot(Shoot {
        arm: 0,
        rounds: ability.signed("AmmoPerShot") as i64,
        pause: ability.signed("BlockAttackTimer"),
        waits: ability.flag("AbilityBlockedWhenAttacking"),
    })
}

/// Reads what an ability does that takes a character back (0x14103f8b0).
fn recall(ability: &Settings) -> Deed {
    let places = ability.signed("RecallTimer") * KOVAAKS.play.places;
    Deed::Recall(Recall {
        time: ability.signed("AbilityDuration"),
        pause: ability.signed("BlockAttackTimer"),
        places: places.ceil() as usize,
        beat: 1.0 / KOVAAKS.play.places,
        fills: ability.flag("RefillAmmo"),
    })
}

/// Reads how an ability hits others.
fn hurtbox(ability: &Settings) -> Strike {
    let number = |key| ability.signed(key);
    Strike {
        reach: number("HurtboxRadius"),
        damage: number("HurtboxDamage"),
        push: [
            number("HurtboxGroundKnockbackFactor"),
            number("HurtboxAirKnockbackFactor"),
        ],
        flat: [[0.0; 2]; 2],
        time: number("AbilityDuration"),
        pause: 0.0,
        waits: false,
    }
}

#[cfg(test)]
mod tests;
