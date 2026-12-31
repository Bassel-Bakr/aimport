//! A run of a scenario that somebody plays (docs/app.md).
//!
//! The page tells what the player does until some time and what the player sees then, and gets back where everything is in each frame until
//! that time. Times are real seconds.

use crate::SIMULATION;
use contracts::run::{Key, Moment, Seen, Talk, Turn};
use geometry::maths::Maths;
/// Begins a run again.
mod anew;
/// What explosions find.
mod blast;
/// What the timers of the player and of the weapons of bots do.
mod crew;
mod fire;
mod hands;
mod shapes;

use std::pin::pin;
use std::task::{Context, Poll, Waker};

use crate::course::Course;
use crate::stage::alarms::Crew;
use crate::stage::fields::Came;
use crate::stage::{Stage, numbers};
use crate::zones::acts::Ask;
use crate::zones::hero::{Hero, Keys, Stand};
use contracts::run::Shot;

use anew::Cast;
use crew::Band;
pub(crate) use crew::Guard;
use hands::Hands;
use hands::ground::{Ground, Past};
use physics::PHYSICS;
use physics::obstacles::Obstacles;
use physics::walls::Rule;

pub use fire::Fire;

/// Does something that never has to wait, and returns nothing if it would have to.
pub fn finish<T>(work: impl Future<Output = T>) -> Option<T> {
    match pin!(work).poll(&mut Context::from_waker(Waker::noop())) {
        Poll::Ready(result) => Some(result),
        Poll::Pending => None,
    }
}

/// Plays until the player ends it. The game has its own speed. The frames until the end of a turn, in whole pictures, share what it says of the mouse and the keys,
/// and each picture tells what has happened since the one before. If the player begins the run again, the world goes on from where it is, and all times count from there. That is not possible once the body of the
/// player has left the world, because the game then has nobody to begin with (`RestartSession` 7328 to 7393 in `T_HUD`).
pub async fn host<R: Rule>(
    mut stage: Stage<'_, R>,
    stand: Option<&Stand<'_>>,
    walls: [&Obstacles; 2],
    speed: f64,
    talk: &mut Talk<'_>,
) {
    let mut hero = stand.map(Hero::new);
    let beat = stage.beat;
    let mut fire = Fire::new(walls, stage.slots.len(), beat);
    let mut frame = 0;
    if let Some(hero) = &mut hero {
        stage.meet(hero, Came::Appears, 0.0);
        stage.face(hero);
        stage.admit(hero);
    }
    stage.begin_clock(speed);
    stage.fill(
        0.0,
        &mut Guard {
            hero: hero.as_mut(),
            fire: &mut fire,
        },
    );
    stage.look_at_clock();
    stage.glide_on();
    let gun = stage.firearm();
    let mut hands = gun
        .zip(hero.as_ref())
        .map(|(gun, hero)| Hands::new(gun, stage.arm, hero));
    let mut past = Past::new(&stage, hero.as_ref(), 0.0);
    let shots = hero
        .as_mut()
        .map(|hero| std::mem::take(fire.shots(&mut stage, hero)));
    let mut moments = vec![moment(
        &stage,
        hero.as_ref(),
        shots.unwrap_or_default(),
        0.0,
    )];
    let mut course = Course::default();
    let mut first = frame;
    while let Some(turn) = talk(std::mem::take(&mut moments)).await {
        if turn.restarts {
            if hero.as_ref().is_some_and(Hero::is_lost) {
                return;
            }
            let cast = Cast {
                stage: &mut stage,
                hero: hero.as_mut(),
                fire: &mut fire,
                hands: hands.as_mut(),
                walls,
            };
            let times = [frame, frame + 1].map(|frame| f64::from(frame) * beat);
            past = cast.begin_anew(times, speed);
            (frame, first) = (frame + 1, frame + 1);
            course = Course::default();
            let shots = hero
                .as_mut()
                .map(|hero| std::mem::take(fire.shots(&mut stage, hero)));
            let shots = shots.unwrap_or_default();
            moments.push(moment(&stage, hero.as_ref(), shots, 0.0));
            continue;
        }
        let begun = f64::from(first) * beat;
        let mut now = f64::from(frame) * beat;
        for hit in turn.hits.iter().filter(|hit| hit.damage >= 0.0) {
            let time =
                (hit.time * speed + begun).clamp((now - SIMULATION.session.longest).max(0.0), now);
            stage.hit(hit.slot, hit.number, hit.damage, time);
        }
        let has_sights = !stage.customs.is_some_and(|customs| customs.has_no_sights);
        course.hear(&turn);
        if let Some(hands) = &mut hands {
            if frame == first {
                hands.begin(course.now().view);
            }
            hands.hear(&turn);
        }
        let end = (turn.until * speed + begun).min(now + SIMULATION.session.longest * speed);
        while now < end && !stage.is_over() {
            let mut shots = Vec::new();
            let left = frames_until(frame, end, beat);
            for index in 0..stage.frames() {
                if stage.is_over() {
                    break;
                }
                let late = lag(&course, now - begun, speed);
                if let Some(hero) = hero.as_mut().filter(|_| frame == first) {
                    let before = now - beat;
                    let (keys, held) = hold(&course, &turn, has_sights);
                    let keys = hero.hear(keys, [false; 2]);
                    hero.hold();
                    move_hero(&mut stage, &mut fire, hero, (keys, held), before);
                    Guard {
                        hero: Some(hero),
                        fire: &mut fire,
                    }
                    .act(&mut stage, before);
                    past.rewrite(&stage, Some(hero), now);
                }
                course.step(left - index);
                let (mut keys, held) = hold(&course, &turn, has_sights);
                if let Some(hero) = &mut hero {
                    keys = hero.hear(
                        keys,
                        [Key::Crouch, Key::Sights].map(|key| presses(&course, key)),
                    );
                }
                stage.open(now + beat);
                if let Some((hands, hero)) = hands.as_mut().zip(hero.as_mut()) {
                    hands.follow(hero);
                    hands.touch(course.strokes(), [hero.can_crouch(), has_sights]);
                    let is_low = keys.crouches && hero.can_crouch();
                    let mut ground = Ground {
                        stage: &mut stage,
                        walls,
                        past: &past,
                        times: [now, now + beat],
                        at: now,
                        seen: now - late,
                    };
                    [keys.yaw, keys.pitch] =
                        hands.heed(([is_low, keys.aims], course.now().view), hero, &mut ground);
                }
                stage.hear(&Band {
                    guard: Guard {
                        hero: hero.as_mut(),
                        fire: &mut fire,
                    },
                    hands: hands.as_mut(),
                    past: &mut past,
                    walls,
                    times: [now, late],
                });
                stage.glide();
                stage.hurry(now);
                stage.grow(now);
                let begin = now;
                let late = lag(&course, now + beat - begun, speed);
                if let Some(hero) = &mut hero {
                    hero.hold();
                    suffer(&mut stage, &mut fire, hero);
                    fire.go_on(&mut stage, hero);
                    stage.look_at_deaths(hero.deaths - hero.falls);
                    move_hero(&mut stage, &mut fire, hero, (keys, held), now);
                }
                stage.step(
                    now,
                    None,
                    &mut Band {
                        guard: Guard {
                            hero: hero.as_mut(),
                            fire: &mut fire,
                        },
                        hands: hands.as_mut(),
                        past: &mut past,
                        walls,
                        times: [now, late],
                    },
                );
                frame += 1;
                now = f64::from(frame) * beat;
                stage.end_moves();
                if let Some(hero) = &mut hero {
                    suffer(&mut stage, &mut fire, hero);
                    fire.pass(&mut stage, hero);
                    fire.ends().for_each(|way| stage.end_ball(&way));
                    stage.look_at_deaths(hero.deaths - hero.falls);
                }
                past.rewrite(&stage, hero.as_ref(), now);
                if let Some((hands, hero)) = hands.as_mut().zip(hero.as_mut()) {
                    hands.follow(hero);
                    let mut ground = Ground {
                        stage: &mut stage,
                        walls,
                        past: &past,
                        times: [now; 2],
                        at: begin,
                        seen: now - late,
                    };
                    hands.soar(hero, &mut ground);
                }
                let deaths = hero.as_ref().map_or(0, |hero| hero.deaths);
                stage.end_by_kills(deaths);
                if let Some(hero) = &hero {
                    stage.admit(hero);
                    stage.tread(pace(hero), deaths);
                }
                stage.fill(
                    now,
                    &mut Band {
                        guard: Guard {
                            hero: hero.as_mut(),
                            fire: &mut fire,
                        },
                        hands: hands.as_mut(),
                        past: &mut past,
                        walls,
                        times: [begin, late],
                    },
                );
                if let Some(hero) = &mut hero {
                    shots.append(fire.shots(&mut stage, hero));
                    fire.ends().for_each(|way| stage.end_ball(&way));
                    stage.look_at_deaths(hero.deaths - hero.falls);
                }
                past.rewrite(&stage, hero.as_ref(), now);
                if let Some((hands, hero)) = hands.as_mut().zip(hero.as_mut()) {
                    hands.follow(hero);
                    let mut ground = Ground {
                        stage: &mut stage,
                        walls,
                        past: &past,
                        times: [now; 2],
                        at: begin,
                        seen: now - late,
                    };
                    hands.step(fire.punch(), &mut ground);
                }
                stage.hear(&Band {
                    guard: Guard {
                        hero: hero.as_mut(),
                        fire: &mut fire,
                    },
                    hands: hands.as_mut(),
                    past: &mut past,
                    walls,
                    times: [begin, late],
                });
                stage.glide_on();
                stage.end_by_kills(hero.as_ref().map_or(0, |hero| hero.deaths));
            }
            let mut moment = moment(&stage, hero.as_ref(), shots, (now - begun) / speed);
            if let Some(hands) = &mut hands {
                hands.tell(&mut moment);
            }
            moments.push(moment);
        }
    }
}

/// Returns how many frames of some seconds there are from this one until the end of the last picture that begins before a time.
fn frames_until(frame: u32, end: f64, beat: f64) -> usize {
    let every = (PHYSICS.clock.frame / beat).round() as usize;
    let begins = (frame..)
        .step_by(every)
        .map(|begin| f64::from(begin) * beat);
    begins.take_while(|begin| *begin < end).count() * every
}

/// Returns how long ago the player saw what is on the picture now, in seconds of the game.
fn lag(course: &Course, now: f64, speed: f64) -> f64 {
    (now - course.now().seen * speed).max(0.0)
}

/// Tells whether the player has pressed a key in this frame.
fn presses(course: &Course, key: Key) -> bool {
    course
        .strokes()
        .any(|stroke| stroke.is_down && stroke.key == key && stroke.index == 0)
}

/// Returns the keys that the player holds in this frame, and which of those that lead ahead, back, to the left and to the right.
fn hold(course: &Course, turn: &Turn, has_sights: bool) -> (Keys, [bool; 4]) {
    let [yaw, pitch] = course.now().view;
    let keys = Keys {
        yaw,
        pitch,
        ways: turn.keys.map(|way| way.clamp(-1.0, 1.0)),
        opposed: Default::default(),
        jumps: course.holds(Key::Jump, 0, turn.jumps),
        crouches: course.holds(Key::Crouch, 0, turn.crouches),
        blinks: course.holds(Key::Skill, 0, turn.blinks),
        pressed: [Key::Jump, Key::Skill].map(|key| presses(course, key)),
        aims: course.holds(Key::Sights, 0, turn.aims) && has_sights,
    };
    let all = turn.held.unwrap_or(keys.held());
    let held: [bool; 4] = std::array::from_fn(|index| course.holds(Key::Way, index, all[index]));
    let [ahead, back, left, right] = held;
    let ways = if held == all {
        keys.ways
    } else {
        [[ahead, back], [right, left]].map(|[to, from]| f64::from(to) - f64::from(from))
    };
    let opposed = [ahead && back, left && right];
    (
        Keys {
            ways,
            opposed,
            ..keys
        },
        held,
    )
}

/// Returns the speed of the player over the ground, and the full one.
fn pace(hero: &Hero) -> [f64; 2] {
    let speed = hero.speed();
    [speed.x.hypotenuse(speed.y), hero.top]
}

/// Lets the body of the player move for a frame that begins at a moment, with the keys that count and those that are held, before any bot does. A run begins with a key in the
/// controller, so the first of these frames comes before all timers begin (`AB_C_Trainer` 38371, docs/app.md).
fn move_hero<'a, R: Rule>(
    stage: &mut Stage<'a, R>,
    fire: &mut Fire<'_>,
    hero: &mut Hero<'_>,
    (keys, held): (Keys, [bool; 4]),
    now: f64,
) {
    stage.warn(hero);
    stage.tread(pace(hero), hero.deaths);
    stage.stride(held.map(|is_held| is_held && !hero.is_led()));
    let known = hero.known();
    hero.step(keys, now);
    stage.tally.heed((Ask::Points, hero.earn()));
    fire.meet(stage, hero);
    stage.meet(hero, Came::Moved, now + stage.beat);
    stage.nudge(hero, now);
    stage.face(hero);
    stage.tell_speed(hero.speed(), known);
    stage.heed(held.map(|is_held| is_held && hero.heeds_keys()));
    stage.admit(hero);
}

/// Hurts the player with what bots do at the end of their sizes. The bot is the cause of that, so a kill fills its rifle (AB_M_BOT L3554, AB_C_Trainer
/// L2332).
pub(crate) fn suffer<R: Rule>(stage: &mut Stage<'_, R>, fire: &mut Fire<'_>, hero: &mut Hero<'_>) {
    fire.mourn(stage);
    for place in 0..stage.blows.len() {
        let (index, damage) = stage.blows[place];
        if stage.hurt(hero, damage) {
            fire.reward(stage, index);
        }
    }
    stage.blows.clear();
}

/// Writes down where everything is at a time, and when the run ends. The score is that of the end once the run is over.
fn moment<R: Rule>(stage: &Stage<R>, hero: Option<&Hero>, shots: Vec<Shot>, time: f64) -> Moment {
    let bots = stage.slots.iter().map(|slot| {
        let bot = slot.bot.as_ref().filter(|bot| !bot.shell.is_hidden)?;
        let (middle, size) = bot.actor.seen();
        Some(Seen {
            number: bot.number,
            kind: bot.dress(),
            place: numbers(middle),
            size: size.map(|part| part as f32),
            turn: bot.actor.posture(),
            health: bot.actor.health() as f32,
        })
    });
    let points = stage.customs.and_then(|customs| customs.points.as_ref());
    Moment {
        time,
        blocks: stage.blocks().collect(),
        eyes: hero.map(|hero| numbers(hero.eyes())),
        ends: stage.ends(),
        ahead: hero.and_then(|hero| hero.view).map(numbers),
        deaths: hero.map_or(0, |hero| hero.deaths),
        health: hero.map_or(1.0, |hero| hero.health() as f32),
        arm: stage.arm,
        score: points.map(|points| stage.tally.score(points, stage.looked())),
        shots,
        bots: bots.collect(),
        view: None,
        volleys: Vec::new(),
        strikes: Vec::new(),
        counted: [0; 2],
        sums: None,
        ammo: None,
        balls: Vec::new(),
    }
}

#[cfg(test)]
mod tests;
