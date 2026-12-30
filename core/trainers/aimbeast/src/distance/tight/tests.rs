//! Tests for bots that keep a single distance (docs/porting-followup.md, C-038).

use super::*;
use crate::recorded::{read_weapon, scenario as sample};
use crate::spawn::samples::kind;
use contracts::scenario::Sourced;
use contracts::scenario::profiles::Swing;

/// Returns the bot of a scenario after it is settled, if that changes it. It goes to its sides at 1000 cm/s and keeps this distance, to which it gets or not.
fn settled(distance: Option<Range>, forward: Option<Swing>, arrives: bool) -> Option<Bot> {
    let mut bot = kind("Bot", 0.0).profile.expect("it has one").value;
    bot.character.movement.speed = 1000.0;
    bot.patterns = vec![Sourced::unsourced(Pattern {
        sideways: Some(Swing::default()),
        forward,
        distance,
        arrives,
        ..Pattern::default()
    })];
    let scenario = sample(bot, read_weapon(Vec::new()).value);
    let mut new = settle(&scenario)?;
    new.bots.value.kinds.remove(0).profile.map(|bot| bot.value)
}

/// Two keys at once leave a bot 71% of its speed to its sides, and it gets some room around its distance.
#[test]
fn single_distances_get_some_room() {
    let bot = settled(Some(Range::new(2000.0, 2000.0)), None, true).expect("it is a single one");
    assert!((bot.character.movement.speed - 1000.0 / 2.0_f64.sqrt()).abs() < 1e-9);
    let distance = bot.patterns[0].value.distance.expect("it still keeps one");
    assert_eq!(f64::midpoint(distance.min, distance.max), 2000.0);
    assert!((10.0..60.0).contains(&(distance.max - distance.min)));
}

/// A bot with room of its own, with none to keep, with one that it never gets to, or with times of its own ahead and back stays as it is.
#[test]
fn others_stay_as_they_are() {
    assert!(settled(Some(Range::new(1900.0, 2000.0)), None, true).is_none());
    assert!(settled(None, None, true).is_none());
    let single = Some(Range::new(2000.0, 2000.0));
    assert!(settled(single, Some(Swing::default()), true).is_none());
    assert!(settled(single, None, false).is_none());
}

/// The factor for the sides does not count while a bot also holds another key, and going back and aside has its own one (docs/porting-followup.md, C-038).
#[test]
fn only_factors_of_two_keys_count() {
    let sideways = |sideways: f64, back_sideways: f64| {
        part(&Directions {
            sideways,
            back_sideways,
            ..Directions::default()
        })
    };
    let half = 1.0 / 2.0_f64.sqrt();
    assert!((sideways(1.2, 1.0) - half).abs() < 1e-9);
    assert!((sideways(1.0, 0.8) - 0.9 * half).abs() < 1e-9);
}
