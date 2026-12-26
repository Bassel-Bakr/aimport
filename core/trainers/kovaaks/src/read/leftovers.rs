//! Reports the sections of a file that the new scenario does not have.

use std::collections::BTreeSet;

use crate::file::kinds::{
    ABILITIES, BOT, CHARACTER, DETAILS, DODGE, ROTATION, UNCONVERTED, WEAPON,
};
use crate::file::profiles::{Profiles, show};
use crate::weapon::gunfire;
use contracts::report::Report;
use contracts::scenario::Scenario;
use support::settings::shorten;

/// Reason for a section of a kind that no known file has.
const UNKNOWN_SECTION: &str = "this section is not known";

/// Reports the sections that the scenario does not have. The writer reports
/// the others.
pub(crate) fn report(profiles: &Profiles, scenario: &Scenario, report: &mut Report) {
    let used = used_sections(scenario);
    let losses = losses(scenario);
    let mut left_out: Vec<(&str, Vec<String>)> = Vec::new();
    for section in profiles.sections {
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
    if !profiles.sections.is_empty() {
        report.add(&[DETAILS.to_owned()], None, &[UNCONVERTED]);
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
