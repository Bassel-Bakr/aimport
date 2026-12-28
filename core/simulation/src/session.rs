//! A run of a scenario that somebody plays (docs/app.md).
//!
//! The page tells what the player does until some time, and gets back where everything is in each frame until
//! then. It decides itself what the shots hit, because it knows what the player saw. Times are real seconds.

use crate::SIMULATION;
use contracts::run::{Moment, Seen, Talk};
use physics::PHYSICS;
mod fire;

use std::pin::pin;
use std::task::{Context, Poll, Waker};

use crate::stage::{Stage, numbers};
use crate::zones::hero::{Hero, Keys, Stand};
use contracts::run::Shot;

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

/// Plays until the player ends it. The game has its own speed.
pub async fn host<R: Rule>(
    mut stage: Stage<'_, R>,
    stand: Option<&Stand<'_>>,
    screens: &Obstacles,
    speed: f64,
    talk: &mut Talk<'_>,
) {
    let mut hero = stand.map(Hero::new);
    let mut fire = Fire::new(screens, stage.slots.len());
    let mut frame = 0;
    if let Some(hero) = &hero {
        stage.face(hero.middle());
    }
    stage.fill(0.0);
    let mut moments = vec![moment(&stage, hero.as_ref(), Vec::new(), 0.0)];
    while let Some(turn) = talk(std::mem::take(&mut moments)).await {
        let mut now = f64::from(frame) * PHYSICS.clock.frame;
        for hit in turn.hits.iter().filter(|hit| hit.damage >= 0.0) {
            let time = (hit.time * speed).clamp((now - SIMULATION.session.longest).max(0.0), now);
            stage.hit(hit.slot, hit.number, hit.damage, time);
        }
        let keys = Keys {
            yaw: turn.yaw,
            ways: turn.keys.map(|way| way.clamp(-1.0, 1.0)),
            jumps: turn.jumps,
        };
        let end = (turn.until * speed).min(now + SIMULATION.session.longest * speed);
        while now < end {
            if let Some(hero) = &mut hero {
                hero.step(keys, now);
                stage.face(hero.middle());
            }
            stage.step(now, None);
            frame += 1;
            now = f64::from(frame) * PHYSICS.clock.frame;
            stage.fill(now);
            let shots = hero
                .as_mut()
                .map(|hero| fire.step(&stage, hero, now).collect());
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

#[cfg(test)]
mod tests;
