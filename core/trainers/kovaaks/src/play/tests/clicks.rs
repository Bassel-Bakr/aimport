//! Tests of the clicks of somebody who plays a run.

use super::play;
use crate::file::format::Document;
use crate::read;
use contracts::run::{Glance, Key, Later, Moment, Stroke, Turn};
use contracts::scene::Show;
use geometry::maths::Maths;
use simulation::SIMULATION;
use simulation::session::finish;
use std::future::ready;

/// A player alone in the air, with a weapon that shoots straight and once with each click.
const TEXT: &str = "Name=Clicks\r\nTimelimit=60.0\r\nPlayerProfile=Me\r\nMapScale=1.0\r\n\
    IsChallenge=true\r\nPlayerTeam=1\r\nPlayerMaxLives=0\r\n\
    [Character Profile]\r\nName=Me\r\nMaxHealth=100.0\r\nWeaponProfileNames=gun;;;;;;;\r\n\
    MainBBType=Cylindrical\r\nMainBBHeight=200.0\r\nMainBBRadius=30.0\r\n\
    [Weapon Profile]\r\nName=gun\r\nType=Hitscan\r\nShotsPerClick=1\r\nDamagePerShot=1.0\r\n\
    TimeBetweenShots=0.001\r\nPelletsPerShot=1\r\nCategory=SemiAuto\r\nMagazineMax=10\r\n\
    [Map Data]\r\n{\"version\":\"1.0.0\",\"objects\":[{\"type\":\"gameObject\",\"name\":\"SpawnPoint\",\
    \"location\":\"0.0, 0.0, 100.0\",\"rotation\":\"0.0, 0.0, 0.0\",\"scale\":\"1.0, 1.0, 1.0\",\
    \"properties\":[{\"name\":\"TeamMask\",\"value\":1}]}]}";

/// Plays some turns, and returns all moments.
fn run(turns: &[Turn]) -> Vec<Moment> {
    let document = Document::loaded(TEXT).expect("the text is valid");
    let (scenario, ..) = read::look(&document, "Clicks");
    let mut turns = turns.iter();
    let mut all = Vec::new();
    let mut talk = |moments: Vec<Moment>| {
        all.extend(moments);
        let next: Later<_> = Box::pin(ready(turns.next().cloned()));
        next
    };
    let show = Show::Play {
        seed: 1,
        talk: &mut talk,
    };
    finish(play(&scenario, &document, &[], show)).expect("no turn has to wait");
    all
}

/// The key for shooting only pulls the trigger (0x1410952d0), and the weapon shoots later in the frame, when the mouse has turned the view (0x142edf750). So a click
/// goes where the mouse is at the end of its own frame.
#[test]
fn clicks_shoot_where_the_mouse_is_after_their_frame() {
    let picture = SIMULATION.play.beat * SIMULATION.play.frames() as f64;
    let begin = 30.0 * picture;
    for frame in 1..=SIMULATION.play.frames() {
        let share = frame as f64 / SIMULATION.play.frames() as f64;
        let time = begin + (frame as f64 - 0.5) * SIMULATION.play.beat;
        let yaw = |time: f64| 0.4 * (time - begin) / picture;
        let click = Stroke {
            key: Key::Fire,
            index: 0,
            is_down: true,
            at: Some(Glance {
                time,
                yaw: yaw(time),
                pitch: 0.0,
                steps: 0.0,
            }),
        };
        let still = Turn {
            until: begin,
            glides: true,
            ..Turn::default()
        };
        let flick = Turn {
            until: begin + picture,
            yaw: yaw(begin + picture),
            strokes: vec![click],
            fires: true,
            ..still.clone()
        };
        let moments = run(&[still, flick]);
        let mut volleys = moments.iter().flat_map(|moment| &moment.volleys);
        let shot = volleys.next().expect("the weapon shoots");
        let [x, y, _] = [0, 1, 2].map(|axis| f64::from(shot.to[axis] - shot.from[axis]));
        let angle = y.arctangent_over(x);
        assert!((angle - 0.4 * share).abs() < 1e-6, "{frame}: {angle}");
        assert!(volleys.next().is_none());
    }
}
