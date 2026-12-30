//! Reads a scenario so that the player of the other game fits into its rooms (docs/porting-followup.md, C-117).
//!
//! A game can have a single size for all players. If the rooms of a scenario are lower than that because its player is smaller, everything in it grows until the eyes are as high as those of the new player. All angles and times stay, so it looks and plays as before.

#[cfg(test)]
mod tests;

use crate::numbers::CONVERT;
use crate::rebounds::Played;
use crate::touches;
use contracts::choices::{Choice, Choices};
use contracts::report::{Chapter, Note, Report};
use contracts::scenario::Scenario;
use contracts::trainer::{Figure, Trainer};
use physics::obstacles::Obstacles;
use std::borrow::Cow;
use std::error::Error;

/// A scenario that has been read, with its report and the file that has it.
pub(crate) type Fitted<'a> = (Scenario, Report, Cow<'a, [u8]>);

/// Reads a scenario for another game. The file is another one than before if settings for all bots together had to become their own ones, or if everything in it had to grow.
pub(crate) fn read<'a>(
    source: &Played<'a>,
    target: &dyn Trainer,
    choices: Choices,
) -> Result<Fitted<'a>, Box<dyn Error>> {
    let Some((file, factors)) = source.game.settled(source.file) else {
        return enlarge(source, target, choices);
    };
    let settled = Played {
        file: &file,
        ..*source
    };
    let (scenario, mut report, file) = enlarge(&settled, target, choices)?;
    report.note(settling(factors));
    Ok((scenario, report, Cow::Owned(file.into_owned())))
}

/// Reads a scenario whose bots only have settings of their own.
fn enlarge<'a>(
    source: &Played<'a>,
    target: &dyn Trainer,
    choices: Choices,
) -> Result<Fitted<'a>, Box<dyn Error>> {
    let Played {
        game,
        file,
        name,
        find_file,
    } = *source;
    let (scenario, report) = game.read(file, name, find_file)?;
    let contact = |scenario: &Scenario| {
        let contact = touches::contact(scenario);
        contact.filter(|_| choices.has(Choice::Touch))
    };
    let body = target.body();
    let factor = body.and_then(|body| factor(&scenario, contact(&scenario), body));
    let larger = factor.and_then(|factor| Some((game.enlarged(file, factor)?, factor)));
    let Some((larger, factor)) = larger else {
        return Ok((scenario, report, Cow::Borrowed(file)));
    };
    let (scenario, mut report) = game.read(&larger, name, find_file)?;
    report.note(note(factor, contact(&scenario).is_some()));
    Ok((scenario, report, Cow::Owned(larger)))
}

/// Returns how much larger everything has to be for a player with another body, if that has no room where the player begins, and if the player can walk. If the player only touches bots, both bodies have to be equally wide, and something has to be able to touch the new one where a bot of the source does.
fn factor(scenario: &Scenario, contact: Option<f64>, body: Figure) -> Option<f64> {
    if let Some(contact) = contact {
        let player = scenario.player.as_ref()?;
        let own = player.value.character.hitbox.radius;
        let least = body.radius + CONVERT.touches.thinnest;
        return Some((body.radius / own).max(least / contact));
    }
    let character = &scenario.player.as_ref()?.value.character;
    let map = &scenario.geometry.as_ref()?.value;
    let half = character.hitbox.height / 2.0;
    let movement = &character.movement;
    if movement.speed <= 0.0 || movement.gravity <= 0.0 || movement.flight.is_some() {
        return None;
    }
    let start = map.player_spawns.first()?.position;
    let column = Obstacles::of(map).column(start.x, start.y);
    let floor = column.iter().map(|solid| solid.max);
    let floor = floor
        .filter(|top| *top <= start.z)
        .fold(f64::NEG_INFINITY, f64::max);
    let ceiling = column.iter().map(|solid| solid.min);
    let ceiling = ceiling
        .filter(|low| *low > start.z)
        .fold(f64::INFINITY, f64::min);
    let eyes = body.eyes / (half + character.eye_height);
    let factor = eyes.max(body.height / character.hitbox.height);
    let fits = factor > 1.0 && factor <= CONVERT.fitting.most;
    (ceiling - floor < body.height && fits).then_some(factor)
}

/// Tells somebody who goes on with the new scenario why its bots have other numbers than before.
fn settling([size, pace]: [f64; 2]) -> Note {
    let changes = [
        (size, "large", "their bodies"),
        (pace, "fast", "their times, speeds and accelerations"),
    ];
    let changes = changes.into_iter().filter(|(factor, ..)| *factor != 1.0);
    let (titles, after): (Vec<_>, Vec<_>) = changes
        .map(|(factor, how, what)| {
            let title = format!("{factor} times as {how}");
            (
                title,
                format!("Each bot has the factor {factor} in {what}."),
            )
        })
        .unzip();
    Note {
        key: "settled",
        chapter: Chapter::Bots,
        title: format!("All bots are {}", titles.join(" and ")),
        summary: "A setting of the scenario did that for all bots together. Now each bot has it in its own settings, so it looks and plays as before."
            .to_owned(),
        before: vec!["The new game has no such setting.".to_owned()],
        after,
        differences: vec!["The rest of this report shows the numbers with these factors.".to_owned()],
        changes: vec!["If you change a bot, multiply the original number in the same way.".to_owned()],
    }
}

/// Tells somebody who goes on with the new scenario why everything in it is larger.
fn note(factor: f64, is_for_touches: bool) -> Note {
    let [summary, before] = if is_for_touches {
        [
            "You touch bots where you did before, so the whole scenario got another size, with all speeds. It plays as before.",
            "The player has another width than in the new game.",
        ]
    } else {
        [
            "The rooms are too low for the player of the new game, so the whole scenario grew, with all speeds. It looks and plays as before.",
            "The player is smaller than in the new game, and the rooms are made for that.",
        ]
    };
    Note {
        key: "larger",
        chapter: Chapter::Map,
        title: format!("Everything is {factor:.2} times as large"),
        summary: summary.to_owned(),
        before: vec![before.to_owned()],
        after: vec![format!(
            "The map, all bodies, distances, speeds, accelerations and the gravity are {factor:.2} times as large. So all angles and times are the same."
        )],
        differences: vec!["The rest of this report shows the numbers of the new size.".to_owned()],
        changes: vec![
            "If you change a length or a speed, multiply the original one by the same number."
                .to_owned(),
        ],
    }
}
