//! Tests for players who touch bots (docs/porting-followup.md, C-118).

use super::*;
use geometry::maths::Maths;

/// How many places are written down in a second.
const RATE: f64 = 60.0;

/// Returns the places of something that goes back and forth between 0 and 1000 cm for 30 s. It takes some seconds for each way, and a curve says which part of a way is behind it after a part of the time. It has gone a part of a way already at the begin.
fn places(time: f64, gone: f64, curve: impl Fn(f64) -> f64) -> Vec<Point> {
    let at = |moment: i32| {
        let ways = (f64::from(moment) / RATE / time + gone) % 2.0;
        let part = curve(ways % 1.0);
        let part = if ways < 1.0 { part } else { 1.0 - part };
        Point::new(1000.0 * part, 0.0, 50.0)
    };
    (0..1800).map(at).collect()
}

/// Something even that takes 2 s for a way and has 0.6 s left of the first one turns after that time at the far end.
#[test]
fn movers_have_the_rhythm_of_the_source() {
    let mover = mover(&places(2.0, 0.7, |part| part), 0.0, RATE).expect("it goes back and forth");
    let [first, second] = mover.ends;
    assert!(
        (first.x - 1000.0).abs() < 10.0 && second.x.abs() < 10.0,
        "{mover:?}"
    );
    assert!(
        (mover.time - 2.0).abs() < 1e-3 && (mover.wait - 0.6).abs() < 0.02,
        "{mover:?}"
    );
    assert!((mover.power - 1.0).abs() < 0.051, "{mover:?}");
}

/// Something that begins and ends each way with the square of the time gets that power back.
#[test]
fn movers_begin_and_end_as_slowly() {
    let curve = |part: f64| {
        let half = (2.0 * part.min(1.0 - part)).power(2.0) / 2.0;
        if part < 0.5 { half } else { 1.0 - half }
    };
    let mover = mover(&places(1.5, 0.2, curve), 0.0, RATE).expect("it goes back and forth");
    assert!((mover.power - 2.0).abs() < 0.051, "{mover:?}");
}

/// What turns in the middle of its way does not go back and forth, and neither does what leaves its line.
#[test]
fn other_ways_are_no_movers() {
    let way = places(2.0, 0.0, |part| part);
    let mut turning = way.clone();
    let half: Vec<_> = way[..60].iter().rev().copied().collect();
    turning.splice(60..60, half);
    assert!(mover(&turning, 0.0, RATE).is_none());
    let mut aside = way;
    aside[200].y = 300.0;
    assert!(mover(&aside, 0.0, RATE).is_none());
}

/// A short wait stays. Who would stand still for longer begins at the other end at once.
#[test]
fn everything_moves_from_the_begin() {
    let waiting = |wait: f64| Mover {
        ends: [Point::new(100.0, 0.0, 0.0), Point::new(2100.0, 0.0, 0.0)],
        wait,
        time: 2.0,
        reach: 52.0,
        look: 26.0,
        power: 1.0,
    };
    assert_eq!(begun(waiting(0.1)), waiting(0.1));
    let begun = begun(waiting(1.4));
    assert_eq!((begun.ends[0].x, begun.wait), (2100.0, 0.0));
}

/// Reads a scenario whose player sees themselves from above and walks with 750 cm/s, with two bots of a kind that move with some speed.
fn arena(speed: f64, lives: &str) -> Scenario {
    let text = format!(
        "PlayerProfile=Me\nAddedBots=A.bot;A.bot\nBotMaxLives={lives}\nMapName=Box.map\nPlayerTeam=1\nBotTeams=2;2\nScorePerKill=1\n\
         [Bot Profile]\nName=A\nCharacterProfile=Food\nDodgeProfileNames=D\n[Dodge Profile]\nName=D\nToggleLeftRight=true\n\
         [Character Profile]\nName=Food\nMaxHealth=1\nMaxSpeed={speed}\nAcceleration=250\n\
         [Character Profile]\nName=Me\nMaxHealth=100\nMaxSpeed=750\nAcceleration=3000\nWeaponProfileNames=Gun\n\
         [Weapon Profile]\nName=Gun\nType=Hitscan\nDamagePerShot=1\n[Map Data]\nreflex map version 8"
    );
    let game = crate::find("sce").expect("it is known");
    let read = game.read(text.as_bytes(), "File", &|_| None);
    let mut scenario = read.expect("the scenario is valid").0;
    scenario.player.as_mut().expect("there is one").value.above = Some(3000.0);
    scenario
}

/// Bots that are much slower than the player stand still and wait for a touch, and the report says so. If they come back in the source, their order stays the same as there. Faster ones are nothing to collect.
#[test]
fn slow_bots_are_collected() {
    CONVERT.load();
    for (lives, order, kinds) in [("0;0", Order::Fixed, 1), ("1;1", Order::Rounds, 2)] {
        let mut scenario = arena(100.0, lives);
        assert!(is_by_touch(&scenario));
        change(&mut scenario, Vec::new());
        let bots = &scenario.bots.value;
        assert_eq!((bots.order, bots.kinds.len()), (order, kinds), "{lives}");
        let bot = bots.kinds[0].profile.as_ref().expect("it has one");
        let points = bot.value.touch.map(|touch| (touch.points, touch.ends));
        assert_eq!(points, Some((1.0, false)));
        assert!(bot.value.patterns.is_empty() && bot.caveats.contains(&STILL));
    }
    assert!(!is_by_touch(&arena(400.0, "0;0")));
}
