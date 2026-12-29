//! Writes the bots with everything that they need.

use crate::KOVAAKS;
use crate::body::write as bodies;
use crate::body::write::Role;
use crate::crouch::write as crouching;
use crate::distance;
use crate::distance::walls::Walled;
use crate::file::header::Header;
use crate::file::recordings::Recording;
use crate::file::sections::{Pair, Sections, show};
use crate::file::templates::{AIM, BOT, CHARACTER};
use crate::file::text::format_number;
use crate::movement::changes;
use crate::movement::directions::{
    TURNS, both_parts, forward_part, part_reason, parts_in_use, turns_in_air,
};
use crate::movement::pieces::cut;
use crate::movement::rules::stop_reason;
use crate::movement::write as movements;
use crate::movement::write::Dodges;
use crate::path::aiming::Aim;
use crate::path::write::{follow, of_bot};
use crate::session::write::bot_lives;
use crate::spawn::{groups, respawns, write as slots};
use crate::weapon::write as weapons;
use crate::write::abilities;
use crate::write::map::Body;
use crate::write::plain::{NAME_ONLY, bot};
use crate::write::rooms::{jumping, walled};
use crate::zone::write::Frame;
use contracts::Effort;
use contracts::report::Report;
use contracts::scenario::Scenario;
use contracts::scenario::profiles::{Bot, Character, Player, Range};
use contracts::trainer::Search;

/// Name of the profile for how bots aim, which all bots share.
const AIMING: &str = "Default";

/// Reason for a bot without a head that only takes headshots in the source.
const NO_HEAD: &str = "only hits on the head count in the source, but this bot has none, so all \
                       hits count";

/// The bots of a new scenario.
pub(crate) struct NewBots {
    /// Name of each kind of bots.
    pub(crate) names: Vec<String>,
    /// What the map must know about each kind.
    pub(crate) bodies: Vec<Body>,
    /// Whether nothing takes health away from any bot.
    pub(crate) invincible: bool,
}

/// Tells whether a bot can repeat its recorded movement. One that follows a path does not.
pub(crate) fn can_record(scenario: &Scenario) -> bool {
    let mut kinds = scenario.bots.value.kinds.iter();
    kinds.any(|kind| of_bot(scenario, &kind.name).is_none() && cut(&bot(kind).value).is_some())
}

/// Writes the bots, what is in each slot, and the settings for each slot. Recorded movement is added to the
/// recordings if there may be some.
pub(crate) fn write(
    header: &mut Header,
    scenario: &Scenario,
    player: &Player,
    sections: &mut Sections,
    effort: Effort,
    recordings: Option<&mut Vec<Recording>>,
) -> NewBots {
    let new = profiles(
        scenario,
        player,
        sections,
        effort,
        recordings,
        header.report,
    );
    let bots = &scenario.bots;
    let mut slots = slots::fill(&bots.value, &new.names, sections);
    if bots.value.kinds.iter().any(|kind| kind.profile.is_none()) {
        slots.reasons.push(NAME_ONLY);
    }
    let count = slots.added.len();
    header.convert(bots, "AddedBots", slots.added.join(";"), &slots.reasons);
    header.set("BotCharacters", slots.all.join(";"));
    header.set("BotTeams", vec!["2"; count].join(";"));
    header.set("InvincibleBots", new.invincible.to_string());
    bot_lives(header, &scenario.bot_lives, count);
    new
}

/// Returns the searches for the distances that all bots keep.
pub(crate) fn searches(scenario: &Scenario, effort: Effort) -> Vec<Search> {
    let kinds = scenario.bots.value.kinds.iter().zip(jumping(scenario));
    let bots = kinds.filter_map(|(kind, jumping)| Some((kind.profile.as_ref()?, jumping)));
    let searches = bots.flat_map(|(bot, jumping)| {
        let part = forward_part(&parts_in_use(&bot.value));
        distance::write::searches(&bot.value, jumping, part, effort)
    });
    let walled = walled(scenario, effort).into_iter().flatten().flatten();
    searches.chain(walled.map(Walled::search)).collect()
}

/// Writes all bots with their movement, which is only recorded if there may be recordings.
pub(crate) fn profiles(
    scenario: &Scenario,
    player: &Player,
    sections: &mut Sections,
    effort: Effort,
    mut recordings: Option<&mut Vec<Recording>>,
    report: &mut Report,
) -> NewBots {
    sections.add(&AIM, AIMING, Vec::new());
    let kinds = &scenario.bots.value.kinds;
    let mut bots = kinds.iter().map(bot);
    let invincible = bots.all(|bot| bot.value.character.invincible);
    let mut new = NewBots {
        names: Vec::new(),
        bodies: Vec::new(),
        invincible,
    };
    let mut walled = walled(scenario, effort).into_iter();
    for (kind, jumping) in kinds.iter().zip(jumping(scenario)) {
        let mut bot = bot(kind);
        let path = of_bot(scenario, &kind.name);
        if let Some(path) = path {
            follow(&mut bot.value, path, &kind.name);
        }
        let walled = walled.next().filter(|_| path.is_none());
        let walled = walled.unwrap_or_default();
        let own_parts = parts_in_use(&bot.value);
        let part = forward_part(&own_parts);
        let is_adapted = distance::write::fit(&mut bot.value, walled, jumping, part, effort);
        let mut reasons = Vec::new();
        crouching::fit(&mut bot.value, &mut reasons);
        let only_headshots = ignores_body_hits(scenario, player, &bot.value);
        let has_head = bot.value.character.hitbox.head.is_some();
        if only_headshots && !has_head {
            reasons.push(NO_HEAD);
        }
        reasons.extend(turns_in_air(&bot.value).then_some(TURNS));
        reasons.extend(changes::fit(&mut bot.value));
        let mut parts = if is_adapted {
            own_parts
        } else {
            parts_in_use(&bot.value)
        };
        reasons.extend(part_reason(&parts));
        reasons.extend(stop_reason(&bot.value.character.movement));
        if parts.is_empty() {
            parts = both_parts(bot.value.character.movement.directions);
        }
        let role = Role {
            weapons: &[],
            respawn_delay: bot.value.respawn_delay,
            free_radius: bot.value.free_radius,
            clear_view: None,
            only_headshots: only_headshots && has_head,
            can_crouch: false,
            invincible: bot.value.character.invincible && !invincible,
        };
        let character = &bot.value.character;
        let movement = movements::character(&character.movement, forward_part(&parts));
        let mut pairs = bodies::character(character, &role, movement);
        pairs.extend(crouching::character(&bot.value, &mut reasons));
        pairs.push(("DisableCharacterCollision", (!bot.value.blocks).to_string()));
        let abilities = abilities::write(&bot.value, &kind.name, sections, report);
        pairs.extend(abilities.character);
        let follows = path.is_some();
        if follows && character.movement.flight.is_some() {
            pairs.push(("FlightObeysPitch", true.to_string()));
        }
        let character = sections.add(&CHARACTER, &kind.name, pairs);
        let recordings = recordings.as_deref_mut();
        let dodges = movements::write(&bot.value, follows, sections, recordings, report);
        let mut pairs = settings(&bot.value, &character, &dodges);
        pairs.extend(abilities.bot);
        pairs.extend(groups::record(
            scenario.bots.value.together,
            bot.value.group,
        ));
        let name = sections.add(&BOT, &kind.name, pairs);
        let target = format!("{}, {}", show(&BOT, &name), show(&CHARACTER, &character));
        report.add_value(&bot, Some(target), &reasons);
        new.names.push(name);
        new.bodies.push(Body {
            bot: kind.name.clone(),
            character,
            frame: Frame::of(&bot.value.character),
            aim: Aim::of(&bot.value.character.hitbox),
        });
    }
    new
}

/// Returns the settings of a bot that differ from the template. The time of a single pattern never ends, because the bot would
/// begin the time of its way anew then.
fn settings(bot: &Bot, character: &str, dodges: &Dodges) -> Vec<Pair> {
    let weights = dodges.weights.iter().copied().map(format_number);
    let mut pairs = vec![
        ("CharacterProfile", character.to_owned()),
        ("DodgeProfileNames", dodges.names.join(";")),
        ("DodgeProfileWeights", weights.collect::<Vec<_>>().join(";")),
        ("RandomizeDodgeProfiles", (!dodges.in_order).to_string()),
        ("NoDodging", dodges.names.is_empty().to_string()),
        ("StandStillUntilHurt", bot.waits.to_string()),
        ("NoAiming", bot.keeps_view.to_string()),
        ("DisableScoring", (!bot.scores).to_string()),
        respawns::write(bot.respawn_delay),
    ];
    let time = match dodges.names.len() {
        0 | 1 => Range::new(KOVAAKS.write_bots.endless, KOVAAKS.write_bots.endless),
        _ => bot.pattern_time,
    };
    pairs.extend([
        ("DodgeProfileMinChangeTime", format_number(time.min)),
        ("DodgeProfileMaxChangeTime", format_number(time.max)),
    ]);
    pairs
}

/// Tells whether hits on the body of a bot do nothing in the source.
pub(crate) fn ignores_body_hits(scenario: &Scenario, player: &Player, bot: &Bot) -> bool {
    let mut weapons = player.weapons.iter();
    let hits_only_heads = weapons
        .next()
        .is_some_and(|weapon| weapons::hits_only_heads(&weapon.value));
    hits_only_heads || scenario.points.only_headshots.value || bot.character.hitbox.only_headshots
}

/// Returns the bodies of all bots.
pub(crate) fn characters(scenario: &Scenario) -> Vec<Character> {
    let kinds = scenario.bots.value.kinds.iter();
    kinds.map(|kind| bot(kind).value.character).collect()
}
