//! Tests of the places in the queue of the game, against what its code gives by hand (docs/porting-followup.md, C-107).

use super::*;

/// The time line of the view, which holds a place here.
const SWAY: Step = Step::Sway(0);

/// The time line of the speed, which holds another one.
const SLOW: Step = Step::Slow(0);

/// Returns what lives in the first part of a frame that begins now, in its order.
fn order(recorders: &mut Recorders) -> Vec<Step> {
    recorders.begin(0.0);
    let steps = (0..).map_while(|at| recorders.first(at));
    steps
        .filter_map(|(step, is_on)| is_on.then_some(step))
        .collect()
}

/// A free place is taken again before the end, the one that became free last first (0x14180bdc0).
#[test]
fn free_places_come_before_the_end() {
    let mut recorders = Recorders::new(0);
    let places = [0; 3].map(|_| recorders.take(Owner::Other));
    assert_eq!(places, [0, 1, 2]);
    recorders.give(0);
    recorders.give(2);
    assert_eq!([0; 3].map(|_| recorders.take(Owner::Other)), [2, 0, 3]);
}

/// The own step of a projectile waits for its movement, and has its place first. As the queue comes to that, the projectile flies, although the place of
/// the movement is behind that of a time line (0x1429f02f0 and 0x14304bf40).
#[test]
fn projectiles_fly_at_the_place_of_their_own_step() {
    let mut recorders = Recorders::new(1);
    recorders.play(SLOW);
    recorders.play(SWAY);
    recorders.stop(SLOW);
    recorders.shoot(7);
    assert_eq!(order(&mut recorders), [Step::Dart(7), SWAY]);
}

/// The movement of a projectile can also have the earlier one of its two places. Once it lies still, only its own step is left, which is later.
#[test]
fn projectiles_fly_at_the_place_of_their_movement() {
    let mut recorders = Recorders::new(1);
    let first = recorders.take(Owner::Other);
    recorders.play(SWAY);
    let last = recorders.take(Owner::Other);
    recorders.give(first);
    recorders.give(last);
    recorders.shoot(7);
    assert_eq!(order(&mut recorders), [Step::Dart(7), SWAY]);
    recorders.land(7);
    assert_eq!(order(&mut recorders), [SWAY, Step::Burn(7)]);
}

/// A body takes one place for its model and one for after the physics, if that moves it. The next one of the same character takes the last one away first
/// (0x14106b440 and 0x142b9f280).
#[test]
fn bodies_take_places_until_the_next_one() {
    for (is_loose, count) in [(true, 2), (false, 1)] {
        let mut recorders = Recorders::new(1);
        recorders.fall(0, is_loose);
        recorders.fall(0, is_loose);
        assert_eq!(
            (recorders.places.len(), recorders.free.len()),
            (count, 0),
            "{is_loose}"
        );
        recorders.clear(0);
        assert_eq!(recorders.free.len(), count, "{is_loose}");
    }
}

/// A recorder has a place while its step is on. One that goes off gives it to the next one (0x142b268b0 and 0x141049250).
#[test]
fn recorders_hand_their_places_on() {
    let mut recorders = Recorders::new(2);
    recorders.list(0).soon(0);
    recorders.hear();
    recorders.list(0).set(0, f64::INFINITY);
    recorders.list(1).soon(0);
    recorders.hear();
    assert_eq!(recorders.films, [None, Some(0)]);
}
