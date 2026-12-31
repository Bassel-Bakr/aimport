//! Tests for the order of delays.

use super::*;

/// Returns when delays have begun that do so one after the other.
fn since(numbers: &[usize]) -> [Since; DELAYS] {
    let mut all = [None; DELAYS];
    for number in numbers {
        all[*number] = logic::beats::begin();
    }
    all
}

/// Delays that end together end in the order of their places, and the last place that became free is the next one to be used.
#[test]
fn delays_fill_free_places() {
    let mut queue = Queue::default();
    let some = |numbers: &[usize]| std::array::from_fn(|number| numbers.contains(&number));
    queue.note(since(&[0, 1, 2]));
    let over: Vec<_> = queue.end(some(&[1, 2])).into_iter().flatten().collect();
    assert_eq!(over, [DELAYED[1], DELAYED[2]]);
    queue.note(since(&[0, 14, 16]));
    let over: Vec<_> = queue.end(some(&[14, 16])).into_iter().flatten().collect();
    assert_eq!(over, [DELAYED[16], DELAYED[14]]);
}

/// What begins before the engine has taken the delays of a dead bot out of their list gets a place after these (0x142d573f0), and a list in which nothing waits is only left once something
/// was in it.
#[test]
fn stopped_delays_keep_their_places_until_others_have_begun() {
    let mut queue = Queue::default();
    let some = |numbers: &[usize]| std::array::from_fn(|number| numbers.contains(&number));
    assert!(!queue.is_left());
    queue.note(since(&[5, 6]));
    queue.note(since(&[0, 6]));
    let over: Vec<_> = queue.end(some(&[0, 6])).into_iter().flatten().collect();
    assert_eq!(over, [DELAYED[6], DELAYED[0]]);
    assert!(queue.is_left());
}

/// What the parts of a bot say about a delay comes back at its place in the order of all.
#[test]
fn parts_keep_their_places() {
    for place in 0..DELAYS {
        let one = std::array::from_fn(|other| other == place);
        assert_eq!(Told::apart(one).all(), one, "{place}");
    }
}

/// Delays get their places in the order in which they begin, whatever they are for (0x142a14cf0, 0x142d4b740). Only a new life begins its first ones in the order of its game, which comes before all that
/// begins later, but after what a dead bot has begun (`InitializeBot` 72750 to 73101 in `AB_M_BOT`).
#[test]
fn delays_get_their_places_as_they_begin() {
    let place = |delay| DELAYED.iter().position(|other| *other == delay);
    let [life, spawn, burst, leg, wing] = [
        Delay::Other(Other::Life as usize),
        Delay::Spawn(0),
        Delay::Burst(0),
        Delay::Leg(3),
        Delay::Wing(1),
    ]
    .map(|delay| place(delay).expect("it is one of them"));
    let mut queue = Queue::default();
    let mut waits = since(&[leg]);
    queue.begin_life();
    let mut add = |numbers: &[usize]| {
        for number in numbers {
            waits[*number] = logic::beats::begin();
        }
        waits
    };
    queue.note(add(&[wing, burst, life, spawn]));
    let some = |numbers: &[usize]| std::array::from_fn(|number| numbers.contains(&number));
    let all = [leg, spawn, life, burst, wing];
    let over: Vec<_> = queue.end(some(&all)).into_iter().flatten().collect();
    assert_eq!(over, all.map(|number| DELAYED[number]));
    queue.note(since(&[wing, spawn]));
    let over: Vec<_> = queue.end(some(&all)).into_iter().flatten().collect();
    assert_eq!(over, [DELAYED[spawn], DELAYED[wing]]);
}
