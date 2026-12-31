//! Tests of what a scenario looks like.

use super::traits;
use contracts::scene::{Cast, Scene, Traits};

/// Returns a kind of bots that is 200 cm wide.
fn cast(is_helper: bool) -> Cast {
    Cast {
        name: "Bot".to_owned(),
        shape: "sphere",
        radius: 100.0,
        height: 200.0,
        head: None,
        is_helper,
        health: 1.0,
        is_invincible: false,
        only_headshots: false,
        waits: false,
        is_deadly: false,
    }
}

/// Returns a scene with ten moments a second, whose bots are at these places at each moment. The second kind of bots helps.
fn scene(tracks: &[Vec<Option<[f32; 4]>>]) -> Scene {
    let numbers = |it: &Option<[f32; 4]>| {
        let [kind, x, y, z] = it.unwrap_or([-1.0; 4]);
        [kind, x, y, z, 1.0, 1.0]
    };
    let tracks = tracks
        .iter()
        .map(|it| it.iter().flat_map(numbers).collect());
    Scene {
        solids: Vec::new(),
        zones: Vec::new(),
        blocks: Vec::new(),
        eyes: [0.0; 3],
        ahead: [1.0, 0.0, 0.0],
        bots: vec![cast(false), cast(true)],
        arms: None,
        others: Vec::new(),
        score: None,
        time_limit: None,
        kill_limit: None,
        rate: 10.0,
        tracks: tracks.collect(),
        player: Vec::new(),
        is_fixed: true,
        fields: None,
        turns: Vec::new(),
        camera: None,
        seat: None,
        looks_back: false,
        unplayed: Vec::new(),
        frame: 0.1,
        keys: Vec::new(),
    }
}

/// Returns what bots at these places look like.
fn look(tracks: &[Vec<Option<[f32; 4]>>]) -> Traits {
    traits(&scene(tracks)).expect("there is a target")
}

/// A bot 10 m away that is 2 m wide covers 11.4°, and the bots that help do not count.
#[test]
fn still_bots_have_a_size_and_a_place() {
    let target = vec![Some([0.0, 1000.0, 0.0, 0.0]); 4];
    let helper = vec![Some([1.0, 100.0, 0.0, 0.0]); 4];
    let traits = look(&[target, helper]);
    assert!((traits.size - 11.42).abs() < 0.01);
    assert!((traits.distance - 10.0).abs() < 1e-6);
    assert_eq!([traits.count, traits.speed, traits.turns], [1.0, 0.0, 0.0]);
    assert!(traits.area < 1e-3);
}

/// A bot that goes to and fro turns around, and has the speed of its way across the view.
#[test]
fn moving_bots_have_a_speed_and_turns() {
    let places = [0.0, 100.0, 0.0, 100.0, 0.0];
    let track = places.map(|y| Some([0.0, 1000.0, y, 0.0])).to_vec();
    let traits = look(&[track]);
    assert!((traits.speed - 57.1).abs() < 0.2);
    assert_eq!(traits.turns, 7.5);
}

/// Two bots that are 90° apart are 45° from the middle of both.
#[test]
fn far_bots_have_an_area() {
    let sides = [1000.0, -1000.0];
    let tracks = sides.map(|y| vec![Some([0.0, 1000.0, y, 0.0]); 3]);
    let traits = look(&tracks);
    assert!((traits.area - 45.0).abs() < 1e-3);
    assert_eq!(traits.count, 2.0);
}

/// Bots on top of each other look like one.
#[test]
fn bots_in_the_same_place_count_once() {
    let places = [0.0, 5.0, 500.0];
    let tracks = places.map(|y| vec![Some([0.0, 1000.0, y, 0.0]); 3]);
    assert_eq!(look(&tracks).count, 2.0);
}

/// A bot that is there half of the time counts as half a one. Where it appears again is no movement.
#[test]
fn bots_that_are_gone_do_not_count() {
    let there = |y| Some([0.0, 1000.0, y, 0.0]);
    let track = vec![there(0.0), None, there(500.0), None];
    let traits = look(&[track]);
    assert_eq!([traits.count, traits.speed], [0.5, 0.0]);
    assert_eq!(super::traits(&scene(&[vec![None; 3]])), None);
}
