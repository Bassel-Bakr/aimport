//! What bots shoot that flies (`AB_Projectile`, `UGameplayStatics::SuggestProjectileVelocity` 0x142cb0b50,
//! `UProjectileMovementComponent` 0x142bbd360 and `UPrimitiveComponent::BeginComponentOverlap` 0x142b78780 of Aimbeast's program).

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

use super::Fire;
use crate::SIMULATION;
use crate::session::blast::Blast;
use crate::session::shapes::entry;
use crate::stage::customs::{Rifle, Toss};
use crate::stage::{Stage, numbers};
use crate::zones::hero::Hero;
use contracts::run::Shot;
use contracts::scenario::profiles::Hitbox;
use geometry::space::Point;
use physics::ground::Way;
use physics::obstacles::Capsule;
use physics::walls::Rule;

/// A ball in the air.
#[derive(Debug, Clone, Copy)]
pub(super) struct Ball {
    /// The place in the list of the bot that shot it.
    slot: usize,
    /// What it was shot with.
    rifle: Rifle,
    /// How it flies.
    toss: Toss,
    /// Where it is.
    place: Point,
    /// Its speed.
    speed: Point,
}

/// Where a ball meets the player.
struct Landing {
    /// The way until then.
    far: f64,
    /// The place on the body.
    place: Point,
}

impl Ball {
    /// Returns its body.
    fn body(&self) -> Capsule {
        Capsule::upright(self.place, [self.toss.radius; 2])
    }

    /// Tells whether it touches the player.
    fn touches(&self, hero: &Hero) -> bool {
        let far = (self.place - inside(self.place, hero)).length();
        far < hero.body().radius + self.toss.radius
    }

    /// Tells whether it leaves the world, whose middle is that of the map (0x142ba8a50).
    fn is_lost(&self) -> bool {
        let far = SIMULATION.session_fire.world - self.toss.radius;
        self.place.z < SIMULATION.session_fire.floor
            || self.place.axes().iter().any(|part| part.abs() > far)
    }
}

impl Fire<'_> {
    /// Shoots a ball at the player. If no way leads there with its speed, there is none (`AB_Projectile` 7310 to 8413). One that begins in a
    /// wall is gone at once, and one that begins in the player hurts without a push, because the game knows no place of that hit
    /// (0x142a34810, 0x142b9fc20).
    pub(super) fn toss<R: Rule>(
        &mut self,
        rifle: &Rifle,
        toss: Toss,
        (stage, slot, from): (&mut Stage<R>, usize, Point),
        hero: &mut Hero,
    ) {
        let far = (hero.place() - from).length();
        let time = if toss.predicts && toss.speed != 0.0 {
            far / toss.speed
        } else {
            0.0
        };
        let near = SIMULATION.session_fire.ball_near;
        let miss = SIMULATION.session_fire.ball_miss;
        let aside = self.aside(rifle.accuracy, near, miss);
        let to = hero.place() + hero.pace() * time + aside;
        let Some(speed) = suggested(to - from, toss.speed as f32, toss.pull as f32) else {
            return;
        };
        let ball = Ball {
            slot,
            rifle: *rifle,
            toss,
            place: from,
            speed: speed + Point::new(0.0, 0.0, toss.lift),
        };
        if self.hurdles.exits(ball.body()).next().is_some() {
            self.ends.extend([Way {
                capsule: ball.body(),
                step: Point::default(),
            }]);
            return;
        }
        if ball.touches(hero) {
            self.strike(&ball, Point::default(), stage, hero);
            return;
        }
        self.balls.extend([ball]);
    }

    /// Begins a frame. The balls that already fly come before all characters: their movement is in the same group as those of characters
    /// (0x142b75360), but waits for nothing, while a character waits for its controller (0x142bf2720).
    pub fn go_on<R: Rule>(&mut self, stage: &mut Stage<R>, hero: &mut Hero) {
        self.shots.clear();
        self.fly(0, stage, hero);
    }

    /// Notices that the player has moved, before any bot does, and maybe into balls.
    pub fn meet<R: Rule>(&mut self, stage: &mut Stage<R>, hero: &mut Hero) {
        self.collide(stage, hero);
        self.flown = self.balls.len();
    }

    /// Ends the balls into which the player has moved since they flew.
    pub(super) fn collide<R: Rule>(&mut self, stage: &mut Stage<R>, hero: &mut Hero) {
        for index in (0..self.balls.len()).rev() {
            let ball = self.balls[index];
            if !hero.is_lost() && ball.touches(hero) {
                self.burst(&ball, stage, hero);
                self.balls.swap_remove(index);
            }
        }
    }

    /// Lets the balls from a place of the list on fly for a frame. One that meets the player hurts them, and one that meets a wall is gone
    /// (`AB_Projectile` 5928). It flies through bots. A new one flies in the frame of its shot already (0x142d5faf0, 0x143076260).
    pub(super) fn fly<R: Rule>(&mut self, first: usize, stage: &mut Stage<R>, hero: &mut Hero) {
        let frame = self.beat;
        for index in (first..self.balls.len()).rev() {
            let ball = self.balls[index];
            if !hero.is_lost() && ball.touches(hero) {
                self.burst(&ball, stage, hero);
                self.balls.swap_remove(index);
                continue;
            }
            let speed = ball.speed - Point::new(0.0, 0.0, ball.toss.gravity * frame);
            let way = ball.speed * frame + (speed - ball.speed) * (frame / 2.0);
            let wall = self
                .hurdles
                .first_stop(&ball.body(), way)
                .map(|(part, _)| part * way.length());
            let landing = land(&ball, way, hero).filter(|_| !hero.is_lost());
            let landing = landing.filter(|it| wall.is_none_or(|wall| it.far < wall));
            let end = landing.as_ref().map(|it| it.far).or(wall);
            let next = end.map_or(ball.place + way, |far| ball.place + way.unit() * far);
            self.shots.extend([Shot {
                from: numbers(ball.place),
                to: numbers(next),
            }]);
            self.balls[index] = Ball {
                place: next,
                speed,
                ..ball
            };
            if let Some(landing) = &landing {
                let way = landing.place - ball.place;
                let push = away(way) * ball.toss.fade(ball.toss.radius);
                self.strike(&ball, push, stage, hero);
            }
            if end.is_some() && landing.is_none() {
                self.ends.extend([Way {
                    capsule: ball.body(),
                    step: next - ball.place,
                }]);
            }
            if end.is_some() || self.balls[index].is_lost() {
                self.balls.swap_remove(index);
            }
        }
    }

    /// Ends a ball that the player moves into. The game then takes the ball itself for what was hit, which hurts nobody, and
    /// lets it go off in the middle of the map (`AB_Projectile` 6671 to 6736 and 347 to 2464, 0x142b78d4f).
    fn burst<R: Rule>(&mut self, ball: &Ball, stage: &mut Stage<R>, hero: &mut Hero) {
        let blast = Blast {
            middle: Point::default(),
            radius: ball.toss.splash,
        };
        if let Some(found) = blast
            .body(&hero.capsule())
            .filter(|_| ball.toss.splash > 0.0)
        {
            self.strike(
                ball,
                away(found.place) * ball.toss.fade(found.place.length()),
                stage,
                hero,
            );
        }
    }

    /// Hurts the player with a ball, slows them down and pushes them (`AB_Projectile` 6750 to 7065).
    fn strike<R: Rule>(&mut self, ball: &Ball, push: Point, stage: &mut Stage<R>, hero: &mut Hero) {
        let blow = (&ball.rifle, ball.rifle.damage[0]);
        self.hurt(blow, (stage, ball.slot), push, hero);
        if let Some([factor, time]) = ball.rifle.slowdown {
            hero.slow(Some(factor));
            self.slows[ball.slot].begin_anew(time);
        }
    }
}

/// Returns the direction of a way, or nothing without one.
fn away(way: Point) -> Point {
    if way.length() > 0.0 {
        way.unit()
    } else {
        Point::default()
    }
}

/// Returns the place inside the body of the player that is as far from its surface everywhere as any other one and closest to a point.
fn inside(place: Point, hero: &Hero) -> Point {
    let body = hero.capsule();
    let long = (body.half - body.radius).max(0.0);
    body.middle + body.axis * (place - body.middle).dot(body.axis).clamp(-long, long)
}

/// Returns where a ball meets the body of the player on its way, if it does.
fn land(ball: &Ball, way: Point, hero: &Hero) -> Option<Landing> {
    let (body, middle) = (hero.body(), hero.middle());
    let radius = ball.toss.radius;
    let wide = Hitbox {
        radius: body.radius + radius,
        height: body.height + 2.0 * radius,
        ..body
    };
    let far = entry(hero.seen(ball.place - middle), hero.seen(way.unit()), &wide)
        .filter(|far| *far <= way.length())?;
    let end = ball.place + way.unit() * far;
    let inside = inside(end, hero);
    Some(Landing {
        far,
        place: inside + (end - inside).unit() * body.radius,
    })
}

/// Returns the speed that something needs at first to get to a place, on the lower one of the two ways, if any leads there (0x142cb0b50).
/// The game reckons with small numbers, and what they leave out counts: without gravity, its ball flies level, whatever is above or below.
fn suggested(way: Point, speed: f32, pull: f32) -> Option<Point> {
    let [x, y, up] = way.axes().map(|part| part as f32);
    let square = x * x + y * y;
    let whole = speed * speed;
    let inside = whole * whole - ((up + up) * whole + square * pull) * pull;
    if inside.is_nan() || inside < 0.0 {
        return None;
    }
    let part = 1.0 / (pull * square.sqrt());
    let steep = (whole + inside.sqrt()) * part;
    let flat = (whole - inside.sqrt()) * part;
    let level = |slope: f32| whole / (slope * slope + 1.0);
    let (first, second) = (level(steep), level(flat));
    let slope = if first > second { steep } else { flat };
    let along = first.max(second);
    let height = (whole - along).sqrt() * if slope == 0.0 { 0.0 } else { slope.signum() };
    let share = if square > 0.0 {
        (along / square).sqrt()
    } else {
        0.0
    };
    let all = Point::from([x * share, y * share, height].map(f64::from));
    all.length().is_finite().then_some(all)
}
