//! Tests for what bots do by themselves.

use super::*;

/// Returns a range with one value.
fn always(value: f64) -> Range {
    Range::new(value, value)
}

/// Returns acts of a new life with one that surely comes.
fn acts(cue: Cue, deed: Deed) -> Acts {
    let chance = 1.0;
    Acts::new(&[Act { cue, chance, deed }], &mut Dice(7))
}

/// Returns when a bot does something in some seconds, if it stands all the time.
fn times(acts: &mut Acts, until: f64) -> Vec<f64> {
    let frames = (until / frame()).round() as usize;
    let mut found = Vec::new();
    for moment in (1..=frames).map(|count| count as f64 * frame()) {
        while acts.next(moment, true, f64::INFINITY).is_some() {
            found.push(moment);
        }
    }
    found
}

/// A timer ends for the first time after its whole time, and then again and again. One without a time never ends.
#[test]
fn timers_end_again_and_again() {
    let ends = |time| {
        times(
            &mut acts(Cue::Timer(always(time)), Deed::Pace(always(2.0))),
            2.1,
        )
    };
    let found = ends(0.5);
    assert_eq!(found.len(), 4);
    for (time, wanted) in found.into_iter().zip([0.5, 1.0, 1.5, 2.0]) {
        assert!((0.0..2.0 * frame()).contains(&(time - wanted)), "{time}");
    }
    assert!(ends(0.0).is_empty());
}

/// Something else than a timer lets the bot do something once each time that it happens.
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
    assert_eq!(times(&mut bot, 1.0).len(), 1);
}

/// A wall that a bot goes on touching only counts again after a pause.
#[test]
fn walls_count_again_after_a_pause() {
    let mut bot = acts(Cue::Touch, Deed::Turn(Axis::Along));
    let pause = SIMULATION.zones_acts.touch_pause;
    let mut count = 0;
    for moment in (0..960).map(|count| f64::from(count) * frame()) {
        bot.hear(Cue::Touch, moment);
        count += usize::from(bot.next(moment, true, f64::INFINITY).is_some());
    }
    assert_eq!(count, (960.0 * frame() / pause).ceil() as usize);
}

/// A push that needs room does nothing if the ceiling is closer than that.
#[test]
fn pushes_need_room() {
    let push = Deed::Push {
        speed: always(300.0),
        in_air: true,
        room: 100.0,
    };
    for (above, done) in [(100.0, Done::Push(300.0)), (99.0, Done::Nothing)] {
        let mut bot = acts(Cue::Spawn, push);
        assert_eq!(bot.next(frame(), true, above), Some(done), "{above}");
    }
}

/// Without luck nothing happens, and a jump from the ground does not either in the air.
#[test]
fn chance_and_the_ground_decide() {
    let push = |in_air| Deed::Push {
        speed: always(300.0),
        in_air,
        room: 0.0,
    };
    let done = |deed, stands| {
        let mut bot = acts(Cue::Spawn, deed);
        bot.next(frame(), stands, f64::INFINITY)
            .expect("it is time for that")
    };
    assert_eq!(done(push(false), true), Done::Push(300.0));
    assert_eq!(done(push(false), false), Done::Nothing);
    assert_eq!(done(push(true), false), Done::Push(300.0));
    let never = Act {
        cue: Cue::Spawn,
        chance: 0.0,
        deed: push(true),
    };
    let mut bot = Acts::new(&[never], &mut Dice(7));
    assert_eq!(bot.next(frame(), true, f64::INFINITY), Some(Done::Nothing));
}

/// A bot that stops has its own speed again after that, whatever speed it had before.
#[test]
fn stops_end_with_the_own_speed() {
    let act = |cue, deed| Act {
        cue,
        chance: 1.0,
        deed,
    };
    let all = [
        act(Cue::Spawn, Deed::Pace(always(3.0))),
        act(Cue::Hit, Deed::Stop(always(0.5))),
    ];
    let mut bot = Acts::new(&all, &mut Dice(7));
    bot.next(frame(), true, f64::INFINITY);
    assert_eq!(bot.pace, 3.0);
    bot.hear(Cue::Hit, 1.0);
    bot.next(1.0, true, f64::INFINITY);
    assert_eq!(bot.pace, 0.0);
    bot.next(1.4, true, f64::INFINITY);
    assert_eq!(bot.pace, 0.0);
    bot.next(1.5, true, f64::INFINITY);
    assert_eq!(bot.pace, 1.0);
}
