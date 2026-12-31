//! The weapon in the hands of the player, which shoots while its key is held (`AB_C_Trainer`, docs/app.md).
//!
//! The page tells which keys are held and where the mouse looks, and gets back the view, the shots and what they have hit.

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

mod balls;
mod flinch;
pub(super) mod ground;
mod shake;

use crate::SIMULATION;
use crate::stage::Blow;
use crate::stage::alarms::end;
use crate::stage::firearms::{Firearm, Mode, Refill};
use crate::stage::{Stage, numbers};
use crate::zones::acts::Ask;
use crate::zones::hero::Hero;
use crate::zones::reels::Reel;
use balls::Ball;
use contracts::run::{Key, Moment, Shot, Strike, Stroke, Turn, View};
use flinch::Flinch;
use geometry::maths::Maths;
use geometry::space::{Point, Rotation};
use ground::{Ground, Mark};
use logic::beats::{Delay, Timer, Watch};
use physics::heights::dice::Dice;
use physics::walls::Rule;
use shake::Shake;
use std::f64::consts::TAU;

/// The camera of the player, from which all shots come.
#[derive(Debug, Clone, Copy)]
struct Camera {
    /// Where it is.
    place: Point,
    /// How far the player looks to the right of the x axis and up, in degrees.
    look: [f64; 2],
    /// How far up it is turned itself, in degrees. That follows the view only after the delays of a frame (0x142cb2840), while the body
    /// turns it to the side at once (0x142e935b0).
    tilt: f64,
    /// How far it is turned to its right side, in degrees, which only a spawn point does.
    roll: f64,
    /// How the body turns it besides that, until its arm follows the view again.
    stray: Rotation,
    /// How fast the player is.
    speed: f64,
    /// Whether the player crouches, and whether the player aims down the sights.
    stance: [bool; 2],
}

impl Camera {
    /// Returns the place of its stance in a list.
    fn row(&self) -> [usize; 2] {
        self.stance.map(usize::from)
    }
}

/// The player presses the key for shooting or lets go of it.
#[derive(Debug, Clone, Copy)]
struct Press {
    /// Whether the player crouched then, and whether the player aimed down the sights. Otherwise that is as in the frame.
    stance: Option<[bool; 2]>,
    /// Whether the player presses the key. Otherwise the player lets go of it.
    is_down: bool,
}

/// The last ray of the weapon. The game keeps it in the weapon, so a shot inside of a shot leaves its own ray for the push of the outer one (0x14151fcb6).
#[derive(Debug, Clone, Copy, Default)]
struct Ray {
    /// The way from its begin to the place that it has hit. Without one, that place is 0, 0, 0.
    way: Point,
    /// The place and the number of the last bot that it was about.
    target: Option<(usize, u64)>,
}

/// What the player does with the weapon.
pub(super) struct Hands<'a> {
    /// The number of the weapon.
    arm: usize,
    /// The weapon that the player has now. An event can change it in the middle of a shot, and all that comes after that in the same shot belongs to the new
    /// one (`Override Weapon`).
    gun: &'a Firearm,
    /// Whether the key is held.
    is_held: bool,
    /// Whether a click can shoot (`CanFire?`).
    can_fire: bool,
    /// After which it can again: a shot of a weapon that goes on, and one of a weapon that shoots once (12779).
    rests: [Delay; 2],
    /// The clock of the game.
    watch: Watch,
    /// The timer that goes on shooting (`Full Auto Timer`).
    timer: Timer,
    /// The number of the present bullet of a weapon that shoots once, and that of the present place of a pattern. A shot inside of a shot has the same
    /// numbers, because the game keeps them in the weapon (21940 and 22188).
    present: (i32, usize),
    /// The last ray.
    ray: Ray,
    /// The bullets of a burst so far, and what the next one waits for.
    burst: (u32, Delay),
    /// The bullets that are gone from the magazine.
    used: i32,
    /// Whether it reloads.
    is_loading: bool,
    /// Whether the game has destroyed the player. Then only the balls go on, and still push bots, but nobody counts what they hit: the engine calls nothing of
    /// something that is destroyed (0x14151f13d).
    is_gone: bool,
    /// The time line for that (`Reload_TL`).
    loading: Reel,
    /// How shots turn the view.
    shake: Shake,
    /// Where the mouse looks.
    mouse: [f64; 2],
    /// Whether the player has crouched last, and whether the player has aimed down the sights.
    stance: [bool; 2],
    /// Whether the key was held at the last picture.
    was_held: bool,
    /// Whether it has not heard of any key yet.
    is_new: bool,
    /// What the key has done since the last frame, in its order.
    presses: Vec<Press>,
    /// How far the view is off the mouse.
    offset: [f64; 2],
    /// How hits of bots turn the view.
    flinch: Flinch,
    /// Whether the time lines for that and for reloading have run in this frame.
    have_run: [bool; 2],
    /// The camera as shots see it now.
    camera: Camera,
    /// How far a bullet flies off the middle of the view, if each place of a shot has its own way (`RecoilOffset`).
    aside: Point,
    /// The lives of the player that are over.
    deaths: u32,
    /// The rays of this frame.
    shots: Vec<Shot>,
    /// What has been hit in this frame.
    strikes: Vec<Strike>,
    /// How many shots have counted since the begin, and how many of them as hits.
    counted: [u32; 2],
    /// What flies.
    balls: Vec<Ball>,
    /// The bots that an explosion has found, in the order in which it hits them.
    caught: Vec<Mark>,
    /// How many of them have flown in this frame already, from the begin of the list.
    flown: usize,
    /// The chance for everything.
    dice: Dice,
}

impl<'a> Hands<'a> {
    /// Begins a run with a weapon.
    pub(super) fn new(gun: &'a Firearm, arm: usize, hero: &Hero) -> Self {
        Self {
            arm,
            gun,
            is_held: false,
            can_fire: true,
            rests: [Delay::default(); 2],
            watch: Watch::default(),
            timer: Timer::new(),
            present: (0, 0),
            ray: Ray::default(),
            burst: (0, Delay::default()),
            used: 0,
            is_loading: false,
            is_gone: false,
            loading: Reel::new(1.0),
            shake: Shake::new(&gun.recoil),
            mouse: [0.0; 2],
            stance: [false; 2],
            was_held: false,
            is_new: true,
            presses: Vec::new(),
            offset: [0.0; 2],
            flinch: Flinch::new(),
            have_run: [false; 2],
            camera: Camera {
                place: hero.eyes(),
                look: [0.0; 2],
                tilt: 0.0,
                roll: level(hero.tilt),
                stray: Rotation::default(),
                speed: 0.0,
                stance: [false; 2],
            },
            aside: Point::default(),
            deaths: 0,
            shots: Vec::new(),
            strikes: Vec::new(),
            counted: [0; 2],
            balls: Vec::new(),
            caught: Vec::new(),
            flown: 0,
            dice: Dice(1),
        }
    }

    /// Looks where the mouse does at the begin of the run.
    pub(super) fn begin(&mut self, mouse: [f64; 2]) {
        self.mouse = mouse.map(f64::to_degrees);
        self.camera.look = self.mouse;
        self.camera.tilt = self.mouse[1];
    }

    /// Begins the next run with a weapon that the player has then, in a frame of some seconds. The end of the last run may have stopped the timer of the one before. The magazine is full and the recoil is gone, but what
    /// a click and a burst wait for goes on, and so does all that flies (`Reset Weapon If Overwritten` 0 to 4306, `ResetStats` 643, `ForceStopFire` 33110). A key that is still held
    /// only sets the timer anew that already runs (3551 to 3704).
    pub(super) fn begin_anew(&mut self, gun: &'a Firearm, arm: usize, is_halted: bool, beat: f64) {
        self.watch.pass(beat);
        if is_halted {
            self.timer.clear();
        }
        if arm != self.arm {
            (self.arm, self.gun) = (arm, gun);
            self.shake.take(&gun.recoil);
            match (self.timer.runs(), gun.mode == Some(Mode::Auto)) {
                (true, true) => self.timer.set(&self.watch, gun.interval),
                (true, false) => self.let_go(),
                (false, _) => {}
            }
        }
        self.shake.forget();
        self.shake.turn();
        self.fill();
        (self.deaths, self.counted, self.offset) = (0, [0; 2], [0.0; 2]);
        (self.is_new, self.flown) = (true, 0);
        self.shots.clear();
        self.strikes.clear();
    }

    /// Hears whether the key for shooting is held until a picture, if no stroke says when that began. The game only hears presses, so a button that the player
    /// has held since before the run only counts for a weapon that goes on by itself, which shoots since then (`InpActEvt_Fire` 62342 to 32604).
    pub(super) fn hear(&mut self, turn: &Turn) {
        let is_early = std::mem::take(&mut self.is_new) && self.gun.mode != Some(Mode::Auto);
        let is_told = turn.strokes.iter().any(|stroke| stroke.key == Key::Fire);
        if !is_told && turn.fires != self.was_held {
            if is_early {
                self.is_held = true;
            } else {
                self.press(None, turn.fires);
            }
        }
        self.was_held = turn.fires;
    }

    /// Notes what the player presses or lets go of in a frame. A click counts with the stance that the keys before it have led to, because the game handles keys
    /// in the order in which they were pressed (0x142a1e340). It also tells whether the player can crouch and aim down the sights.
    pub(super) fn touch(
        &mut self,
        strokes: impl Iterator<Item = Stroke>,
        [can_crouch, can_aim]: [bool; 2],
    ) {
        for stroke in strokes {
            match stroke.key {
                Key::Crouch => self.stance[0] = stroke.is_down && can_crouch,
                Key::Sights => self.stance[1] = stroke.is_down && can_aim,
                Key::Fire => self.press(Some(self.stance), stroke.is_down),
                _ => {}
            }
        }
    }

    /// Notes what the key for shooting does in a stance.
    fn press(&mut self, stance: Option<[bool; 2]>, is_down: bool) {
        self.presses.extend([Press { stance, is_down }]);
    }

    /// Hears that a hit of a bot turns the view up, so far in degrees for a frame at the end and for so long.
    pub(super) fn flinch(&mut self, punch: [f64; 2]) {
        self.flinch.hear(punch);
    }

    /// Hears that a bullet has hit a bot, or that a kill came from it (68525, 78795).
    fn refill(&mut self, is_kill: bool) {
        match self.gun.refills[usize::from(is_kill)] {
            Refill::All => self.fill(),
            Refill::Some(count) if count > 0 && !self.gun.is_endless => {
                self.loading.stop();
                self.used = (self.used - count).max(0);
                self.is_loading = false;
            }
            Refill::Some(_) => {}
        }
    }

    /// Fills the magazine at once (68731).
    fn fill(&mut self) {
        self.loading.stop();
        self.used = 0;
        self.is_loading = false;
    }

    /// Begins a frame with the keys, then turns the view (0x142f18700), and then lets the time lines run and the balls fly that already do, which come
    /// before the movement (0x142bf2720, 0x142b75360). Returns where the player looks. The stance tells whether the player crouches and whether the player aims
    /// down the sights, and the mouse is where it leads the view in this frame. If something has changed the weapon at the end of the last frame, the new one
    /// counts from then on.
    pub(super) fn heed<R: Rule>(
        &mut self,
        (stance, mouse): ([bool; 2], [f64; 2]),
        hero: &Hero,
        ground: &mut Ground<'_, 'a, R>,
    ) -> [f64; 2] {
        if self.is_gone {
            self.flown = 0;
            self.fly(self.balls.len(), ground);
            return self.camera.look.map(f64::to_radians);
        }
        self.switch(ground);
        let frame = ground.stage.beat;
        self.watch.pass(frame);
        let tilt = self.camera.look[1];
        let old = self.balls.len();
        self.flown = 0;
        self.have_run = [false; 2];
        self.shake.begin();
        self.handle(stance, ground);
        self.stance = stance;
        let mouse = mouse.map(f64::to_degrees);
        let whole = SIMULATION.session_hands.circle;
        let right = mouse[0] - self.mouse[0];
        let right = right - (right / whole).round() * whole;
        let way = [right, mouse[1] - self.mouse[1]];
        self.mouse = mouse;
        if self.gun.recoil.is_on {
            self.shake.heed(way, frame);
        }
        let turn = self.shake.turn();
        let up = level(mouse[1] + self.offset[1] + turn[1] + self.flinch.turn());
        self.offset = [self.offset[0] + turn[0], up - mouse[1]];
        self.camera = Camera {
            place: ground.past.eyes(ground.seen),
            look: [mouse[0] + self.offset[0], up],
            tilt,
            stray: hero.stray(mouse[0] + self.offset[0], true),
            stance,
            ..self.camera
        };
        self.play(ground);
        self.fly(old, ground);
        self.camera.look.map(f64::to_radians)
    }

    /// Does what the key for shooting has done since the last frame, press by press (62315 and 59946).
    fn handle<R: Rule>(&mut self, now: [bool; 2], ground: &mut Ground<'_, 'a, R>) {
        for index in 0..self.presses.len() {
            let Press { stance, is_down } = self.presses[index];
            self.is_held = is_down;
            if is_down {
                self.look_back(stance.unwrap_or(now), ground);
                self.click(ground);
            } else {
                self.let_go();
            }
        }
        self.presses.clear();
    }

    /// Takes the camera of the frame before the click, because the game shoots before it turns the view.
    fn look_back<R: Rule>(&mut self, stance: [bool; 2], ground: &Ground<'_, 'a, R>) {
        let up = level(self.mouse[1] + self.offset[1]);
        self.camera = Camera {
            place: ground.past.eyes(ground.seen),
            look: [self.mouse[0] + self.offset[0], up],
            tilt: up,
            stray: Rotation::default(),
            stance,
            ..self.camera
        };
    }

    /// Lets the time lines run that have not run in this frame. A key that is still held shoots at the end of the reloading (68466).
    fn play<R: Rule>(&mut self, ground: &mut Ground<'_, 'a, R>) {
        let frame = ground.stage.beat;
        if !self.have_run[0] {
            self.have_run[0] = self.flinch.step(frame);
        }
        if !self.have_run[1]
            && let Some(shown) = self.loading.step(frame)
        {
            self.have_run[1] = true;
            if shown.ended.is_some() {
                self.fill();
                if self.is_held {
                    self.click(ground);
                }
            }
        }
        self.shake.step(&self.gun.recoil, frame);
    }

    /// Notices that the player has got a new life or has been turned. A life begins without recoil, and looks along the direction of its place at once, wherever
    /// the mouse is (`SetControlRotation` and `ResetRecoilState`, 66679 and 66774).
    pub(super) fn follow(&mut self, hero: &mut Hero) {
        self.is_gone = hero.is_gone();
        if hero.deaths != self.deaths {
            self.deaths = hero.deaths;
            self.shake.forget();
        }
        if let Some(way) = hero.turns.take() {
            self.face(way);
        }
        self.camera.roll = level(hero.tilt);
    }

    /// Goes on after all have moved and before any bot takes its own step: bots may have moved into its balls, and its delays end (0x142d5faf0).
    pub(super) fn pass<R: Rule>(&mut self, hero: &Hero, ground: &mut Ground<'_, 'a, R>) {
        self.collide(ground);
        if self.is_gone {
            return;
        }
        self.camera.place = ground.past.eyes(ground.seen);
        self.camera.speed = hero.speed().length();
        self.camera.stray = hero.stray(self.camera.look[0], false);
        self.wait(ground);
    }

    /// Goes on after all of that and before any timer of the frame ends: bots may have blinked into its balls, and the new ones fly. After that, the arm that holds the camera
    /// follows the view.
    pub(super) fn soar<R: Rule>(&mut self, hero: &mut Hero, ground: &mut Ground<'_, 'a, R>) {
        self.collide(ground);
        if self.is_gone {
            return;
        }
        self.fly(self.balls.len(), ground);
        hero.hold_camera(self.camera.look[0]);
    }

    /// Goes on until the end of a frame after all timers, with what has begun meanwhile. Something may have changed the weapon by then, and a bot may have turned the
    /// view by a hit in this frame.
    pub(super) fn step<R: Rule>(
        &mut self,
        punch: Option<[f64; 2]>,
        ground: &mut Ground<'_, 'a, R>,
    ) {
        if self.is_gone {
            return;
        }
        self.camera.place = ground.past.eyes(ground.seen);
        self.camera.tilt = self.camera.look[1];
        self.camera.stray = Rotation::default();
        self.switch(ground);
        ground.at = ground.times[0];
        punch.into_iter().for_each(|punch| self.flinch(punch));
        self.play(ground);
        self.fly(self.balls.len(), ground);
    }

    /// Looks along a direction from now on.
    fn face(&mut self, way: Point) {
        let flat = way.x.hypotenuse(way.y);
        self.camera.look =
            [way.y.arctangent_over(way.x), way.z.arctangent_over(flat)].map(f64::to_degrees);
        for (axis, look) in self.camera.look.into_iter().enumerate() {
            self.offset[axis] = look - self.mouse[axis];
        }
    }

    /// Tells what the player sees and what the shots of this frame did, and forgets them. The camera is at the eyes. It has turned already where a new life
    /// looks, so nobody else needs to know that.
    pub(super) fn tell(&mut self, moment: &mut Moment) {
        moment.ahead = None;
        let [right, up] = self.camera.look.map(|angle| angle as f32);
        moment.view = moment.eyes.map(|place| View {
            place,
            turns: [right, up, self.camera.roll as f32],
            zoom: 1.0,
            pace: 1.0,
        });
        moment.volleys.append(&mut self.shots);
        moment.strikes.append(&mut self.strikes);
        moment.counted = self.counted;
        let ammo = self.gun.ammo;
        moment.ammo = (!self.gun.is_endless).then(|| [(ammo - self.used).max(0), ammo]);
        moment.balls.extend(self.balls.iter().map(Ball::seen));
    }

    /// Takes the weapon that an event has given the player, if that is another one. It goes on by itself while the key is held (`Override Weapon` 3245 to
    /// 4343). The end of the run may have stopped the last one before that, or this one after it (`ForceStopFire` 33110).
    pub(super) fn switch<R: Rule>(&mut self, ground: &mut Ground<'_, 'a, R>) {
        let halted = ground.stage.halted.take();
        if halted == Some(self.arm) {
            self.timer.clear();
        }
        let arm = ground.stage.arm;
        let Some(gun) = ground.stage.firearm().filter(|_| arm != self.arm) else {
            return;
        };
        (self.arm, self.gun) = (arm, gun);
        self.shake.take(&gun.recoil);
        self.fill();
        match (self.timer.runs(), gun.mode == Some(Mode::Auto)) {
            (true, true) => self.timer.set(&self.watch, gun.interval),
            (true, false) => self.let_go(),
            (false, true) if self.is_held => self.click(ground),
            (false, _) => {}
        }
        if halted == Some(arm) {
            self.timer.clear();
        }
    }

    /// Takes each weapon that comes from the events of what has just happened, before the rest of these happens (`Execute Event` 1643).
    fn take_arms<R: Rule>(&mut self, ground: &mut Ground<'_, 'a, R>) {
        while let Some(first) = ground.stage.rest() {
            self.switch(ground);
            ground.stage.go_on_from(first);
        }
        self.switch(ground);
    }

    /// Ends all delays that are over.
    fn wait<R: Rule>(&mut self, ground: &mut Ground<'_, 'a, R>) {
        let frame = ground.stage.beat;
        let is_over = self.rests.each_mut().map(|rest| rest.pass(frame));
        let goes_on = self.burst.1.pass(frame);
        self.shake.wait(&self.gun.recoil, frame);
        self.can_fire |= is_over.contains(&true);
        if goes_on {
            self.go_on(ground);
        }
    }

    /// Lets the timer end as often as it has to, unless a shot sets it anew or ends it (0x143079198 to 0x1430793a8). A shot that ends the run stops it too (`T_HUD`
    /// 9159). Tells whether it goes on by itself.
    fn repeat<R: Rule>(&mut self, ground: &mut Ground<'_, 'a, R>) -> bool {
        let Some((late, count)) = self.timer.due(&self.watch) else {
            return false;
        };
        ground.at = ground.times[0] - late;
        let timer = self.timer;
        for _ in 0..count {
            self.fire(ground);
            if ground.stage.is_over() {
                self.timer.clear();
            }
            if self.timer != timer {
                return false;
            }
        }
        self.timer.go_on(count);
        true
    }

    /// Returns when this timer ends. The end of the run stops it, and one that begins after that ends in no frame that is still played.
    pub(super) fn ends(&self, is_over: bool, beat: f64) -> f64 {
        if self.is_gone || is_over {
            f64::INFINITY
        } else {
            end(&self.timer, beat)
        }
    }

    /// Shoots because this timer has ended, and tells whether it goes on by itself.
    pub(super) fn ring<R: Rule>(&mut self, ground: &mut Ground<'_, 'a, R>) -> bool {
        self.camera.place = ground.past.eyes(ground.seen);
        self.camera.tilt = self.camera.look[1];
        self.camera.stray = Rotation::default();
        self.repeat(ground)
    }

    /// Tells whether an event has given the player another weapon since it last looked.
    pub(super) fn is_behind<R: Rule>(&self, stage: &Stage<R>) -> bool {
        stage.arm != self.arm && !self.is_gone
    }

    /// Shoots because of a click, if it can (`ForceFire` 32604). What comes after the shot counts for the weapon that the player has then.
    fn click<R: Rule>(&mut self, ground: &mut Ground<'_, 'a, R>) {
        let Some(mode) = self.gun.mode.filter(|_| self.can_fire) else {
            return;
        };
        self.fire(ground);
        match mode {
            Mode::Auto => {
                self.timer.set(&self.watch, self.gun.interval);
                self.rest(0);
            }
            Mode::Single => self.rest(1),
            Mode::Burst => self.can_fire &= self.is_loading,
        }
    }

    /// Lets the next click wait after a shot of one of the two kinds.
    fn rest(&mut self, kind: usize) {
        self.can_fire = false;
        self.rests[kind].begin(self.gun.interval);
    }

    /// Hears that the key has been let go (`StopFiring` 37596).
    fn let_go(&mut self) {
        self.timer.clear();
        self.shake.let_go(self.gun.recoil.goes_back());
    }

    /// Shoots once, unless it reloads (`Fire` 33131, 22507). A weapon with a list of places does that for each of them.
    fn fire<R: Rule>(&mut self, ground: &mut Ground<'_, 'a, R>) {
        if self.is_loading {
            return;
        }
        if !self.gun.recoil.splits() {
            self.pull(ground);
            return;
        }
        self.present.1 = 0;
        while let Some([to_right, to_top]) = self.gun.recoil.places.get(self.present.1) {
            let [_, right, up] = self.axes();
            let [low, aims] = self.camera.row();
            let scale = self.gun.recoil.scales[low][aims];
            self.aside = right * (to_right * scale) + up * (to_top * scale);
            self.pull(ground);
            self.present.1 += 1;
        }
        self.kick();
        self.can_fire = true;
        self.aside = Point::default();
    }

    /// Turns the view because of a shot (`AddRecoil` 76691).
    fn kick(&mut self) {
        self.shake
            .kick(&self.gun.recoil, self.camera.row(), &mut self.dice);
    }

    /// Shoots the bullets of a shot (22029).
    fn pull<R: Rule>(&mut self, ground: &mut Ground<'_, 'a, R>) {
        match self.gun.pulls {
            Some(Mode::Auto) => self.shoot(ground),
            Some(Mode::Single) => {
                self.present.0 = 1;
                while self.present.0 <= self.gun.bullets {
                    self.shoot(ground);
                    self.present.0 += 1;
                }
            }
            Some(Mode::Burst) => self.go_on(ground),
            None => {}
        }
    }

    /// Goes on with a burst, or ends it (9405). One that has begun goes on with any other weapon.
    fn go_on<R: Rule>(&mut self, ground: &mut Ground<'_, 'a, R>) {
        self.burst.0 += 1;
        if self.burst.0 > self.gun.burst.0 {
            self.burst.0 = 0;
            self.can_fire = true;
            return;
        }
        self.shoot(ground);
        self.burst.1.begin(self.gun.burst.1);
    }

    /// Shoots a bullet, and reloads after the last one unless its hit has brought back others (9640 to 11546).
    fn shoot<R: Rule>(&mut self, ground: &mut Ground<'_, 'a, R>) {
        if !self.gun.shoots {
            return;
        }
        let counts = !self.gun.is_endless;
        self.used += i32::from(counts);
        let from = self.camera.place;
        let way = self.way();
        let reach = SIMULATION.session_hands.reach;
        let (place, mark) = ground.ray(from, way, reach);
        let to = place.unwrap_or(from + way * reach);
        if let Some(toss) = self.gun.toss {
            self.throw(toss, to, ground);
        } else {
            self.shots.extend([Shot {
                from: numbers(from),
                to: numbers(to),
            }]);
            self.note(place, mark.as_ref(), from);
            self.meet(mark, ground);
        }
        if self.gun.recoil.is_on && !self.gun.recoil.is_split {
            self.shake.count();
            self.kick();
        }
        if counts && self.used >= self.gun.ammo {
            self.reload(ground);
        }
    }

    /// Notes a ray from a place. If it has hit nothing at all, the game does not look for a bot, so the last one stays (11871 to 12093).
    fn note(&mut self, place: Option<Point>, mark: Option<&Mark>, from: Point) {
        self.ray.way = place.unwrap_or_default() - from;
        if place.is_some() {
            self.ray.target = mark.map(|mark| (mark.slot, mark.number));
        }
    }

    /// Counts what a ray has hit, if it was anything, and pushes that. The push is that of the weapon and the ray that the player has after the hit (12308 to
    /// 12599, `ApplyKnockback` 104 and 314).
    fn meet<R: Rule>(&mut self, mark: Option<Mark>, ground: &mut Ground<'_, 'a, R>) {
        let Some(mark) = mark else {
            self.miss(ground);
            return;
        };
        self.strike(&mark, ground);
        if let Some((slot, number)) = self.ray.target {
            let blow = Blow {
                way: self.ray.way,
                arm: self.arm,
                flies: false,
                share: 0.0,
                at: ground.at,
            };
            ground.stage.shove(slot, number, &blow);
        }
    }

    /// Hits a bot (`Hit` 34222 to 36905). If only hits of the head count, others do nothing here.
    fn strike<R: Rule>(&mut self, mark: &Mark, ground: &mut Ground<'_, 'a, R>) {
        if !mark.counts || self.is_gone {
            return;
        }
        self.refill(false);
        let strike = ground.hit(mark, self.arm);
        self.strikes.extend([strike]);
        self.counted = self.counted.map(|count| count + 1);
        self.take_arms(ground);
        if strike.is_kill {
            self.slay(mark, ground);
        }
    }

    /// Does all that comes with a kill. Its events come first, and one that gives the player another weapon can let that shoot at once, while the dead bot is
    /// still there. So this shot can kill the same bot once more. The magazine and the end of the bot come after that (AB_M_BOT 47851 to 47941).
    fn slay<R: Rule>(&mut self, mark: &Mark, ground: &mut Ground<'_, 'a, R>) {
        ground.tell_kill();
        self.take_arms(ground);
        ground.look_at_kills();
        self.refill(true);
        ground.finish(mark.slot);
        self.take_arms(ground);
    }

    /// Counts a shot that has hit nobody. An event of that can give the player another weapon (33554).
    fn miss<R: Rule>(&mut self, ground: &mut Ground<'_, 'a, R>) {
        if self.is_gone {
            return;
        }
        self.counted[0] += 1;
        ground.miss();
        self.take_arms(ground);
        ground.look_at_misses();
        self.switch(ground);
    }

    /// Begins to reload. The points that this costs are gone at once (`ReloadWeapon` 67965 and 68100, `T_HUD` 48403).
    fn reload<R: Rule>(&mut self, ground: &mut Ground<'_, 'a, R>) {
        let fine = ground.stage.customs.and_then(|customs| customs.reload_fine);
        fine.into_iter()
            .for_each(|fine| ground.stage.tally.heed((Ask::Fine, fine)));
        let [least, most] = self.gun.reload;
        if least.max(most) > 0.0 {
            self.is_loading = true;
            self.loading.last(self.dice.span(self.gun.reload));
            self.loading.play_from_start();
        } else {
            self.used = 0;
            self.is_loading = false;
        }
    }

    /// Returns the axes of the camera forward, to the right and up.
    fn axes(&self) -> [Point; 3] {
        let Camera {
            look,
            tilt,
            roll,
            stray,
            ..
        } = self.camera;
        Rotation::from_degrees(roll, tilt, look[0])
            .axes()
            .map(|axis| stray.apply(axis))
    }

    /// Returns where a bullet flies (`GetShotLinetracePositions` 5126).
    fn way(&mut self) -> Point {
        let [ahead, ..] = self.axes();
        let aside = if self.gun.recoil.leads() {
            let look = |[yaw, pitch]: [f64; 2]| Rotation::from_degrees(0.0, pitch, yaw).axes()[0];
            let [yaw, pitch] = self.camera.look;
            let [right, up] = self.shake.lead();
            look([yaw, pitch]) - look([yaw - right, pitch - up])
        } else {
            self.aside
        };
        let half = self.spread().to_radians();
        cone(ahead + aside, half, &mut self.dice)
    }

    /// Returns half of the angle of the cone in which bullets fly now, in degrees (5126, 0x140a81540).
    fn spread(&self) -> f64 {
        let gun = self.gun;
        let [low, aims] = self.camera.row();
        let (speed, highest) = (self.camera.speed, gun.speeds[low][aims]);
        let part = if highest.abs() <= SIMULATION.session_hands.nothing {
            f64::from(u8::from(speed >= highest))
        } else {
            (speed / highest).clamp(0.0, 1.0)
        };
        let [still, moving] = gun.spread;
        (still + (moving - still) * part) * gun.spread_factors[low][aims]
    }
}

/// Returns an angle that the view can have upwards or to a side (0x142ed1a80 to 0x142ed1a9f).
fn level(up: f64) -> f64 {
    let highest = SIMULATION.session_hands.highest;
    up.clamp(-highest, highest)
}

/// Draws a direction around another one, at most half of an angle away from it (0x1412a09c0).
fn cone(middle: Point, half: f64, dice: &mut Dice) -> Point {
    let middle = middle.unit();
    if half <= 0.0 {
        return middle;
    }
    let turn = dice.roll() * TAU;
    let angle = dice.span([-1.0, 1.0]).arccosine() % half;
    let pitch = middle
        .z
        .arctangent_over(middle.x.hypotenuse(middle.y))
        .to_degrees();
    let yaw = middle.y.arctangent_over(middle.x).to_degrees();
    let [_, right, up] = Rotation::from_degrees(0.0, pitch, yaw).axes();
    let ([out, along], [side, down]) =
        ([angle.sine(), angle.cosine()], [turn.sine(), turn.cosine()]);
    middle * along + right * (out * side) - up * (out * down)
}
