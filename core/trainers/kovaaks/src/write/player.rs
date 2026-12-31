//! Writes the player with the weapons.

use crate::body::write as bodies;
use crate::body::write::Role;
use crate::crouch::write as crouching;
use crate::file::header::Header;
use crate::file::recordings::Recording;
use crate::file::sections::{Sections, show};
use crate::file::templates::CHARACTER;
use crate::movement::directions::{both_parts, forward_part, part_reason};
use crate::movement::rules::stop_reason;
use crate::movement::write as movements;
use crate::session::misses::HURT;
use crate::spawn::rests;
use crate::weapon::write as weapons;
use crate::write::bots::ignores_body_hits;
use crate::write::plain::{NAME_ONLY, bot};
use contracts::report::Report;
use contracts::scenario::profiles::{Player, Range};
use contracts::scenario::{Scenario, Sourced};

/// Writes the player with the weapons.
pub(crate) fn write(
    header: &mut Header,
    scenario: &Scenario,
    player: &Sourced<Player>,
    sections: &mut Sections,
    recordings: &mut Vec<Recording>,
) {
    let name = character(scenario, player, sections, recordings, header.report);
    let reasons: &[_] = if scenario.player.is_some() {
        &[]
    } else {
        &[NAME_ONLY]
    };
    header.set("PlayerCharacters", name.clone());
    header.convert(&scenario.character, "PlayerProfile", name, reasons);
}

/// Writes the character of the player and the weapons, and returns the name of the character.
pub(crate) fn character(
    scenario: &Scenario,
    player: &Sourced<Player>,
    sections: &mut Sections,
    recordings: &mut Vec<Recording>,
    report: &mut Report,
) -> String {
    let kinds = scenario.bots.value.kinds.iter();
    let bots: Vec<_> = kinds.map(|kind| bot(kind).value).collect();
    let mut targets = bots.iter();
    let needs_heads = targets.any(|bot| ignores_body_hits(scenario, &player.value, bot));
    let weapons = &player.value.weapons;
    let ends_at_miss = scenario.miss_limit.value.is_some();
    let weapons = weapons::write(weapons, &bots, needs_heads, ends_at_miss, sections, report);
    let character = &player.value.character;
    let parts = both_parts(character.movement.directions);
    let role = Role {
        weapons: &weapons,
        respawn_delay: Range::default(),
        free_radius: 0.0,
        clear_view: player.value.clear_view,
        only_headshots: character.hitbox.only_headshots,
        can_crouch: character.movement.crouch_speed > 0.0,
        invincible: character.invincible && !ends_at_miss,
    };
    let mut reasons = Vec::from_iter(part_reason(&parts));
    let mut own = character.movement.clone();
    if rests::hangs(scenario, character) {
        own.step_height = 0.0;
        reasons.extend((own.speed > 0.0).then_some(rests::HANGS));
    }
    let mut movement = movements::character(&own, forward_part(&parts));
    if role.can_crouch {
        movement.extend(crouching::player(&character.movement.crouch, &mut reasons));
    }
    if let Some(possession) = &player.value.possession {
        movement.extend(movements::possess(possession, recordings, report));
    }
    let pairs = bodies::character(character, &role, movement);
    let name = sections.add(&CHARACTER, &scenario.character.value, pairs);
    let is_hurt = ends_at_miss && character.invincible;
    reasons.extend(stop_reason(&character.movement));
    reasons.extend(is_hurt.then_some(HURT));
    report.add_value(player, Some(show(&CHARACTER, &name)), &reasons);
    name
}
