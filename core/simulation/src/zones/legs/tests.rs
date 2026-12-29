//! Chains of new directions that bring each other forward, by the rules of Aimbeast.

use super::*;
use constants::Numbers;
use contracts::scenario::profiles::Range;

/// The rules by which its bots walk.
static WALK: Numbers<Walking> = Numbers::new("aimbeast/walk");

/// Where the names of the settings of the four directions begin.
const WAYS: [&str; 4] = ["left", "right", "ahead", "back"];

/// Returns the legs of a bot whose new directions bring those of the other axis forward if they come within 0.3 s to 0.5 s. All its directions are as likely and last from one
/// time to another, but for some other settings.
fn joining([least, most]: [f64; 2], others: &[(&str, f64)]) -> Legs {
    let ways = WAYS.map(|way| {
        [("weight", 1.0), ("time.min", least), ("time.max", most)]
            .map(|(end, value)| (format!("{way}.{end}"), value))
    });
    let ways = ways
        .iter()
        .flatten()
        .map(|(name, value)| (name.as_str(), *value));
    let usual = [
        ("cools", 1.0),
        ("joins", 1.0),
        ("cooldown.min", 0.3),
        ("cooldown.max", 0.5),
        ("threshold", 1.0),
    ];
    let settings: Vec<_> = usual
        .into_iter()
        .chain(ways)
        .chain(others.iter().copied())
        .collect();
    let mut legs = WALK.legs(&settings);
    for rule in legs.steps(Part::Begin) {
        legs.run(*rule, 0.0, &mut Dice(1));
    }
    legs
}

/// Tells for both axes whether a chain of new directions can end there at a moment.
fn ends(legs: &Legs, now: f64) -> [bool; 2] {
    [Axis::Aside, Axis::Along].map(|axis| legs.can_end(axis, now))
}

/// Directions that are shorter than each delay bring each other forward without an end, unless one can be longer than the shortest delay, has no time, or only waits longer.
#[test]
fn chains_end_only_if_some_direction_does_not_come() {
    let short = [0.1, 0.2];
    let with = |name: &str, value: f64| ends(&joining(short, &[(name, value)]), 0.0);
    assert_eq!(ends(&joining(short, &[]), 0.0), [false, false]);
    assert_eq!(with("joins", 0.0), [true, true]);
    assert_eq!(with("right.time.max", 0.4), [true, false]);
    assert_eq!(with("back.time.min", 0.0), [false, true]);
    assert_eq!(with("sides.pause.chance", 0.5), [true, false]);
    assert_eq!(with("cooldown.max", 0.15), [true, true]);
}

/// The time that a direction still has counts, although all later ones are shorter.
#[test]
fn chains_end_at_a_direction_that_goes_on() {
    let mut legs = joining([1.0, 1.0], &[]);
    legs.change(&joining([0.1, 0.2], &[]));
    assert_eq!(ends(&legs, 0.0), [true, true]);
    assert_eq!(ends(&legs, 0.9), [false, false]);
}

/// A bot without a movement of its own sets no new time, so only what is left of the old one counts.
#[test]
fn chains_of_still_bots_end_by_the_old_time() {
    let leftover = Leftover {
        draws_from_rest: true,
        cools: true,
        cooldown: Range::new(0.3, 0.5),
        joins: true,
    };
    let mut legs = joining([1.0, 1.0], &[]).left(leftover, 0.0, &mut Dice(1));
    assert_eq!(ends(&legs, 0.5), [true, true]);
    assert_eq!(ends(&legs, 0.9), [false, false]);
    legs.die(0.9, &mut Dice(1));
    assert_eq!(ends(&legs, 0.9), [true, true]);
}
