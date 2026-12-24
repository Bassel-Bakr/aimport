//! Compares how a bot looks to the player with how it looks if it turns around in another way
//! (docs/porting-followup.md, C-084).
//!
//! The runs are played like those of the app, with every floor, ledge and first direction of the map. That takes
//! longer than the runs in `walls.rs`, so it is only for a few choices.

use std::fmt;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::ops;
use std::sync::Arc;

use crate::distances::FRAME;
use crate::distances::crossing::Sweep;
use crate::model::map::Map;
use crate::model::profiles::{Bot, Pattern, Swing};
use crate::model::{BotKind, Sourced};
use crate::obstacles::Obstacles;
use crate::pushing::Pushers;
use crate::walls::{Room, Rule, Turning};
use crate::zones::actor::{Actor, Height, Manner, Role};

/// The numbers of the runs. The app does not use them.
const RUNS: ops::Range<u64> = 100..108;

/// Seconds that a run lasts.
const TIME: f64 = 24.0;

/// Number of frames from one look at the bot to the next.
const LOOK: usize = 2;

/// Seconds from one look to the next.
const PAUSE: f64 = LOOK as f64 * FRAME;

/// Angle in degrees between two looks up to which the bot counts as still.
const STILL: f64 = 0.5 * PAUSE;

/// Angle in degrees between two looks above which something has put the bot to another place.
const LEAP: f64 = 20.0;

/// What is added to each number of a habit, so that tiny ones do not count much.
const LEAST: f64 = 0.05;

/// How a bot looks to the player: how often it turns around in a second, how wide it moves in degrees, and
/// how fast in degrees per second.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Habit([f64; 3]);

impl Habit {
    /// Returns the habit that some runs show, each with the angles to the bot at fixed times.
    fn new(runs: &[Vec<f64>]) -> Option<Self> {
        let runs: Vec<_> = runs.iter().map(|angles| steps(angles)).collect();
        let time = runs.iter().map(Vec::len).sum::<usize>() as f64 * PAUSE;
        let turns = runs.iter().map(|steps| turns(steps)).sum::<usize>() as f64;
        let way = runs.iter().flatten().map(|step| step.abs()).sum::<f64>();
        let width = runs.iter().map(|steps| width(steps)).sum::<f64>() / runs.len() as f64;
        (time > 0.0).then(|| Self([turns / time, width, way / time]))
    }

    /// Returns how far it is from another one.
    pub fn gap(&self, other: &Self) -> f64 {
        let pairs = self.0.iter().zip(other.0);
        pairs
            .map(|(one, other)| ((one + LEAST).ln() - (other + LEAST).ln()).abs())
            .sum()
    }
}

/// Returns how much an angle changes from each look to the next, without leaps.
fn steps(angles: &[f64]) -> Vec<f64> {
    let steps = angles
        .windows(2)
        .map(|pair| (pair[1] - pair[0] + 180.0).rem_euclid(360.0) - 180.0);
    steps.filter(|step| step.abs() <= LEAP).collect()
}

/// Returns how often steps turn around.
fn turns(steps: &[f64]) -> usize {
    let moves = steps.iter().filter(|step| step.abs() > STILL);
    let signs: Vec<_> = moves.map(|step| step.is_sign_positive()).collect();
    signs.windows(2).filter(|pair| pair[0] != pair[1]).count()
}

/// Returns the standard deviation of the angles to which steps lead.
fn width(steps: &[f64]) -> f64 {
    let mut angles = vec![0.0];
    angles.extend(steps.iter().scan(0.0, |angle, step| {
        *angle += step;
        Some(*angle)
    }));
    let count = angles.len() as f64;
    let mean = angles.iter().sum::<f64>() / count;
    let squares = angles.iter().map(|angle| (angle - mean).powi(2));
    (squares.sum::<f64>() / count).sqrt()
}

/// A map in which bots are judged.
struct Place {
    /// The map.
    map: Map,
    /// What is solid in it.
    obstacles: Obstacles,
    /// The bots that push the one that is judged.
    pushers: Pushers,
    /// A number that differs between maps, and between those who push.
    stamp: u64,
}

impl Place {
    /// Returns the place for a room.
    fn new(room: &Room) -> Self {
        let mut hasher = DefaultHasher::new();
        format!("{:?} {:?}", room.map, room.pushers).hash(&mut hasher);
        Self {
            map: room.map.clone(),
            obstacles: room.obstacles.clone(),
            pushers: room.pushers.clone(),
            stamp: hasher.finish(),
        }
    }
}

/// Plays a bot with one of its patterns in its map.
#[derive(Clone)]
pub struct Judge {
    /// The bot, which has no other patterns.
    kind: BotKind,
    /// Where it is.
    place: Arc<Place>,
}

impl fmt::Debug for Judge {
    /// Writes everything that a result depends on, with the number of the map instead of all of it.
    fn fmt(&self, out: &mut fmt::Formatter) -> fmt::Result {
        write!(out, "{:?} {}", self.kind, self.place.stamp)
    }
}

impl Judge {
    /// Returns a judge for each of some patterns of a bot.
    pub fn all(name: &str, bot: &Bot, patterns: &[&Pattern], room: &Room) -> Vec<Self> {
        let place = Arc::new(Place::new(room));
        let judges = patterns.iter().map(|pattern| Self {
            kind: BotKind {
                name: name.to_owned(),
                weight: 1.0,
                profile: Some(Sourced::unsourced(Bot {
                    patterns: vec![Sourced::unsourced((*pattern).clone())],
                    ..bot.clone()
                })),
            },
            place: Arc::clone(&place),
        });
        judges.collect()
    }

    /// Returns how the bot looks by itself.
    pub fn own(&self) -> Option<Habit> {
        let bot = &self.kind.profile.as_ref()?.value;
        let walls = bot.patterns.first()?.value.walls;
        let speed = bot.character.movement.speed;
        self.watch(&self.kind, || Turning::pair(walls, speed), None)
    }

    /// Returns how it looks with some changes, other rules by which it turns around, and another way to keep its
    /// distance, if it keeps one.
    pub fn changed<R: Rule>(
        &self,
        change: impl FnOnce(&mut Bot),
        rules: impl Fn() -> [R; 2],
        sweep: Option<Sweep>,
    ) -> Option<Habit> {
        let mut kind = self.kind.clone();
        let bot = &mut kind.profile.as_mut()?.value;
        change(bot);
        let pattern = &mut bot.patterns.first_mut()?.value;
        let sweep = sweep.filter(|_| pattern.distance.is_some());
        pattern.distance = sweep.map(|sweep| sweep.ends).or(pattern.distance);
        let sweep = sweep.zip(pattern.forward);
        self.watch(&kind, rules, sweep)
    }

    /// Plays all runs of a bot.
    fn watch<R: Rule>(
        &self,
        kind: &BotKind,
        rules: impl Fn() -> [R; 2],
        sweep: Option<(Sweep, Swing)>,
    ) -> Option<Habit> {
        let Place {
            map,
            obstacles,
            pushers,
            ..
        } = &*self.place;
        let role = Role::pushed(kind, pushers.clone(), map, obstacles)?;
        let player = map.player_spawns.first()?.position;
        let manners = |_: &Bot, _: Option<&Pattern>| Manner {
            turns: rules(),
            height: Height::Stopped,
            sweep,
            growth: None,
        };
        let runs = RUNS.map(|run| {
            let actor = Actor::new(&role, run, &manners, false);
            angles(actor, [player.x, player.y])
        });
        Habit::new(&runs.collect::<Vec<_>>())
    }
}

/// Plays a run until the bot dies. Returns the angles in degrees in which the player sees it at each look.
fn angles<R: Rule>(mut actor: Actor<R>, player: [f64; 2]) -> Vec<f64> {
    let mut angles = Vec::new();
    for frame in 0..(TIME / FRAME) as usize {
        if frame.is_multiple_of(LOOK) {
            let place = actor.middle();
            let angle = (place.y - player[1]).atan2(place.x - player[0]);
            angles.push(angle.to_degrees());
        }
        if actor.step(frame as f64 * FRAME) {
            break;
        }
    }
    angles
}

/// Tests for judges.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::map::{Area, SpawnGroup};
    use crate::model::profiles::{Push, Range};
    use crate::model::space::Point;
    use crate::zones::tests::{map, runner};

    /// Returns a bot that moves to each side for some time.
    fn bot(time: f64) -> Bot {
        let time = Range::new(time, time);
        let mut bot = runner();
        let pattern = &mut bot.patterns[0].value;
        pattern.forward = None;
        pattern.sideways = Some(Swing {
            there: time,
            back: time,
            ..Swing::default()
        });
        bot
    }

    /// Returns the judge for a bot.
    fn judge(bot: &Bot) -> Judge {
        let map = map(&[]);
        let room = Room {
            map: &map,
            obstacles: &Obstacles::of(&map),
            pushers: Pushers::default(),
        };
        let mut judges = Judge::all("Bot", bot, &[&bot.patterns[0].value], &room);
        judges.remove(0)
    }

    /// Angles become turns, a width and a speed. Something that leaps or trembles does not turn around.
    #[test]
    fn angles_become_a_habit() {
        let there = (0..=30).map(f64::from);
        let back = (0..30).rev().map(f64::from);
        let angles: Vec<_> = there.chain(back).collect();
        let Habit([turns, width, speed]) = Habit::new(&[angles]).expect("it moves");
        let time = 60.0 * PAUSE;
        assert!((turns - 1.0 / time).abs() < 1e-9, "{turns}");
        assert!((8.0..9.5).contains(&width), "{width}");
        assert!((speed - 1.0 / PAUSE).abs() < 1e-9, "{speed}");
        assert_eq!(steps(&[179.0, -179.0, 90.0]), [2.0]);
        assert_eq!(super::turns(&[1.0, -STILL / 2.0, 1.0]), 0);
        assert_eq!(Habit::new(&[vec![1.0]]), None);
    }

    /// A bot without changes looks like itself. With longer times, it does not.
    #[test]
    fn changes_are_seen() {
        let (own, slow) = (bot(1.0), bot(2.0));
        let judge = judge(&own);
        let habit = judge.own().expect("it moves");
        let rules = || Turning::pair(None, 1000.0);
        let same = judge.changed(|_| (), rules, None).expect("it moves");
        let other = judge
            .changed(|bot| *bot = slow, rules, None)
            .expect("it moves");
        assert_eq!(same.gap(&habit), 0.0);
        assert!(other.gap(&habit) > 0.5, "{habit:?} {other:?}");
        assert_eq!(other.gap(&habit), habit.gap(&other));
    }

    /// A bot that keeps another distance looks faster if it is closer.
    #[test]
    fn distances_are_judged() {
        let mut own = bot(1.0);
        let pattern = &mut own.patterns[0].value;
        pattern.forward = pattern.sideways;
        pattern.distance = Some(Range::new(2500.0, 3000.0));
        let judge = judge(&own);
        let rules = || Turning::pair(None, 1000.0);
        let speed = |ends: Range| {
            let sweep = Sweep {
                ends,
                chance: 0.0,
                pause: Range::default(),
            };
            let habit = judge.changed(|_| (), rules, Some(sweep));
            habit.expect("it moves").0[2]
        };
        let [far, near] = [2500.0, 1000.0].map(|min| speed(Range::new(min, min + 100.0)));
        assert!(near > 1.5 * far, "{near} {far}");
    }

    /// Others that push a bot back make it faster than it gets by itself, and are part of what a result depends on.
    #[test]
    fn helpers_push_the_judged_bot() {
        let own = bot(1.0);
        let mut map = map(&[]);
        let place = map.spawn_groups[0].areas[0].position;
        let kinds = [-1.0, 1.0].map(|side| {
            let name = format!("Helper {side}");
            map.spawn_groups.push(SpawnGroup {
                path: None,
                bots: vec![name.clone()],
                areas: vec![Area {
                    position: place + Point::new(0.0, side * 1200.0, 0.0),
                    ..Area::default()
                }],
            });
            let mut helper = runner();
            helper.character.movement.speed = 0.0;
            helper.pushes = vec![Push {
                up: 0.0,
                aside: Range::new(200_000.0, 200_000.0),
                reach: 700.0,
            }];
            BotKind {
                name,
                weight: 1.0,
                profile: Some(Sourced::unsourced(helper)),
            }
        });
        let obstacles = Obstacles::of(&map);
        let look = |pushers: Pushers| {
            let room = Room {
                map: &map,
                obstacles: &obstacles,
                pushers,
            };
            let judge = Judge::all("Bot", &own, &[&own.patterns[0].value], &room).remove(0);
            (judge.own().expect("it moves"), format!("{judge:?}"))
        };
        let (free, name) = look(Pushers::default());
        let (pushed, other) = look(Pushers::of("Bot", &kinds, &map, &obstacles));
        assert!(pushed.0[2] > 1.2 * free.0[2], "{free:?} {pushed:?}");
        assert_ne!(name, other);
    }

    /// Results for other maps are not mixed up.
    #[test]
    fn judges_differ_between_maps() {
        let bot = bot(1.0);
        let one = judge(&bot);
        let mut other = map(&[]);
        other.solids[0].size.x += 1.0;
        let room = Room {
            map: &other,
            obstacles: &Obstacles::of(&other),
            pushers: Pushers::default(),
        };
        let others = Judge::all("Bot", &bot, &[&bot.patterns[0].value], &room);
        assert_ne!(format!("{one:?}"), format!("{:?}", others[0]));
        assert_eq!(format!("{one:?}"), format!("{:?}", judge(&bot)));
    }
}
