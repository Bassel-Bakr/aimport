//! Compares the keys of bots over several lives with those that the game presses, while their movement profiles end and
//! begin (docs/porting-followup.md, C-013).

use crate::KOVAAKS;
use crate::Kovaaks;
use crate::recorded::{Finding, Row, Table};
use contracts::scenario::Scenario;
use contracts::scenario::profiles::{Bot, Half, Pattern};
use contracts::trainer::{Trainer, find_nothing};
use physics::PHYSICS;
use std::sync::Arc;

use physics::obstacles::Obstacles;
use physics::walls::Turning;
use simulation::zones::actor::{Actor, Height, Manner};
use simulation::zones::role::Role;
use std::cell::Cell;

/// The keys of a dead bot.
const DEAD: [i8; 2] = [9, 9];

/// The keys of a bot, ahead and to the right, each pair with the time at which it begins.
type Keys = Vec<(f64, [i8; 2])>;

/// Returns the scenario of a row, with one bot that does not get away from its place.
fn scenario(row: &Row) -> Scenario {
    let profiles: Vec<_> = row.text("profiles").split('|').collect();
    let names: Vec<_> = (0..profiles.len())
        .map(|index| format!("p{index}"))
        .collect();
    let dodges = names.iter().zip(&profiles);
    let dodges = dodges.map(|(name, settings)| {
        let settings = settings.replace(';', "\n");
        format!("[Dodge Profile]\nName={name}\nBlockedMovementPercent=0\n{settings}\n")
    });
    let point = |x: f64, team: u8| {
        format!(
            r#"{{"type":"gameObject","name":"SpawnPoint","location":"{x:.1}, 0.0, 0.0","rotation":"0.0, 0.0, 0.0",
            "scale":"1.0, 1.0, 1.0","properties":[{{"name":"TeamMask","value":{team}}}]}}"#
        )
    };
    let text = format!(
        "Name=T\nPlayerProfile=Me\nMapName=T.map\nAddedBots=B.bot\nPlayerTeam=1\nBotTeams=2\nTimelimit=60\n\
         [Character Profile]\nName=Me\n\
         [Bot Profile]\nName=B\nCharacterProfile=Body\nDodgeProfileNames={}\nRandomizeDodgeProfiles=false\n\
         DodgeProfileMinChangeTime={time}\nDodgeProfileMaxChangeTime={time}\n\
         RestartDodgeProfileTimerOnRespawn={}\n\
         [Character Profile]\nName=Body\nGravity=0\nMaxSpeed=0.01\nAcceleration=100\n{}\
         [Map Data]\n{{\"version\":\"1.0.0\",\"objects\":[{},{}]}}",
        names.join(";"),
        row.text("RestartDodgeProfileTimerOnRespawn"),
        dodges.collect::<String>(),
        point(0.0, 1),
        point(1000.0, 2),
        time = row.text("DodgeProfileMinChangeTime"),
    );
    let read = Kovaaks.read(text.as_bytes(), "T", &find_nothing);
    read.expect("the scenario is valid").0
}

/// Plays the bot of a row over its lives, and returns its keys.
fn play(row: &Row) -> Keys {
    let scenario = scenario(row);
    let map = scenario.geometry.as_ref().expect("it has a map");
    let obstacles = Obstacles::of(&map.value);
    let kinds = &scenario.bots.value.kinds;
    let role = Role::new(&kinds[0], kinds, &map.value, &obstacles).expect("it has a place");
    let manner = |bot: &Bot, pattern: Option<&Pattern>| Manner {
        turns: Turning::pair(
            pattern.and_then(|it| it.walls),
            bot.character.movement.speed,
        ),
        height: Height::Stopped,
        wings: None,
        legs: None,
        bursts: None,
        beat: PHYSICS.clock.frame,
        sweep: None,
        growth: None,
        acts: Arc::default(),
        glider: None,
        hops: None,
        is_raised: false,
        gait: None,
    };
    let life = row.text("life").parse().unwrap_or(f64::INFINITY);
    let pause = row.number("pause");
    let (mut actor, mut born) = (Actor::new(&role, 1, &manner, false, None), 0.0);
    let mut keys = Keys::new();
    for frame in 0..(KOVAAKS.read_renewals.run / PHYSICS.clock.frame) as usize {
        let now = frame as f64 * PHYSICS.clock.frame;
        if now - born >= life + pause {
            let past = actor.past(life, pause);
            born += life + pause;
            actor = Actor::new(&role, 1, &manner, false, past);
        }
        let pressed = if now - born < life {
            press(&mut actor, now - born)
        } else {
            DEAD
        };
        if keys.last().is_none_or(|(_, last)| *last != pressed) {
            keys.push((now, pressed));
        }
    }
    keys
}

/// Lets a bot act for a frame, and returns its keys.
fn press(actor: &mut Actor<Turning>, now: f64) -> [i8; 2] {
    actor.step(now);
    let press = actor.press(now).expect("it is alive");
    let sign = |half: Option<Half>, there: i8| match half {
        None => 0,
        Some(Half::There) => there,
        Some(Half::Back) => -there,
    };
    [sign(press.forward, 1), sign(press.sideways, -1)]
}

/// Returns the keys of the game in a row.
fn recorded(row: &Row) -> Keys {
    let pairs = row.text("keys").split(' ');
    let pairs = pairs.filter_map(|pair| {
        let (time, keys) = pair.split_once(':')?;
        let (ahead, right) = keys.split_once(',')?;
        Some((
            time.parse().ok()?,
            [ahead.parse().ok()?, right.parse().ok()?],
        ))
    });
    pairs.collect()
}

/// Returns the keys that are pressed at a time.
fn at(keys: &Keys, now: f64) -> Option<[i8; 2]> {
    let before = keys.iter().take_while(|key| key.0 <= now);
    before.last().map(|key| key.1)
}

/// Tells whether two runs have the same keys, except for some moments at each change.
fn is_same(found: &Keys, wanted: &Keys) -> bool {
    let looks = (0..(KOVAAKS.read_renewals.run / KOVAAKS.read_renewals.look) as usize)
        .map(|look| look as f64 * KOVAAKS.read_renewals.look);
    let others = looks.filter(|now| at(found, *now) != at(wanted, *now));
    others.count() as f64 * KOVAAKS.read_renewals.look
        <= KOVAAKS.read_renewals.late * wanted.len() as f64
}

/// The times and the first directions of bots begin anew like in the game at each end of the time of a movement profile, and
/// go on from life to life. If a turn and such an end are less than a frame apart, the frame rate can decide which one comes
/// first, in the game too, and the bot does something else from then on. So 29 of 30 have to be the same.
#[test]
fn times_begin_anew_like_in_the_game() {
    let [all, same] = [Cell::new(0), Cell::new(0)];
    Table::read("c013_renewals").check(&[], 0, |row| {
        all.set(all.get() + 1);
        let (found, wanted) = (play(row), recorded(row));
        if is_same(&found, &wanted) {
            same.set(same.get() + 1);
        } else {
            println!("{}\n{found:?}\n{wanted:?}\n", row.text("profiles"));
        }
        Finding::Same
    });
    let [all, same] = [all.get(), same.get()];
    assert!(same * 30 >= all * 29, "{same} of {all}");
}
