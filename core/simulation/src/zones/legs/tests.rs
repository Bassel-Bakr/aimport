//! Chains of new directions that bring each other forward, by the rules of Aimbeast.

use super::*;
use constants::Numbers;
use contracts::scenario::profiles::Range;

/// The rules by which its bots walk.
static WALK: Numbers<Walking> = Numbers::new("aimbeast/walk");

/// Where the names of the settings of the four directions begin.
const WAYS: [&str; 4] = ["left", "right", "ahead", "back"];

/// Returns the legs of a bot whose new directions bring those of the other axis forward if they come within 0.3 s to 0.5 s. All its directions are as likely and last from one
/// time to another, but for some other settings. It has not taken any direction yet.
fn unborn([least, most]: [f64; 2], others: &[(&str, f64)]) -> Legs {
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
    WALK.legs(&settings)
}

/// Returns the same legs after the first directions.
fn joining(times: [f64; 2], others: &[(&str, f64)]) -> Legs {
    let mut legs = unborn(times, others);
    for part in [Part::Begin, Part::Live] {
        for rule in legs.steps(part) {
            legs.run(*rule, 0.0, &mut Dice(1));
        }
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
        legs.settle(now, dice);
    }
    for number in [0, 2, 4, 6] {
        legs.go_on(number, now, dice);
        legs.settle(now, dice);
    }
    for rule in legs.steps(Part::Look) {
        legs.run(*rule, now, dice);
    }
    assert!(legs.delayed().iter().all(Option::is_some));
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
        last.pass(born + dead as f64 * beat);
        let mut next = walled();
        next.keep(&last);
        begin_delays(&mut next, 0.0);
        assert_eq!(frames(&mut next), whole - dead, "{age} and {dead}");
    }
}

/// Lets a bot take the direction of a blink that ends at a moment: to the right or left, and ahead or back. Each new direction delays the other axis as in a run.
fn blink(legs: &mut Legs, ways: [f64; 2], now: f64) {
    let dice = &mut Dice(1);
    legs.aim(ways);
    for rule in legs.steps(Part::Steer) {
        legs.run(*rule, now, dice);
        while let Some((axis, time)) = legs.cooled.take() {
            let other = [Axis::Along, Axis::Aside][axis as usize];
            legs.cool(other, time, now, dice);
        }
    }
}

/// Settings of a bot that turns around at each end of a time, and pauses for 0.3 s before it goes ahead or back. It goes ahead for a second, and back for 0.2 s.
const PAUSES: [(&str, f64); 14] = [
    ("alternates", 1.0),
    ("sides.is_forced", 1.0),
    ("ends.is_forced", 1.0),
    ("ends.pause.chance", 1.0),
    ("ends.pause.min", 0.3),
    ("ends.pause.max", 0.3),
    ("back.time.min", 0.2),
    ("back.time.max", 0.2),
    ("ahead.weight", 0.0),
    ("left.weight", 0.0),
    ("right.weight", 0.0),
    ("cooldown.min", 0.25),
    ("cooldown.max", 0.25),
    ("threshold", 0.2),
];

/// Lets the timer with a number end that is the first one, and returns when that is.
fn end_first(legs: &mut Legs, number: usize) -> f64 {
    let ends = legs.ends();
    let first = ends.into_iter().fold(f64::INFINITY, f64::min);
    assert_eq!(ends[number], first, "{ends:?}");
    legs.end_timer(number, first, &mut Dice(1));
    legs.end_time(number);
    first
}

/// A blink to the right and back gives its direction back at once, although the one to the right has just begun a pause there. But that goes on, and at its end the bot takes the direction that it has
/// noted for then, which is ahead (13549 to 13698, 58910 and 106058 in `AB_M_BOT`).
#[test]
fn blinks_leave_the_direction_after_a_pause() {
    let mut legs = joining([1.0, 1.0], &PAUSES);
    legs.cooled = None;
    assert_eq!(legs.halves()[1], Some(Half::Back));
    blink(&mut legs, [1.0, -1.0], 0.0);
    assert_eq!(legs.halves(), [Some(Half::Back), Some(Half::Back)]);
    let early = end_first(&mut legs, 1);
    assert_eq!(legs.halves()[1], Some(Half::Back));
    let late = end_first(&mut legs, 3);
    assert!((early - 0.2).abs() < 1e-6 && (late - 0.3).abs() < 1e-6);
    assert_eq!(legs.halves()[1], Some(Half::There));
    let left = legs.ends()[1] - late;
    assert!((left - 1.0).abs() < 1e-6, "{left}");
}

/// The time of a direction that began after a death goes on in the next life beside a pause that lets no other direction come, because nothing ends it. Without that pause, the first direction of the new
/// life takes its place (`Disable Bot` 636, and 57652 and 59012 in `AB_M_BOT`).
#[test]
fn times_go_on_beside_a_pause_into_the_next_life() {
    let dice = &mut Dice(1);
    for pauses in [true, false] {
        let mut last = joining([1.0, 1.0], &PAUSES);
        last.die(0.0, dice);
        assert_eq!(last.ends(), [f64::INFINITY; 4]);
        blink(&mut last, [0.0, -1.0], 0.0);
        if pauses {
            last.switch(Axis::Along, 0.0, dice);
        }
        let [_, old, _, pause] = last.ends();
        assert!((old - 0.2).abs() < 1e-6 && pause.is_finite() == pauses);
        last.pass(0.1);
        let longer = [("back.time.min", 0.6), ("back.time.max", 0.6)];
        let mut next = unborn([1.0, 1.0], &[&PAUSES[..], &longer].concat());
        next.keep(&last);
        for rule in next.steps(Part::Begin) {
            next.run(*rule, 0.0, dice);
        }
        let [_, time, _, _] = next.ends();
        let expected = if pauses { 0.1 } else { 0.6 };
        assert!((time - expected).abs() < 1e-6, "{pauses}: {time}");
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

/// A bot only turns away from a wall whose share of the range is below the one of its settings, in numbers of 32 bits: 60 of 300 is not below 0.2, which is the usual one and a bit more
/// than that in a file (`EnvironmentCheck` 68657 to 69600 in `AB_M_BOT`).
#[test]
fn shares_of_ranges_have_32_bits() {
    let turns = |way: &str, far: f64| {
        let parts = [("range", 300.0), ("sight", 300.0), ("way", far)];
        let parts = parts.map(|(part, value)| (format!("{way}.{part}"), value));
        let own = parts.iter().map(|(name, value)| (name.as_str(), *value));
        let settings: Vec<_> = own.chain([("threshold", f64::from(0.2_f32))]).collect();
        let mut legs = WALK.legs(&settings);
        for rule in legs.steps(Part::Look) {
            legs.run(*rule, 0.0, &mut Dice(1));
        }
        legs.delayed().iter().any(Option::is_some)
    };
    for (way, others) in WAYS.into_iter().zip([1, 0, 3, 2].map(|other| WAYS[other])) {
        assert!(!turns(way, 60.0), "{way} and not {others}");
        assert!(turns(way, f64::from(60.0_f32.next_down())), "{way}");
    }
}

/// The chance of a direction ahead or back is its part of both sums, and one to the side its part of the other two, each step with 32 bits (`LoadMovementProfile` 6988 to 7107, 71372 to 71464 and 63204 in
/// `AB_M_BOT`).
#[test]
fn chances_have_the_digits_of_the_game() {
    let mut dice = Dice(3);
    for case in 0..2000 {
        let weights = WAYS.map(|_| dice.within(Range::new(0.0, 3.0)));
        let names = WAYS.map(|way| format!("{way}.weight"));
        let settings: Vec<_> = names.iter().map(String::as_str).zip(weights).collect();
        let mut legs = WALK.legs(&settings);
        legs.run(legs.steps(Part::Begin)[0], 0.0, &mut Dice(1));
        let [left, right, ahead, back] = weights.map(|weight| weight as f32);
        let (level, along) = (left + right, ahead + back);
        let expected = [
            left / level,
            right / level,
            ahead / (along + level),
            back / (along + level),
        ];
        let found = WAYS.map(|way| {
            let place = legs.walking.program.place(&format!("{way}.share"));
            legs.memory.get(place.expect("it is there"))
        });
        assert_eq!(found, expected.map(f64::from), "{case}: {weights:?}");
    }
}

/// How far a bot is from the player has 32 bits, and so have the ends of the distance that it keeps. The parts of the way are added up as in the machine code: first the one along the second axis with the
/// one along the first (0x1431ae2c9 to 0x1431ae2f0 in Aimbeast). At exactly the end of its distance it is still inside (67666).
#[test]
fn distances_have_the_digits_of_the_game() {
    let mut dice = Dice(9);
    let mut place = || {
        let mut part = || dice.within(Range::new(-9000.0, 9000.0));
        [part(), part(), part()]
    };
    let mut differs = false;
    for _ in 0..2000 {
        let [bot, player] = [place(), place()];
        let way: [f32; 3] = std::array::from_fn(|axis| bot[axis] as f32 - player[axis] as f32);
        let [x, y, z] = way.map(|part| part * part);
        let sum = y + x;
        let expected = f64::from((sum + z).sqrt());
        let [bot, player] = [bot, player].map(Point::from);
        assert_eq!(apart(bot, player), expected);
        differs |= (bot - player).length() != expected;
    }
    assert!(differs);
    let settings = [
        ("keeps_distance", 1.0),
        ("distance.min", 400.1),
        ("distance.max", 600.1),
    ];
    for (far, is_safe) in [(400.1, true), (600.1, true), (600.2, false), (400.0, false)] {
        let mut legs = WALK.legs(&settings);
        let stand = Stand::upright(
            Point::default(),
            apart(Point::new(far, 0.0, 0.0), Point::default()),
        );
        legs.look(stand, &Obstacles::default());
        for rule in legs.steps(Part::Look) {
            legs.run(*rule, 0.0, &mut Dice(1));
        }
        let safe = legs.walking.program.place("is_safe");
        let safe = legs.memory.get(safe.expect("it is there"));
        assert_eq!(safe != 0.0, is_safe, "{far}");
    }
}
