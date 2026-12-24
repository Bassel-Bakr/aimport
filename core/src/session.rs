//! A run of a scenario that somebody plays (docs/app.md).
//!
//! The page tells what the player does until some time, and gets back where everything is in each frame until
//! then. It decides itself what the shots hit, because it knows what the player saw. Times are real seconds.

mod fire;

use std::pin::{Pin, pin};
use std::task::{Context, Poll, Waker};

use serde::{Deserialize, Serialize};

use crate::distances::FRAME;
use crate::model::map::Obstacles;
use crate::scene::{Stage, numbers};
use crate::session::fire::Fire;
use crate::walls::Rule;
use crate::zones::hero::{Hero, Keys, Stand};

pub use fire::Shot;

/// Most real seconds that are played at once.
const LONGEST: f64 = 1.0;

/// Something that may have to wait for the player.
pub type Later<'a, T> = Pin<Box<dyn Future<Output = T> + 'a>>;

/// Takes what happened, and returns what the player does next, or nothing at the end.
pub type Talk<'a> = dyn FnMut(Vec<Moment>) -> Later<'static, Option<Turn>> + 'a;

/// What a player does.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct Turn {
    /// Until when.
    pub until: f64,
    /// Where the player looks, as an angle to the right of the x axis.
    pub yaw: f64,
    /// How much the keys lead ahead and to the right, from -1 to 1.
    pub keys: [f64; 2],
    /// Whether the jump key is held.
    pub jumps: bool,
    /// What the shots hit since the last turn.
    pub hits: Vec<Hit>,
}

/// A hit on a bot.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct Hit {
    /// The place of the bot in the list.
    pub slot: usize,
    /// The number of the bot.
    pub number: u64,
    /// The health that it takes away.
    pub damage: f64,
    /// When it happened.
    pub time: f64,
}

/// Where everything is at one moment.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Moment {
    /// When that is.
    pub time: f64,
    /// The eyes of the player, unless nobody can appear.
    pub eyes: Option<[f32; 3]>,
    /// How often the player has died.
    pub deaths: u32,
    /// The part of the player's health that is left.
    pub health: f32,
    /// What the bots have shot since the moment before.
    pub shots: Vec<Shot>,
    /// The bots at each place of the list.
    pub bots: Vec<Option<Seen>>,
}

/// A bot at one moment.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Seen {
    /// Its number among all that have appeared.
    pub number: u64,
    /// The number of its kind.
    pub kind: usize,
    /// The middle of its body.
    pub place: [f32; 3],
    /// How wide and how high it is, as multiples of what its kind is.
    pub size: [f32; 2],
    /// The health that it has left.
    pub health: f32,
}

/// The begin of a run.
#[derive(Debug, Serialize)]
pub struct Start {
    /// Its number.
    pub number: u64,
    /// Where everything is at first.
    pub moments: Vec<Moment>,
}

/// Does something that never has to wait, and returns nothing if it would have to.
pub fn finish<T>(work: impl Future<Output = T>) -> Option<T> {
    match pin!(work).poll(&mut Context::from_waker(Waker::noop())) {
        Poll::Ready(result) => Some(result),
        Poll::Pending => None,
    }
}

/// Plays until the player ends it. The game has its own speed.
pub(crate) async fn host<R: Rule>(
    mut stage: Stage<'_, R>,
    stand: Option<&Stand<'_>>,
    screens: &Obstacles,
    speed: f64,
    talk: &mut Talk<'_>,
) {
    let mut hero = stand.map(Hero::new);
    let mut fire = Fire::new(screens, stage.slots.len());
    let mut frame = 0;
    stage.fill(0.0);
    let mut moments = vec![moment(&stage, hero.as_ref(), Vec::new(), 0.0)];
    while let Some(turn) = talk(std::mem::take(&mut moments)).await {
        let mut now = f64::from(frame) * FRAME;
        for hit in turn.hits.iter().filter(|hit| hit.damage >= 0.0) {
            let time = (hit.time * speed).clamp((now - LONGEST).max(0.0), now);
            stage.hit(hit.slot, hit.number, hit.damage, time);
        }
        let keys = Keys {
            yaw: turn.yaw,
            ways: turn.keys.map(|way| way.clamp(-1.0, 1.0)),
            jumps: turn.jumps,
        };
        let end = (turn.until * speed).min(now + LONGEST * speed);
        while now < end {
            if let Some(hero) = &mut hero {
                hero.step(keys, now);
                let place = hero.middle();
                let bots = stage.slots.iter_mut();
                let bots = bots.filter_map(|slot| slot.bot.as_mut());
                bots.for_each(|bot| bot.actor.face(place));
            }
            stage.step(now, None);
            frame += 1;
            now = f64::from(frame) * FRAME;
            stage.fill(now);
            let shots = hero.as_mut().map(|hero| fire.step(&stage, hero, now));
            let shots = shots.unwrap_or_default();
            moments.push(moment(&stage, hero.as_ref(), shots, now / speed));
        }
    }
}

/// Writes down where everything is.
fn moment<R: Rule>(stage: &Stage<R>, hero: Option<&Hero>, shots: Vec<Shot>, time: f64) -> Moment {
    let bots = stage.slots.iter().map(|slot| {
        let bot = slot.bot.as_ref()?;
        let (middle, size) = bot.actor.seen();
        Some(Seen {
            number: bot.number,
            kind: bot.kind,
            place: numbers(middle),
            size: size.map(|part| part as f32),
            health: bot.actor.health() as f32,
        })
    });
    Moment {
        time,
        eyes: hero.map(|hero| numbers(hero.eyes())),
        deaths: hero.map_or(0, |hero| hero.deaths),
        health: hero.map_or(1.0, |hero| hero.health() as f32),
        shots,
        bots: bots.collect(),
    }
}

/// Tests for runs.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::aiming::Aiming;
    use crate::model::map::Map;
    use crate::model::profiles::{Gun, Knockback, Player, Range, Spread, Weapon};
    use crate::model::space::Point;
    use crate::model::{BotKind, Bots, HitDamage, Scenario, Sourced};
    use crate::scene::{Show, perform};
    use crate::walls::Turning;
    use crate::zones::actor::{Height, Manner};
    use crate::zones::tests::{map, runner};
    use std::future::ready;

    /// Returns a scenario with a bot of 100 health that waits for the first hit, and half a second between
    /// two bots.
    fn scenario() -> Scenario {
        let place: Map = map(&[]);
        let mut bot = runner();
        bot.waits = true;
        bot.character.health = 100.0;
        bot.respawn_delay = Range::new(0.5, 0.5);
        let mut character = bot.character.clone();
        character.movement.speed = 300.0;
        Scenario {
            time_scale: Sourced::unsourced(1.0),
            geometry: Some(Sourced::unsourced(place)),
            player: Some(Sourced::unsourced(Player {
                character,
                weapons: Vec::new(),
                clear_view: None,
            })),
            bots: Sourced::unsourced(Bots {
                count: 1,
                kinds: vec![BotKind {
                    name: "Bot".to_owned(),
                    weight: 1.0,
                    profile: Some(Sourced::unsourced(bot)),
                }],
                ..Bots::default()
            }),
            ..Scenario::default()
        }
    }

    /// Plays some turns, and returns the last moment of each.
    fn play(turns: &[Turn]) -> Vec<Moment> {
        play_in(&scenario(), turns)
    }

    /// Returns a weapon without anything special.
    fn weapon() -> Weapon {
        Weapon {
            name: "Gun".to_owned(),
            damage: HitDamage {
                body: 1.0,
                head: 1.0,
            },
            falloff: None,
            reach: None,
            bullets: 1.0,
            shot_interval: 1.0,
            is_automatic: true,
            magazine: None,
            projectile: None,
            spread: Spread::default(),
            recoil: None,
            knockback: None,
            stun: None,
            slowdown: None,
            aiming: Aiming::default(),
        }
    }

    /// Returns the scenario with bots that hit for 30 health every 0.2 s after they saw the player for 0.5 s, and
    /// push up. The player has 100 health.
    fn duel() -> Scenario {
        let mut scenario = scenario();
        let player = scenario.player.as_mut().expect("there is one");
        player.value.character.health = 100.0;
        player.value.character.invincible = false;
        player.value.character.movement.gravity = 1.0;
        let bot = scenario.bots.value.kinds[0].profile.as_mut();
        let mut weapon = weapon();
        weapon.damage.body = 30.0;
        weapon.shot_interval = 0.2;
        weapon.knockback = Some(Knockback {
            up: Range::new(300.0, 300.0),
            ..Knockback::default()
        });
        bot.expect("the bot is known").value.gun = Some(Sourced::unsourced(Gun {
            weapon,
            chance: Some(1.0),
            delay: Range::new(0.5, 0.5),
        }));
        scenario
    }

    /// Bots shoot after their delay and then at each interval, and what they hit loses health, is pushed and dies.
    #[test]
    fn bots_shoot_at_the_player() {
        let moments = play_in(
            &duel(),
            &[turn(0.4, None), turn(0.65, None), turn(1.6, None)],
        );
        assert_eq!((moments[1].health, moments[1].deaths), (1.0, 0));
        assert!(
            (moments[2].health - 0.7).abs() < 1e-6,
            "{}",
            moments[2].health
        );
        let eyes = |index: usize| moments[index].eyes.expect("there is a player");
        assert!(eyes(2)[2] > eyes(1)[2] + 20.0, "{:?}", eyes(2));
        assert_eq!(moments[3].deaths, 1);
    }

    /// A wall between both stops all shots.
    #[test]
    fn walls_protect_the_player() {
        let mut scenario = duel();
        let map = &mut scenario.geometry.as_mut().expect("there is one").value;
        let mut wall = map.solids[0].clone();
        wall.position = Point::new(1500.0, 0.0, 0.0);
        wall.size = Point::new(10.0, 2000.0, 2000.0);
        map.solids.push(wall);
        let moments = play_in(&scenario, &[turn(1.0, None), turn(2.0, None)]);
        assert_eq!((moments[2].health, moments[2].deaths), (1.0, 0));
    }

    /// Plays some turns of a scenario, and returns the last moment of each.
    fn play_in(scenario: &Scenario, turns: &[Turn]) -> Vec<Moment> {
        let mut turns = turns.iter();
        let mut last = Vec::new();
        let mut talk = |mut moments: Vec<Moment>| {
            last.extend(moments.pop());
            let next: Later<_> = Box::pin(ready(turns.next().cloned()));
            next
        };
        let show = Show::Play {
            seed: 1,
            talk: &mut talk,
        };
        let run = perform(scenario, show, |bot, _| Manner {
            turns: Turning::pair(None, bot.character.movement.speed),
            height: Height::Stopped,
            sweep: None,
            growth: None,
        });
        finish(run).expect("no turn has to wait");
        last
    }

    /// Returns a turn until some time, with a hit on the bot with a number if one is wanted. It happened later
    /// than the turn began, so it counts from there.
    fn turn(until: f64, hit: Option<(u64, f64)>) -> Turn {
        let hits = hit.map(|(number, damage)| Hit {
            slot: 0,
            number,
            damage,
            time: until - 0.1,
        });
        Turn {
            until,
            hits: hits.into_iter().collect(),
            ..Turn::default()
        }
    }

    /// The first hit wakes a bot, enough of them kill it, and the next one appears after the delay.
    #[test]
    fn hits_wake_and_kill() {
        let moments = play(&[
            turn(0.5, None),
            turn(1.0, Some((1, 60.0))),
            turn(1.4, Some((1, 60.0))),
            turn(2.0, Some((1, 60.0))),
        ]);
        let bots: Vec<_> = moments.iter().map(|it| it.bots[0].clone()).collect();
        let place = |index: usize| bots[index].as_ref().map(|bot: &Seen| bot.place[0]);
        assert_eq!(place(0), Some(0.0));
        assert_eq!(place(1), Some(0.0));
        assert!(place(2) > Some(300.0), "{:?}", place(2));
        let health = bots[2].as_ref().map(|bot| bot.health);
        assert_eq!(health, Some(40.0));
        assert_eq!(bots[3], None);
        let next = bots[4].as_ref().expect("the next bot is there");
        assert_eq!((next.number, next.health), (2, 100.0));
    }

    /// The player moves by the keys, and bots look where the player is.
    #[test]
    fn players_move() {
        let turns = [1.0, 2.0].map(|until| Turn {
            keys: [0.0, 5.0],
            ..turn(until, (until == 1.0).then_some((1, 0.0)))
        });
        let moments = play(&turns);
        let last = moments.last().expect("there are three");
        let eyes = last.eyes.expect("there is a player");
        assert!((eyes[1] - 600.0).abs() < 15.0, "{eyes:?}");
        let bot = last.bots[0].as_ref().expect("the bot lives");
        assert!(bot.place[1] > 50.0, "{bot:?}");
        assert!((last.time - 2.0).abs() < 0.02);
    }
}
