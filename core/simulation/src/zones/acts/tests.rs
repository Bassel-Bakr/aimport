//! Tests for what bots do by themselves.

use super::*;
use crate::SIMULATION;

/// Returns a range with one value.
fn always(value: f64) -> Range {
    Range::new(value, value)
}

/// Returns acts of a new life with one that surely comes.
fn acts(cue: Cue, deed: Deed) -> Acts {
    let chance = 1.0;
    Acts::new(
        &[Act {
            cue,
            chance,
            deed,
            pause: Range::default(),
        }],
        &mut Dice(7),
        SIMULATION.play.beat,
    )
}

/// Lets a frame that ends at a moment pass for a bot that stands, and returns what it does then: first that for which its delays are over, then that of its timers.
fn pass(acts: &mut Acts, now: f64) -> Vec<Done> {
    let (rests, spawns, _) = acts.count_down(SIMULATION.play.beat);
    (0..=MOST)
        .filter(|number| rests[*number])
        .for_each(|number| acts.go_on(number));
    (0..MOST)
        .filter(|number| spawns[*number])
        .for_each(|number| acts.begin(number, now));
    let mut found: Vec<_> = std::iter::from_fn(|| acts.next(now, true, f64::INFINITY)).collect();
    found.extend((0..MOST).filter_map(|number| acts.ring(number, now, true, f64::INFINITY)));
    found
}

/// Returns the numbers of the frames in which a bot does something in so many of them.
fn frames(acts: &mut Acts, count: u32) -> Vec<u32> {
    let mut found = Vec::new();
    for number in 1..=count {
        let done = pass(acts, f64::from(number) * SIMULATION.play.beat);
        found.extend(done.iter().map(|_| number));
    }
    found
}

/// Returns what a bot does once something hits it, with some room above it.
fn answer(deed: Deed, chance: f64, stands: bool, above: f64) -> Done {
    let (cue, pause) = (Cue::Hit, Range::default());
    let mut bot = Acts::new(
        &[Act {
            cue,
            chance,
            deed,
            pause,
        }],
        &mut Dice(7),
        SIMULATION.play.beat,
    );
    bot.hear(cue, 1.0);
    bot.next(1.0, stands, above).expect("it is time for that")
}

/// A timer ends in the last frame of its time, because the frames of the game are a bit longer in 32 bits (0x143078f58), and then again and again, each time counted
/// from that frame. One without a time never ends.
#[test]
fn timers_end_again_and_again() {
    let ends = |time| {
        frames(
            &mut acts(Cue::Timer(always(time)), Deed::Pace(always(2.0))),
            510,
        )
    };
    let count = |time: f64| (time / SIMULATION.play.beat).round() as u32;
    assert_eq!(ends(0.5), [0.5, 1.0, 1.5, 2.0].map(count));
    assert!(ends(0.0).is_empty());
}

/// Something else than a timer lets the bot do something once each time that it happens. What answers to a spawn comes in the first frame.
#[test]
fn other_acts_wait_for_their_cues() {
    let mut bot = acts(Cue::Land, Deed::Pace(always(2.0)));
    assert_eq!(bot.next(1.0, true, f64::INFINITY), None);
    bot.hear(Cue::Hit, 1.0);
    assert_eq!(bot.next(1.0, true, f64::INFINITY), None);
    bot.hear(Cue::Land, 1.0);
    assert_eq!(bot.next(1.0, true, f64::INFINITY), Some(Done::Pace(2.0)));
    assert_eq!(bot.next(1.0, true, f64::INFINITY), None);
    let mut bot = acts(Cue::Spawn, Deed::Turn(Axis::Aside));
    assert_eq!(frames(&mut bot, 240), [1]);
}

/// A wall that a bot goes on touching only counts again after a pause.
#[test]
fn walls_count_again_after_a_pause() {
    let mut bot = acts(Cue::Touch, Deed::Turn(Axis::Along));
    let mut pause = Delay::default();
    pause.begin(SIMULATION.zones_acts.touch_pause);
    let apart = (1..)
        .find(|_| pause.pass(SIMULATION.play.beat))
        .unwrap_or(1);
    let mut count = 0;
    for moment in (0..960).map(|count| f64::from(count) * SIMULATION.play.beat) {
        bot.hear(Cue::Touch, moment);
        count += usize::from(bot.next(moment, true, f64::INFINITY).is_some());
        bot.count_down(SIMULATION.play.beat);
    }
    assert_eq!(count, 960_usize.div_ceil(apart));
}

/// A push that needs room does nothing if the ceiling is closer than that.
#[test]
fn pushes_need_room() {
    let push = Deed::Push {
        speed: always(300.0),
        in_air: true,
        room: 100.0,
    };
    assert_eq!(answer(push, 1.0, true, 100.0), Done::Push(300.0));
    assert_eq!(answer(push, 1.0, true, 99.0), Done::Nothing);
}

/// Without luck nothing happens, and a jump from the ground does not either in the air.
#[test]
fn chance_and_the_ground_decide() {
    let push = |in_air| Deed::Push {
        speed: always(300.0),
        in_air,
        room: 0.0,
    };
    let done = |in_air, chance, stands| answer(push(in_air), chance, stands, f64::INFINITY);
    assert_eq!(done(false, 1.0, true), Done::Push(300.0));
    assert_eq!(done(false, 1.0, false), Done::Nothing);
    assert_eq!(done(true, 1.0, false), Done::Push(300.0));
    assert_eq!(done(true, 0.0, true), Done::Nothing);
}

/// A bot that stops has its own speed again after that, whatever speed it had before. The delay of half a second takes a frame more, because rounding to 32 bits leaves a bit
/// of it after 120 frames.
#[test]
fn stops_end_with_the_own_speed() {
    let act = |cue, deed| Act {
        cue,
        chance: 1.0,
        deed,
        pause: Range::default(),
    };
    let all = [
        act(Cue::Spawn, Deed::Pace(always(3.0))),
        act(Cue::Hit, Deed::Stop(always(0.5))),
    ];
    let mut bot = Acts::new(&all, &mut Dice(7), SIMULATION.play.beat);
    pass(&mut bot, SIMULATION.play.beat);
    assert_eq!(bot.pace, 3.0);
    bot.hear(Cue::Hit, 1.0);
    bot.next(1.0, true, f64::INFINITY);
    let paces = [(); 121].map(|()| {
        pass(&mut bot, 1.0);
        bot.pace
    });
    assert_eq!([paces[0], paces[119], paces[120]], [0.0, 0.0, 1.0]);
}
