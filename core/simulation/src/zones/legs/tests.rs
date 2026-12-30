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

/// Returns a bot between walls that are close on all sides, which it leaves in the direction to the other one.
fn walled() -> Legs {
    let walls = WAYS.map(|way| {
        [("range", 100.0), ("sight", 100.0), ("way", 10.0)]
            .map(|(end, value)| (format!("{way}.{end}"), value))
    });
    let walls = walls
        .iter()
        .flatten()
        .map(|(name, value)| (name.as_str(), *value));
    let turns = ["alternates", "sides.is_forced", "ends.is_forced"].map(|name| (name, 1.0));
    let others: Vec<_> = walls.chain(turns).chain([("threshold", 0.5)]).collect();
    joining([1.0, 1.0], &others)
}

/// Lets a bot begin all of its delays at a moment, if it does not wait for them already: events turn it away from both sides, from ahead and from back, and then it notices
/// the walls there.
fn begin_delays(legs: &mut Legs, now: f64) {
    let dice = &mut Dice(1);
    for axis in [Axis::Aside, Axis::Along, Axis::Aside, Axis::Along] {
        legs.switch(axis, now, dice);
    }
    for number in [0, 2, 4, 6] {
        legs.go_on(number, now, dice);
    }
    for rule in legs.steps(Part::Look) {
        legs.run(*rule, now, dice);
    }
    assert_eq!(legs.delayed(), [true; DELAYS.len()]);
}

/// Returns after how many frames all delays of a bot are over, which has to be the same one.
fn frames(legs: &mut Legs) -> usize {
    let mut over = (1..).map(|frame| (frame, legs.count_down(SIMULATION.play.beat)));
    let found = over.find(|(_, over)| over.contains(&true));
    let (frame, over) = found.expect("they end");
    assert_eq!(over, [true; DELAYS.len()]);
    frame
}

/// Delays that a dead bot has begun go on into its next life, whose own ones of the same kind do not begin before these are over. They end after as many frames as in one life,
/// however old the last one was.
#[test]
fn delays_go_on_into_the_next_life() {
    let beat = SIMULATION.play.beat;
    let mut alone = walled();
    begin_delays(&mut alone, 0.0);
    let whole = frames(&mut alone);
    for (age, dead) in (0..200).flat_map(|age| (1..whole).map(move |dead| (age, dead))) {
        let born = f64::from(age) * beat;
        let mut last = walled();
        begin_delays(&mut last, born);
        for _ in 0..dead {
            assert_eq!(last.count_down(beat), [false; DELAYS.len()]);
        }
        last.pass([born + dead as f64 * beat, 0.0]);
        let mut next = walled();
        next.keep(&last);
        begin_delays(&mut next, 0.0);
        assert_eq!(frames(&mut next), whole - dead, "{age} and {dead}");
    }
}

/// A timer counts as active and has nothing left until all is done that came of its end. So a bot that sets no new time takes the same direction once more if the other axis asks for that
/// meanwhile, but not after it (0x1430715e0, 0x142a180e0).
#[test]
fn ended_times_count_until_all_is_done() {
    let leftover = Leftover {
        draws_from_rest: true,
        cools: true,
        cooldown: Range::new(0.3, 0.5),
        joins: true,
    };
    let dice = &mut Dice(1);
    let mut legs = joining([1.0, 1.0], &[]).left(leftover, 0.0, dice);
    let mut answers = |legs: &mut Legs| {
        legs.cooled = None;
        legs.cool(Axis::Aside, 0.0, 0.5, dice);
        legs.cooled.is_some()
    };
    assert!(!answers(&mut legs));
    legs.end_timer(0, 0.5, &mut Dice(1));
    assert!(answers(&mut legs));
    legs.end_time(0);
    assert!(!answers(&mut legs));
}
