//! Tests for blocks that change during a run (docs/app.md).

use super::*;
use crate::zones::glide::{Form, Side};
use geometry::space::Rotation;

/// The page gets a block as long and as thin as it is. Until 2026-12-30, its axes were rounded to a tenth like places, so a plate of 1 cm had no thickness, lay in the floor and flickered.
#[test]
fn sizes_are_not_rounded() {
    let size = Point::new(0.52, 0.52, 0.01);
    let place = Placement {
        position: Point::new(1.0, 2.0, 3.0),
        rotation: Rotation::default(),
        scale: size,
    };
    let axes = state(&place, [true; 2]).axes;
    let found = [0, 1, 2].map(|axis| f64::from(axes[axis][axis]));
    let is_same = |(found, size): (f64, f64)| (found - size).abs() < 1e-6;
    assert!(
        found.into_iter().zip(size.axes()).all(is_same),
        "BLOCKED: a block of {size:?} reaches the page as {found:?}. `numbers` rounds to 0.1 cm and is only for places: give the axes as they are."
    );
}

/// Something that jumps has numbers of 32 bits like in the game (0x142d32697 to 0x142d326f2): a tenth of the time is the first of ten jumps, and before the begin and at the end it is just there.
#[test]
fn jumps_have_32_bits() {
    let game = |steps: f32, time: f32| {
        if steps <= 1.0 || time <= 0.0 {
            return 0.0;
        }
        if time >= 1.0 {
            return 1.0;
        }
        let product = steps * time;
        let whole = product.floor();
        whole / (steps - 1.0)
    };
    let mut differs = 0;
    for steps in 0..60_u8 {
        let steps = f32::from(steps);
        for number in 0..=60_u8 {
            let time = f32::from(number) / 60.0;
            let [steps, time] = [steps, time].map(f64::from);
            let expected = game(steps as f32, time as f32);
            let found = Ease::Steps(steps).part(time);
            assert_eq!(found, f64::from(expected), "{number} of {steps}");
            let long = (steps * time).floor() / (steps - 1.0);
            differs += usize::from(steps > 1.0 && time < 1.0 && (long - found).abs() > 1e-3);
        }
    }
    assert!(differs > 0);
}

/// The time line of a move sends an update as it begins (`Container` 74 and 6452, 0x143073010). With a power of 0, that already puts the container to its goal, also in a move of 0 s, which never goes on. With
/// any other power, it stays where it is.
#[test]
fn a_power_of_nothing_moves_a_container_at_once() {
    let at = |x: f64| Placement {
        position: Point::new(x, 0.0, 0.0),
        rotation: Rotation::default(),
        scale: Point::new(1.0, 1.0, 1.0),
    };
    for (power, expected) in [(0.0, 100.0), (2.0, 0.0), (-1.0, 0.0)] {
        let cycle = Cycle {
            places: vec![at(100.0)],
            is_random: false,
            repeats: false,
            time: 0.0,
            ease: Ease::Curved(Curve::Eased(Form::Power(power), Side::Start)),
        };
        let all = [Container {
            place: at(0.0),
            shape: Vec::new(),
            touch: None,
            cue: Some(Cue::Kills(1.0)),
            change: Some(Change::Cycle(cycle)),
        }];
        let mut containers = Containers::new(0.01);
        containers.begin(&all, 0.0);
        containers.hear(&all, News::Kills(1), &mut Dice(1));
        assert_eq!(containers.states[0].place, at(expected), "{power}");
        assert!(containers.states[0].is_busy);
    }
}

/// A container is back at its first place as a run begins again, seen and with all that happens only once still to come, but chance keeps its last answer (`ResetContainer` 2209 to 2576, `ResetDoOnes` 5869,
/// `GetRandomWeight` at 4010). Whoever touched it hears that it has gone away.
#[test]
fn containers_go_back_for_the_next_run() {
    let mut all = [crate::samples::trap(
        [Point::default(), Point::new(500.0, 0.0, 0.0)],
        false,
    )];
    let mut containers = Containers::new(0.01);
    containers.begin(&all, 0.0);
    containers.hear(&all, News::Kills(1), &mut Dice(1));
    while containers.states[0].is_busy {
        containers.states[0].glide(&all[0], 0.01);
    }
    containers.settle();
    assert_eq!(containers.states[0].place.position.x, 500.0);
    let shifts = containers.states[0].shifts;
    containers.states[0].drawn = 1;
    all[0].change = Some(Change::Vanish);
    containers.states[0].play(&all[0], &mut Dice(1));
    containers.begin(&all, 1.0);
    let state = &containers.states[0];
    assert_eq!(state.place, all[0].place);
    assert!(state.is_seen && state.is_solid && !state.is_spent && !state.is_busy);
    assert_eq!((state.drawn, state.shifts), (1, shifts + 1));
    assert_eq!(containers.states.len(), 1);
}
