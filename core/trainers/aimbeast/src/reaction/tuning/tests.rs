//! Tests for tuning.

use crate::reaction::tuning::GENES;
use crate::reaction::tuning::Jump;
use crate::reaction::tuning::LIMITS;
use crate::reaction::tuning::NO_LIMIT;
use crate::reaction::tuning::Plan;
use crate::reaction::tuning::SOURCE_SEED;
use crate::reaction::tuning::Settings;
use crate::reaction::tuning::Target;
use contracts::Effort;
use physics::heights::dice::Dice;
use physics::heights::look::assert_alike;
use physics::heights::pushed::Pushed;
use physics::heights::pushed::samples::JUMPS;
use physics::heights::pushed::samples::gain;
use physics::heights::pushed::samples::play_frames;
use physics::heights::pushed::samples::pushed;
use physics::heights::pushed::samples::sphere;
use physics::heights::search::Size;

/// What the formula gives for the sphere.
const FORMULA: Settings = Settings {
    floor: 578.17,
    ceiling: 486.0,
    force: [640.0; 2],
    on: [1.0, 2.0],
    off: [1.0, 2.0],
    starts: 1.0,
    stops: 1.0,
    fastest: 9999.0,
    gravity: 392.0,
    terminal: 1500.0,
    braking: 0.0,
    jump: None,
};

/// Settings that use everything that a search can change.
const TUNED: Settings = Settings {
    floor: 633.0,
    ceiling: 514.0,
    force: [604.0, 1250.0],
    on: [0.7, 1.9],
    off: [0.9, 1.5],
    starts: 0.7,
    stops: 0.6,
    fastest: 680.0,
    gravity: 500.0,
    terminal: 600.0,
    braking: 1.5,
    jump: None,
};

/// Settings of a bot that jumps at each start of its jetpack, but not close to the ceiling.
const JUMPING: Settings = Settings {
    floor: 100.0,
    ceiling: 0.0,
    force: [0.0; 2],
    fastest: NO_LIMIT,
    jump: Some(Jump {
        speed: 850.0,
        ceiling: 600.0,
    }),
    ..FORMULA
};

/// Seed of runs that nothing else uses.
const OTHER_SEED: u64 = 5_000_000;

/// A search that is small enough for a test.
const PLAN: Plan = Plan {
    size: Size {
        people: 24,
        generations: 12,
        patience: f64::INFINITY,
        reachable: 0.0,
    },
    runs: 60,
};

/// Plays some settings frame by frame. The timer for the next stop goes on if the ceiling has
/// stopped the jetpack.
fn play_slowly(settings: &Settings, runs: u64) -> Vec<f32> {
    let bot = sphere();
    let pushed = pushed(&bot);
    let (mut force, mut start, mut stop) = (None, 0.0, f64::INFINITY);
    play_frames(
        &pushed,
        settings.terminal,
        runs,
        |now, height, speed, dice| {
            if now == 0.0 {
                (force, start, stop) = (None, dice.span(settings.off), f64::INFINITY);
            }
            let is_low = height - 31.0 < settings.floor;
            let starts = now >= start && dice.roll() < settings.starts;
            if now >= stop {
                if dice.roll() < settings.stops {
                    (force, start, stop) = (None, now + dice.span(settings.off), f64::INFINITY);
                } else {
                    stop = now + dice.span(settings.on);
                }
            }
            let jumps = force.is_none() && (is_low || starts);
            if jumps {
                force = Some(dice.span(settings.force));
                (start, stop) = (f64::INFINITY, now + dice.span(settings.on));
            } else if now >= start {
                start = now + dice.span(settings.off);
            }
            let is_high = height + 31.0 > 2176.0 - settings.ceiling;
            if force.is_some() && settings.ceiling > 0.0 && is_high {
                (force, start) = (None, now + dice.span(settings.off));
            }
            let has_room = |jump: &Jump| height + 31.0 <= 2176.0 - jump.ceiling;
            let jump = settings.jump.filter(|jump| jumps && has_room(jump));
            let speed = jump.map_or(speed, |jump| jump.speed);
            let braked = if force.is_some() && speed < 0.0 {
                gain(speed, -speed * settings.braking)
            } else {
                speed
            };
            let lifted = gain(braked, force.unwrap_or(0.0)).min(settings.fastest);
            gain(
                if force.is_some() { lifted } else { speed },
                -settings.gravity,
            )
        },
    )
}

/// The jetpack of the game moves its bot as in a player that goes frame by frame.
#[test]
fn jetpacks_move_bots_as_frame_by_frame() {
    let bot = sphere();
    let pushed = pushed(&bot);
    for settings in [FORMULA, TUNED, JUMPING] {
        let (mut dice, mut pattern) = (Dice(1), Vec::new());
        for _ in 0..600 {
            settings.play(pushed.bounds(), pushed.start, &mut dice, &mut pattern);
        }
        let slow = play_slowly(&settings, 600);
        assert_alike(&pattern, &slow, pushed.bounds(), pushed.room);
    }
}

/// The formula becomes the first genes and comes back from them, and no gene is ever outside its
/// limits.
#[test]
fn genes_stand_for_settings() {
    let bot = sphere();
    let pushed = pushed(&bot);
    let target = Target::new(&pushed, FORMULA, false).expect("it moves");
    let genes = target.genes();
    assert!((0..GENES).all(|gene| (LIMITS[gene][0]..=LIMITS[gene][1]).contains(&genes[gene])));
    let found = target.express(&genes);
    let pairs = [
        (found.floor, FORMULA.floor),
        (found.ceiling, FORMULA.ceiling),
        (found.force[1], 640.0),
        (found.on[0], 1.0),
        (found.on[1], 2.0),
        (found.gravity, 392.0),
        (found.braking, 0.0),
    ];
    let is_same = pairs.iter().all(|(one, two)| (one - two).abs() < 1e-9);
    assert!(is_same, "{found:?}");
}

/// Genes also stand for the speed of jumps and for their distance to the ceiling, and a search does
/// not give such a bot any force.
#[test]
fn jumps_have_genes() {
    let bot = sphere();
    let pushed = Pushed {
        lift: JUMPS,
        ..pushed(&bot)
    };
    let target = Target::new(&pushed, JUMPING, false).expect("it moves");
    let found = target.express(&target.genes());
    let jump = found.jump.expect("it jumps");
    assert!((jump.speed - 850.0).abs() < 1e-9, "{jump:?}");
    assert!((jump.ceiling - 600.0).abs() < 1e-9, "{jump:?}");
    let found = target.tune(PLAN).expect("there is something better");
    assert_eq!([found.force[1], found.braking], [0.0; 2], "{found:?}");
    let costs = [found, JUMPING].map(|it| target.cost(&it, 600, OTHER_SEED));
    assert!(costs[0] < 0.9 * costs[1], "{costs:?} {found:?}");
}

/// A search does the same each time, is better than the formula on runs that it has not seen, and
/// leaves the fall alone if it has to.
#[test]
fn searches_find_better_settings() {
    let bot = sphere();
    let pushed = pushed(&bot);
    for keeps_fall in [false, true] {
        let target = Target::new(&pushed, FORMULA, keeps_fall).expect("it moves");
        let found = target.tune(PLAN).expect("there is something better");
        assert_eq!(target.tune(PLAN), Some(found));
        let costs = [found, FORMULA].map(|it| target.cost(&it, 600, OTHER_SEED));
        assert!(costs[0] < 0.9 * costs[1], "{costs:?} {found:?}");
        let has_same_fall = [found.gravity, found.terminal] == [392.0, 1500.0];
        assert_eq!(has_same_fall, keeps_fall, "{found:?}");
    }
}

/// Prints how good both sizes of the search are for the sphere, and how long they take. The
/// thorough one is not worse than the usual one.
#[test]
#[ignore = "takes a minute"]
fn thorough_searches_are_not_worse() {
    let bot = sphere();
    let pushed = pushed(&bot);
    let target = Target::new(&pushed, FORMULA, false).expect("it moves");
    let cost = |settings: &Settings| target.cost(settings, 3000, OTHER_SEED);
    let same = {
        let (mut dice, mut pattern) = (Dice(SOURCE_SEED + 1), Vec::new());
        (0..3000).for_each(|_| pushed.play(&mut dice, &mut pattern));
        let look = super::Look::new(&pattern, pushed.bounds(), &target.scales);
        look.gap(&target.look, &target.scales)
    };
    println!(
        "the same bot again {same:.4}, formula {:.4}",
        cost(&FORMULA)
    );
    let costs = [Effort::Usual, Effort::Thorough].map(|effort| {
        let start = std::time::Instant::now();
        let plan = Plan::new(effort).expect("it searches");
        let found = target.tune(plan).expect("there is something better");
        let time = start.elapsed().as_secs_f64();
        println!("{effort:?}: {:.4} in {time:.2} s, {found:?}", cost(&found));
        cost(&found)
    });
    assert!(costs[1] <= costs[0], "{costs:?}");
}
