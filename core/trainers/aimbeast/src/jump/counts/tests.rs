//! Tests of how often a bot jumps.

use super::{Body, Stays, by_keys, by_timers, fit, is_by_chance, play_timers};
use crate::common::engine::pull;
use crate::jump::tries::Tries;
use crate::recorded::STEP;
use contracts::scenario::profiles::{Held, Jumps, Movement, Range};
use support::recorded::{Finding, Table, compare_within};

/// How many ends of timers and landings each test plays.
const EVENTS: usize = 400_000;

/// Returns the tries of a bot with one timer that a landing may start anew.
fn tries(timer: Range, chance: f64, restarts: bool) -> [Option<Tries>; 1] {
    [Some(Tries {
        timer: timer.mean(),
        chance,
        air_jumps: 0,
        swap_time: None,
        pauses: [timer; 2],
        restarts,
    })]
}

/// Returns the movement of a bot that flies for some time.
fn movement(flight: f64) -> Movement {
    let speed = flight * pull() / 2.0;
    Movement {
        gravity: pull(),
        jump_speed: Range::new(speed, speed),
        ..Movement::default()
    }
}

/// If a landing starts the timer anew, a flight and the tries after it follow each other. Else the tries in the air are lost.
#[test]
fn flights_cost_time_or_tries() {
    let movement = movement(1.0);
    let cases = [
        (Range::new(0.0, 2.0), 0.2, true, 1.0 + 1.0 / 0.2),
        (
            Range::new(0.375, 0.375),
            0.5,
            false,
            0.375 * (2.0 + 1.0 / 0.5),
        ),
    ];
    for (timer, chance, restarts, gap) in cases {
        let body = Body::new(&movement, None).expect("the bot falls");
        let counted = by_timers(
            &tries(timer, chance, restarts),
            &Stays::endless(),
            body,
            EVENTS,
        );
        let wanted = counted.time / gap;
        assert!(
            is_by_chance(counted.jumps[0], wanted),
            "{:?} {wanted}",
            counted.jumps
        );
    }
}

/// The keys of the neutral scenario lead to as many jumps as the timers of the game.
#[test]
fn keys_jump_as_often() {
    let movement = movement(1.0);
    let tries = tries(Range::new(0.0, 2.0), 0.2, true);
    let mut keys = [Some(Jumps {
        interval: Range::new(0.3, 0.3),
        held: Held::ByChance(0.1),
    })];
    let stays = Stays::endless();
    fit(&tries, [&stays; 2], (&movement, None), &mut keys);
    let body = || Body::new(&movement, None).expect("the bot falls");
    let wanted = by_timers(&tries, &stays, body(), EVENTS);
    let found = by_keys(&keys, &stays, body(), wanted.time);
    assert!(
        is_by_chance(found[0], wanted.jumps[0]),
        "{found:?} {:?}",
        wanted.jumps
    );
}

/// A bot that swaps its movement profile jumps at the same times as in the recordings. Their timers end up to a frame late each time.
/// The recordings do not let the bot land from version 2.1 on, so those are left out.
#[test]
fn swapped_profiles_jump_at_the_same_times() {
    Table::read("aimbeast/jump_swaps").check(&[], 24, |row| {
        if row.number("GameVersion of the profile") >= 2.1 {
            return Finding::NoRule;
        }
        let flight = row.number("time in the air after each jump (set by the table)");
        let movement = movement(flight);
        let [timer, stay] = ["JumpTimer", "SwapProfileTime"].map(|name| row.number(name));
        let [own] = tries(Range::new(timer, timer), 1.0, false);
        let stays = Stays {
            list: vec![(1.0, Range::new(stay, stay)); 2],
            in_order: true,
        };
        let numbers = |name: &str| {
            let words = row.text(name).split(' ');
            Vec::from_iter(words.filter_map(|word| word.parse::<f64>().ok()))
        };
        let recorded = numbers("times of the jumps");
        let mut found = Vec::new();
        let body = Body::new(&movement, None).expect("the bot falls");
        play_timers(&[own; 2], &stays, body, EVENTS, |_, now| found.push(now));
        found.truncate(recorded.len());
        let late = (STEP + 0.001) * numbers("times of the tries").len() as f64;
        compare_within(late, &found, &recorded)
    });
}
