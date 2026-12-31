//! What the player shoots that flies (`AB_Projectile`, docs/app.md).

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

use super::Hands;
use super::ground::{Ground, Mark};
use crate::SIMULATION;
use crate::session::blast::Blast;
use crate::stage::customs::Toss;
use crate::stage::{Blow, numbers};
use geometry::space::Point;
use physics::ground::Way;
use physics::obstacles::Capsule;
use physics::walls::Rule;

/// A ball in the air.
#[derive(Debug, Clone, Copy)]
pub(super) struct Ball {
    /// The number of the weapon that it came from.
    arm: usize,
    /// How it flies.
    toss: Toss,
    /// Where it is.
    place: Point,
    /// Its speed.
    speed: Point,
}

/// How the way of a ball ends.
enum End {
    /// It meets a bot, after a way in this frame. The number is how far its middle is from the place that it hits.
    Bot(Mark, Point, f64),
    /// It meets something else.
    Wall,
    /// A bot with a model moves into it and notices that. The game then knows neither the bot nor the place.
    Met,
    /// It leaves the world.
    Lost,
}

impl Ball {
    /// Returns its place and its radius.
    pub(super) fn seen(&self) -> [f32; 4] {
        let [x, y, z] = numbers(self.place);
        [x, y, z, self.toss.radius as f32]
    }

    /// Returns its body.
    fn body(&self) -> Capsule {
        Capsule::upright(self.place, [self.toss.radius; 2])
    }

    /// Tells whether it leaves the world, whose middle is that of the map (0x142ba8a50).
    fn is_lost(&self) -> bool {
        let far = SIMULATION.session_fire.world - self.toss.radius;
        self.place.z < SIMULATION.session_fire.floor
            || self.place.axes().iter().any(|part| part.abs() > far)
    }

    /// Returns its speed at the end of a frame. Gravity never makes it faster than it was at first (`UserConstructionScript` 603 to 772,
    /// 0x142ba0a30, 0x142ba9d00).
    fn pulled(&self, frame: f64) -> Point {
        let speed = self.speed - Point::new(0.0, 0.0, self.toss.gravity * frame);
        let most = self.toss.speed;
        if most > 0.0 && speed.length() > most {
            speed.unit() * most
        } else {
            speed
        }
    }

    /// Tells whether a bot has noticed that it touches it.
    fn is_met<R: Rule>(&self, ground: &Ground<R>) -> bool {
        ground.is_noticed(self.place, self.toss.radius)
    }

    /// Flies for a frame, and tells how its way ends if it does (`AB_Projectile` 5928). It hits a bot that has moved into it since the last one where it is (0x142b8f901 to 0x142b8f914).
    fn fly<R: Rule>(&mut self, ground: &Ground<R>) -> Option<End> {
        let radius = self.toss.radius;
        if self.is_met(ground) {
            return Some(End::Met);
        }
        let frame = ground.stage.beat;
        let speed = self.pulled(frame);
        let way = self.speed * frame + (speed - self.speed) * (frame / 2.0);
        self.speed = speed;
        let far = way.length();
        if far <= 0.0 {
            return None;
        }
        if let Some(mark) = ground.touched(self.place, way.unit(), radius) {
            let way = mark.place - self.place;
            return Some(End::Bot(mark, way, way.length()));
        }
        let wall = ground.walls[1]
            .first_stop(&self.body(), way)
            .map(|(part, _)| part * far);
        let hit = ground.sweep(self.place, way.unit(), radius, wall.unwrap_or(far));
        let end = hit.map(|(far, _)| far).or(wall).unwrap_or(far);
        let from = self.place;
        self.place = from + way.unit() * end;
        match hit {
            Some((_, mark)) => Some(End::Bot(mark, mark.place - from, radius)),
            None if wall.is_some() => Some(End::Wall),
            None => self.is_lost().then_some(End::Lost),
        }
    }
}

impl<'a> Hands<'a> {
    /// Shoots a ball from beside the camera to the place that the middle of the view shows (`AB_C_Trainer` 9748 to 11159). Without a speed, it crawls
    /// (0x142bb1569). One that begins in a wall is gone at once. One that begins in a bot hits that at once, but the game knows no place of such a hit, so the
    /// push has no direction, and the explosion is in the middle of the map (0x142b78780, 0x142b9fc20).
    pub(super) fn throw<R: Rule>(&mut self, toss: Toss, to: Point, ground: &mut Ground<'_, 'a, R>) {
        let [ahead, right, up] = self.axes();
        let [far, aside, high] = SIMULATION.session_hands.muzzle;
        let from = self.camera.place + ahead * far + right * aside + up * high;
        let ball = Ball {
            arm: self.arm,
            toss,
            place: from,
            speed: (to - from).unit()
                * if toss.speed > 0.0 {
                    toss.speed
                } else {
                    SIMULATION.session_hands.crawl
                },
        };
        if ground.walls[1].exits(ball.body()).next().is_some() {
            let way = Way {
                capsule: ball.body(),
                step: Point::default(),
            };
            ground.stage.end_ball(&way);
            self.miss(ground);
        } else if let Some(mark) = ground.begun(from, toss.radius) {
            self.ram(&ball, &mark, (Point::default(), 0.0), ground);
            self.burst(&ball, (Point::default(), Some(mark.slot)), ground);
        } else {
            self.balls.extend([ball]);
        }
    }

    /// Hits a bot with a ball, and then pushes it along a way. The push is that of the weapon that shot the ball, and gets smaller with a distance (`AB_Projectile`
    /// 3042 to 3313 and 5214 to 5720).
    fn ram<R: Rule>(
        &mut self,
        ball: &Ball,
        mark: &Mark,
        (way, far): (Point, f64),
        ground: &mut Ground<'_, 'a, R>,
    ) {
        self.strike(mark, ground);
        let blow = Blow {
            way,
            arm: ball.arm,
            flies: true,
            share: share(&ball.toss, far),
            at: ground.at,
        };
        ground.stage.shove(mark.slot, mark.number, &blow);
    }

    /// Lets the balls that have not flown in this frame do so, up to a place of the list. A new one flies in the frame of its shot already
    /// (0x142d5faf0, 0x143076260).
    pub(super) fn fly<R: Rule>(&mut self, until: usize, ground: &mut Ground<'_, 'a, R>) {
        for _ in self.flown..until {
            let last = self.balls[self.flown];
            match self.balls[self.flown].fly(ground) {
                Some(end) => {
                    let ball = self.balls.remove(self.flown);
                    let way = Way {
                        capsule: last.body(),
                        step: ball.place - last.place,
                    };
                    if matches!(end, End::Wall) {
                        ground.stage.end_ball(&way);
                    }
                    self.land(&ball, &end, ground);
                }
                None => self.flown += 1,
            }
        }
    }

    /// Ends the balls of which a bot has noticed that it has moved into them since they flew.
    pub(super) fn collide<R: Rule>(&mut self, ground: &mut Ground<'_, 'a, R>) {
        let mut index = 0;
        while index < self.flown {
            if self.balls[index].is_met(ground) {
                let ball = self.balls.remove(index);
                self.flown -= 1;
                self.land(&ball, &End::Met, ground);
            } else {
                index += 1;
            }
        }
    }

    /// Does what a ball does at the end of its way (`AB_Projectile` 2479 to 7258).
    fn land<R: Rule>(&mut self, ball: &Ball, end: &End, ground: &mut Ground<'_, 'a, R>) {
        match end {
            End::Bot(mark, way, far) => {
                self.ram(ball, mark, (*way, *far), ground);
                self.burst(ball, (ball.place, Some(mark.slot)), ground);
            }
            End::Met => {
                self.miss(ground);
                self.burst(ball, (Point::default(), None), ground);
            }
            End::Wall => self.miss(ground),
            End::Lost => {}
        }
    }

    /// Lets a ball explode at a place, which hits every bot that it finds besides one (`AB_Projectile` 3363 to 5771). It looks for all of them first (4135 to 4294), so one that the death of
    /// another one takes away is still hit.
    fn burst<R: Rule>(
        &mut self,
        ball: &Ball,
        (place, own): (Point, Option<usize>),
        ground: &mut Ground<'_, 'a, R>,
    ) {
        let blast = Blast {
            middle: place,
            radius: ball.toss.splash,
        };
        if blast.radius <= 0.0 || !blast.goes_off(ground.stage, ground.walls[0]) {
            return;
        }
        let mut caught = std::mem::take(&mut self.caught);
        caught.clear();
        let slots = (0..ground.stage.slots.len()).filter(|slot| Some(*slot) != own);
        caught.extend(slots.filter_map(|slot| {
            let found = blast.finds(ground.stage, slot)?;
            ground.found(slot, found)
        }));
        for mark in &caught {
            let way = mark.place - place;
            self.ram(ball, mark, (way, way.length()), ground);
        }
        self.caught = caught;
    }
}

/// Returns a distance as a part of the radius of an explosion, or 0 without one (`AB_Projectile` `ApplyKnockback` 266).
fn share(toss: &Toss, far: f64) -> f64 {
    if toss.splash == 0.0 {
        0.0
    } else {
        far / toss.splash
    }
}

#[cfg(test)]
mod tests;
