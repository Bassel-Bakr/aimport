//! Begins a run again that somebody plays, with all that its game keeps of the last one (docs/app.md).

use super::crew::{Band, Guard};
use super::hands::Hands;
use super::hands::ground::{Ground, Past};
use super::{Fire, suffer};
use crate::stage::Stage;
use crate::stage::fields::Came;
use crate::zones::hero::Hero;
use physics::obstacles::Obstacles;
use physics::walls::Rule;

/// All that a run consists of.
pub(super) struct Cast<'x, 'a, 'b, R> {
    /// The bots and the rules.
    pub stage: &'x mut Stage<'a, R>,
    /// The player, if there is one.
    pub hero: Option<&'x mut Hero<'b>>,
    /// The weapons of bots.
    pub fire: &'x mut Fire<'a>,
    /// The weapon of the player, if there is one.
    pub hands: Option<&'x mut Hands<'a>>,
    /// What stops rays, and what ends the way of balls.
    pub walls: [&'a Obstacles; 2],
}

impl<'a, R: Rule> Cast<'_, 'a, '_, R> {
    /// Begins the run again in a frame between two moments, in a game with its own speed. The game does that before anybody moves in that frame, and all but the player already live in it (`RestartSession`
    /// 7080 to 8482 in `T_HUD`). The player takes the step of that frame once somebody knows the keys for it, like in a first run. Returns where everybody is then.
    pub(super) fn begin_anew(mut self, [now, end]: [f64; 2], speed: f64) -> Past {
        self.stage.open(now + self.stage.beat);
        self.put_back(end);
        self.stage.begin_clock(speed);
        self.stage.restart(end);
        let mut past = Past::new(self.stage, self.hero.as_deref(), end);
        self.live(&mut past, [now, end]);
        past
    }

    /// Gives the player the first weapon and a new place, where the things of the map do what they do there.
    fn put_back(&mut self, now: f64) {
        let Self {
            stage, hero, hands, ..
        } = self;
        let is_halted = stage.forget(now);
        if let Some((hands, gun)) = hands.as_mut().zip(stage.firearm()) {
            hands.begin_anew(gun, stage.arm, is_halted, stage.beat);
        }
        if let Some(hero) = hero {
            hero.restart(now);
            let pushes = hero.drop_pushes();
            stage.meet(hero, Came::Appears, now);
            hero.keep_pushes(pushes);
            stage.face(hero);
            stage.admit(hero);
        }
    }

    /// Lets all bots that are still there, all that flies and all timers live for the frame, and the spawner and the events begin in it.
    fn live(&mut self, past: &mut Past, [now, end]: [f64; 2]) {
        let walls = self.walls;
        let Self {
            stage,
            hero,
            fire,
            hands,
            ..
        } = self;
        stage.glide();
        stage.hurry(now);
        stage.grow(now);
        if let Some(hero) = hero {
            suffer(stage, fire, hero);
            fire.go_on(stage, hero);
        }
        let mut band = Band {
            guard: Guard {
                hero: hero.as_deref_mut(),
                fire,
            },
            hands: hands.as_deref_mut(),
            past,
            walls,
            times: [now, 0.0],
        };
        stage.step(now, None, &mut band);
        stage.end_moves();
        if let Some(hero) = hero {
            suffer(stage, fire, hero);
            fire.pass(stage, hero);
            fire.ends().for_each(|way| stage.end_ball(&way));
            stage.look_at_deaths(hero.deaths - hero.falls);
        }
        past.rewrite(stage, hero.as_deref(), end);
        if let Some((hands, hero)) = hands.as_mut().zip(hero.as_mut()) {
            let mut ground = Ground {
                stage,
                walls,
                past,
                times: [end; 2],
                at: now,
                seen: end,
            };
            hands.follow(hero);
            hands.soar(hero, &mut ground);
        }
        let mut band = Band {
            guard: Guard {
                hero: hero.as_deref_mut(),
                fire,
            },
            hands: hands.as_deref_mut(),
            past,
            walls,
            times: [now, 0.0],
        };
        stage.fill(end, &mut band);
        stage.look_at_clock();
        stage.glide_on();
    }
}
