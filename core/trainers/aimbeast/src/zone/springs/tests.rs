//! Tests for launch pads that throw a player up who jumps in place (docs/porting-followup.md, C-094).

use super::*;
use crate::recorded::{read_weapon, scenario as sample};
use crate::spawn::samples::kind;
use contracts::scenario::Sourced;
use contracts::scenario::map::Map;
use contracts::scenario::profiles::{Possession, Recording, Step};

/// Builds a scenario whose player cannot walk and jumps with 600 to 1200 cm/s, some time after each landing.
fn jumping(stands: f64) -> Scenario {
    let bot = kind("Target", 0.0).profile.expect("it has one").value;
    let mut scenario = sample(bot, read_weapon(Vec::new()).value);
    scenario.geometry = Some(Sourced::unsourced(Map::default()));
    let player = &mut scenario.player.as_mut().expect("there is one").value;
    let movement = &mut player.character.movement;
    (movement.speed, movement.gravity) = (0.0, 800.0);
    movement.jump_speed = Range::new(600.0, 1200.0);
    player.possession = Some(Sourced::unsourced(Possession {
        name: "Jumps".to_owned(),
        recording: Recording {
            steps: vec![Step {
                forward: None,
                sideways: None,
                time: 1.0,
            }],
            run: 1,
        },
        turns: false,
        stands: Some(stands),
        whims: None,
    }));
    scenario
}

/// The launch pad draws the same speeds as the source, right below the feet, and takes the place of the recording.
#[test]
fn jumps_in_place_become_throws() {
    let spring = lay(&jumping(0.0), &mut Report::default()).expect("it jumps");
    let player = &spring.scenario.player.as_ref().expect("there is one").value;
    assert!(player.possession.is_none());
    assert_eq!(player.character.movement.jump_speed, Range::default());
    let pad = spring.pad(Point::new(10.0, 20.0, 300.0));
    let speed = pad.speed.z;
    assert_eq!([speed - pad.range, speed + pad.range], [600.0, 1200.0]);
    let feet = 300.0 - AIMBEAST.common_bodies.half_player;
    assert_eq!([pad.speed.x, pad.speed.y], [0.0, 0.0]);
    assert!((pad.block.position.z - feet).abs() < AIMBEAST.zone_things.pad_middle);
}

/// Whoever waits before each jump, can walk, or always jumps equally high, keeps the recording.
#[test]
fn other_jumps_stay() {
    let mut walks = jumping(0.0);
    let mut even = jumping(0.0);
    let movement = |it: &mut Scenario, change: fn(&mut contracts::scenario::profiles::Movement)| {
        let player = &mut it.player.as_mut().expect("there is one").value;
        change(&mut player.character.movement);
    };
    movement(&mut walks, |it| it.speed = 500.0);
    movement(&mut even, |it| it.jump_speed = Range::new(900.0, 900.0));
    for scenario in [jumping(0.5), walks, even] {
        assert!(lay(&scenario, &mut Report::default()).is_none());
    }
}
