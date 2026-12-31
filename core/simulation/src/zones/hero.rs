//! Lets a player move in the map frame by frame.

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

use super::crowd::Blocker;
use super::doors::Doors;
use super::feet::Feet;
use super::lean::Lean;
use super::passing::{Round, Things};
use super::reins::{Around, Reins};
use super::stance::Stance;
use super::{Fate, Run, Traveler, capsule};
use geometry::maths::Maths;
use leaps::{Lead, Leaps, Press, turn};

mod leaps;

use crate::SIMULATION;
use contracts::scenario::map::{Area, Map, Spawn};
use contracts::scenario::profiles::{Character, Hitbox, Movement, Possession};
use geometry::space::{Point, Rotation};
use physics::heights::dice::Dice;
use physics::obstacles::{Capsule, Obstacles};
use physics::walking::facing;

/// What a player holds during a frame.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Keys {
    /// Where the player looks, as an angle to the right of the x axis.
    pub yaw: f64,
    /// How far up the player looks, as an angle.
    pub pitch: f64,
    /// How much the keys lead ahead and to the right, from -1 to 1.
    pub ways: [f64; 2],
    /// Whether both of two opposite keys are held: those ahead and back, and those to the sides.
    pub opposed: [bool; 2],
    /// Whether the jump key is held.
    pub jumps: bool,
    /// Whether the crouch key is held.
    pub crouches: bool,
    /// Whether the key for a blink is held.
    pub blinks: bool,
    /// Whether the keys for a jump and for a blink have been pressed since the last frame, also if they were held before that.
    pub pressed: [bool; 2],
    /// Whether the player aims down the sights.
    pub aims: bool,
}

impl Keys {
    /// Returns which of the keys ahead, back, left and right are held, if no two opposite ones are.
    pub fn held(&self) -> [bool; 4] {
        let [ahead, right] = self.ways;
        [ahead > 0.0, ahead < 0.0, right < 0.0, right > 0.0]
    }
}

/// Where a player begins each life.
pub struct Stand<'a> {
    /// Seconds of a frame of the game.
    beat: f64,
    /// The player there.
    traveler: Traveler<'a>,
    /// The recording that moves the player, if one does.
    possession: Option<&'a Possession>,
    /// Seed of its chances.
    seed: u64,
    /// Whether chance decides where the first life begins, if it decides that for all others.
    draws: Option<bool>,
    /// How the player can look after a death, if chance decides that.
    views: Vec<Rotation>,
    /// Whether the map has no spawn point, so that a death takes the player nowhere.
    stays: bool,
}

impl<'a> Stand<'a> {
    /// Returns the start of a player at a spawn point of a map with its obstacles, in a game with frames of some seconds.
    pub fn new(
        character: &'a Character,
        spawn: &Spawn,
        (map, obstacles): (&'a Map, &'a Obstacles),
        beat: f64,
    ) -> Self {
        Self {
            beat,
            traveler: Traveler::of_player(character, spawn, map, obstacles),
            possession: None,
            seed: 0,
            draws: None,
            views: Vec::new(),
            stays: false,
        }
    }

    /// Lets the player stay where they are after each death, because the map has no spawn point (AB_C_Trainer 65734 to 65963).
    pub fn staying(self) -> Self {
        Self {
            stays: true,
            ..self
        }
    }

    /// Lets a recording move the player.
    pub fn led_by(self, possession: Option<&'a Possession>, seed: u64) -> Self {
        Self {
            possession,
            seed,
            ..self
        }
    }

    /// Lets each life begin at any of several places, besides the first one if chance does not decide that (AB_C_Trainer
    /// `RespawnAtRandomSpawnPoint`).
    pub fn among(
        mut self,
        places: impl Iterator<Item = (Point, Rotation)>,
        is_first_drawn: bool,
    ) -> Self {
        self.traveler.starts.clear();
        self.traveler
            .starts
            .extend(places.map(|(position, rotation)| Area {
                position,
                rotation,
                ..Area::default()
            }));
        self.draws = Some(is_first_drawn);
        self
    }

    /// Lets the player look in any of these ways after a death. The game draws the spawn point for that once more, so it is
    /// often another one than that of the place (AB_C_Trainer 66397).
    pub fn seeing(mut self, views: impl Iterator<Item = Rotation>) -> Self {
        self.views.extend(views);
        self
    }

    /// Begins a life after some others, exactly where a spawn point is, also if something solid is there (`AB_C_Trainer` 66240 and 67387). It can be the first one of a run.
    fn life(&'a self, others: u32, is_first: bool) -> Run<'a> {
        let number = self.seed.wrapping_add(u64::from(others));
        let number = self.draws.map_or(0, |_| number);
        let is_kept = self.draws == Some(false) && is_first;
        let kept = self.traveler.starts.first().filter(|_| is_kept);
        let kept = kept.map(|area| (area, Point::default()));
        let mut run = Run::new(&self.traveler, number, kept);
        run.keep_time(self.beat);
        let character = self.traveler.character;
        let jump = character.movement.jump_speed.max;
        let size = [character.hitbox.radius, character.hitbox.height / 2.0];
        let mut feet = Feet::new((size, 0.0), SIMULATION.zones_hero.peaks, jump);
        feet.has_walked = None;
        let [aside, up, _] = run.area.rotation.degrees();
        run.lean = Lean::turned([up, aside]);
        let [front, _] = facing(run.area.rotation);
        feet.lean(run.lean.up(front));
        feet.face(front);
        run.feet = Some(feet);
        run.look_around();
        run
    }

    /// Returns the recording, which goes on over all lives.
    fn reins(&self) -> Option<Reins<'a>> {
        let whims = self.possession?.whims.as_ref()?;
        Some(Reins::new(whims, self.seed, self.beat))
    }
}

/// A player.
pub struct Hero<'a> {
    /// Where each life begins.
    stand: &'a Stand<'a>,
    /// The life.
    run: Run<'a>,
    /// The recording that moves the player, if one does.
    reins: Option<Reins<'a>>,
    /// How far down the player is.
    stance: Stance,
    /// Which part of their way down the eyes are, if they go by themselves.
    nod: f64,
    /// How the player moves now.
    movement: Movement,
    /// The leaps and blinks of the player, which go on over all lives.
    leaps: Leaps,
    /// Whether something still holds the player at the begin of the run.
    is_held: bool,
    /// Whether the run has just begun, so that a recording begins with it.
    is_new: bool,
    /// How many lives there were in the runs before this one.
    before: u32,
    /// How old the player was as the body moved in this frame, and whether they aimed, until the own step of that.
    moved: Option<(f64, bool)>,
    /// Whether the player held the jump key in the last frame.
    jump_held: bool,
    /// Which of the keys for a jump, a crouch, a blink and the sights have been held since before the run (`Hero::hear`).
    stale: [bool; 4],
    /// When it began.
    born: f64,
    /// When the next frame begins.
    next: f64,
    /// Whether the body has left the world. Nothing gives the player another one in this run.
    is_lost: bool,
    /// When the game destroys the body that has left the world. Until then, others still find it where it was.
    fades: f64,
    /// Whether it is destroyed.
    is_gone: bool,
    /// How often the player has died.
    pub deaths: u32,
    /// How many of these deaths came from a box of the map.
    pub falls: u32,
    /// Where the player looks as the life begins, if that is not up to the player.
    pub view: Option<Point>,
    /// The same direction, until somebody has turned the view there.
    pub turns: Option<Point>,
    /// How far the view is turned to its right side, in degrees, which only a spawn point does.
    pub tilt: f64,
    /// What draws these directions.
    dice: Dice,
    /// By what a bot multiplies the speed, while it does.
    slowdown: Option<f64>,
    /// The targets of all bots, which end blinks and turn recordings like walls (channel `Camera` of Aimbeast).
    targets: Vec<Capsule>,
    /// The full speed of the last frame.
    pub top: f64,
    /// The speed that a push of a bot gives the player when they move next.
    shoved: Option<Point>,
    /// The one of a push that came before the keys of this frame, so that a leap takes its place (0x1429fd730).
    waits: Option<Point>,
    /// The bodies through which nothing carries this one.
    others: Vec<Capsule>,
    /// How the body was turned to the right, up and to its right side as the arm that holds the camera last followed the view, and how far the player looked to the
    /// right then, in degrees.
    arm: ([f64; 3], f64),
}

impl<'a> Hero<'a> {
    /// Begins the first life.
    pub fn new(stand: &'a Stand<'a>) -> Self {
        let mut hero = Self {
            stand,
            run: stand.life(0, true),
            reins: stand.reins(),
            stance: Stance::default(),
            nod: 0.0,
            movement: Movement {
                speed: stand.traveler.character.movement.speed.max(0.0),
                ..stand.traveler.character.movement.clone()
            },
            leaps: Leaps::new(),
            is_held: true,
            is_new: true,
            before: 0,
            jump_held: false,
            stale: [true; 4],
            moved: None,
            born: 0.0,
            next: 0.0,
            is_lost: false,
            fades: f64::INFINITY,
            is_gone: false,
            deaths: 0,
            falls: 0,
            view: None,
            turns: None,
            tilt: 0.0,
            dice: Dice(stand.seed),
            slowdown: None,
            targets: Vec::new(),
            top: stand.traveler.character.movement.speed,
            shoved: None,
            waits: None,
            others: Vec::new(),
            arm: ([0.0; 3], 0.0),
        };
        let [yaw, _, aside] = hero.turn();
        hero.tilt = aside;
        hero.hold_camera(yaw);
        hero
    }

    /// Returns where the middle of the body is.
    pub fn middle(&self) -> Point {
        self.run.middle()
    }

    /// Returns the direction from the feet to the head, along which the body leans.
    pub fn up(&self) -> Point {
        self.capsule().axis
    }

    /// Returns the capsule of the body as it is now, which is lower while the player crouches.
    pub fn capsule(&self) -> Capsule {
        let Hitbox { radius, height, .. } = self.body();
        let own = Capsule::upright(self.middle(), [radius, height / 2.0]);
        self.run.feet.as_ref().map_or(own, |feet| {
            let Capsule { axis, turn, .. } = feet.capsule(own.middle);
            Capsule { axis, turn, ..own }
        })
    }

    /// Returns a way as it is seen from the body, whose axis is the one up there.
    pub fn seen(&self, way: Point) -> Point {
        let up = self.up();
        if up.z == 1.0 {
            return way;
        }
        let right = Point::new(-up.y, up.x, 0.0).unit();
        Point::new(way.dot(right.cross(up)), way.dot(right), way.dot(up))
    }

    /// Tells whether the body has left the world, so that nothing touches it any more.
    pub fn is_lost(&self) -> bool {
        self.is_lost
    }

    /// Tells whether the game has destroyed the body.
    pub fn is_gone(&self) -> bool {
        self.is_gone
    }

    /// Returns where the middle of the body is for all others. The engine answers 0, 0, 0 for one that is gone (0x14151f080 in the program of Aimbeast, and
    /// 0x14151f715 for its answer).
    pub fn place(&self) -> Point {
        if self.is_gone {
            Point::default()
        } else {
            self.middle()
        }
    }

    /// Returns the speed that the body has for all others, which is none if it is gone, for the same reason.
    pub fn pace(&self) -> Point {
        if self.is_gone {
            Point::default()
        } else {
            self.speed()
        }
    }

    /// Returns the speed.
    pub fn speed(&self) -> Point {
        self.run.speed()
    }

    /// Returns how fast the physics found the body to move and to turn in its last frame, in radians per second.
    pub fn known(&self) -> (Point, f64) {
        let feet = self.run.feet.as_ref();
        feet.map_or_else(Default::default, |feet| {
            (feet.drift(self.middle(), self.stand.beat), feet.turn())
        })
    }

    /// Returns where the eyes are.
    pub fn eyes(&self) -> Point {
        let character = self.stand.traveler.character;
        let down = character
            .movement
            .crouch
            .nod
            .map_or(0.0, |nod| nod.way * self.nod);
        self.middle() + self.up() * (character.eye_height - down)
    }

    /// Tells whether a recording moves the player, who has no keys then.
    pub fn is_led(&self) -> bool {
        self.reins.is_some()
    }

    /// Returns the part of the health that is left.
    pub fn health(&self) -> f64 {
        let whole = self.stand.traveler.character.health;
        if whole > 0.0 {
            (self.run.health / whole).clamp(0.0, 1.0)
        } else {
            1.0
        }
    }

    /// Tells whether the player stands on something.
    pub fn stands(&self) -> bool {
        self.run.climb.stands
    }

    /// Tells whether the player crouches when the key for that is held (AB_C_Trainer 16642 to 16671).
    pub(crate) fn can_crouch(&self) -> bool {
        !self.stand.traveler.character.movement.crouch.is_idle
    }

    /// Returns the shape of the body.
    pub fn hitbox(&self) -> &Hitbox {
        &self.stand.traveler.character.hitbox
    }

    /// Returns the shape of the body as it is now, which is lower while the player crouches.
    pub fn body(&self) -> Hitbox {
        let hitbox = self.hitbox();
        Hitbox {
            shape: hitbox.shape,
            radius: hitbox.radius,
            height: hitbox.height - self.run.lower,
            head: None,
            only_headshots: false,
        }
    }

    /// Returns how strongly hits push the player compared to others.
    pub fn lightness(&self) -> f64 {
        self.stand.traveler.character.knockback
    }

    /// Takes health away unless nothing can do that, and adds a speed. That only lifts it off the ground if it is faster than
    /// what gravity takes away in a frame (docs/porting-followup.md, C-009). Tells whether the player dies of it. The next life begins at
    /// once, so what comes after that in the same frame hurts it already (AB_C_Trainer 64427 to 64912). Who has no health at all dies of each damage, but the
    /// engine tells nobody about a damage of 0 (0x142c8b8a8). If a death ends the run, there is no next life: the player stays where they are with all health back (65065 to 65101).
    pub fn suffer(&mut self, damage: f64, speed: Point, is_last: bool) -> bool {
        let is_hurt = damage != 0.0 && !self.stand.traveler.character.invincible;
        let is_dead = is_hurt && self.run.lose(damage);
        if speed != Point::default() {
            let own = &mut self.run.body.speed;
            *own = [own[0] + speed.x, own[1] + speed.y];
            let movement = &self.stand.traveler.character.movement;
            let climb = &mut self.run.climb;
            climb.lift(movement, climb.speed + speed.z);
        }
        if is_dead {
            if is_last {
                self.deaths += 1;
            } else {
                self.renew(self.next);
            }
            self.run.health = self.stand.traveler.character.health;
        }
        is_dead
    }

    /// Tells whether a death takes the player to a spawn point.
    pub(crate) fn comes_back(&self) -> bool {
        !self.stand.stays
    }

    /// Returns when the next frame begins.
    pub(crate) fn next(&self) -> f64 {
        self.next
    }

    /// Takes the pushes away that wait for the next movement, those that came after the keys first.
    pub(crate) fn drop_pushes(&mut self) -> [Option<Point>; 2] {
        [self.shoved.take(), self.waits.take()]
    }

    /// Gives these pushes back, unless a thing of the map has thrown the player since then. Only the last one counts (0x1429fd730).
    pub(crate) fn keep_pushes(&mut self, [shoved, waits]: [Option<Point>; 2]) {
        if self.run.pending.is_none() {
            (self.shoved, self.waits) = (shoved, waits);
        }
    }

    /// Tells the player about the targets of all bots.
    pub fn mind(&mut self, targets: impl Iterator<Item = Capsule>) {
        self.targets.clear();
        self.targets.extend(targets);
    }

    /// Tells the player about the bodies of the bots that nobody can move through.
    pub fn meet(&mut self, others: impl Iterator<Item = Blocker> + Clone) {
        self.others.clear();
        self.others.extend(others.clone().map(Capsule::from));
        if let Some(feet) = &mut self.run.feet {
            feet.meet(others);
        }
    }

    /// Returns one of the bots that the player has touched in the last frame, of those that they were told about.
    pub fn pushed(&self, number: usize) -> Option<usize> {
        let feet = self.run.feet.as_ref()?;
        feet.pushes(SIMULATION.zones_acts.touch_level).nth(number)
    }

    /// Takes what leaps and blinks have added to the score since this was last asked (`UpdateScoreBonus` in `T_HUD`).
    pub fn earn(&mut self) -> f64 {
        std::mem::take(&mut self.leaps.bonus)
    }

    /// Gives the player a push on top of the speed when they move next, which also lifts them off the ground, unless both together are nothing.
    /// Only the last one of a frame counts, and it is all the speed of a life that begins then (`LaunchCharacter`, 0x142b413a0 and
    /// 0x1429fc800, AB_C_Trainer 64898 and 66344).
    pub fn shove(&mut self, push: Point) {
        self.shoved = Some(self.run.speed() + push);
    }

    /// Notes that the keys of the next frame come after all that has pushed the player until now.
    pub fn hold(&mut self) {
        self.waits = self.shoved.take().or(self.waits);
    }

    /// Makes the player slower, or as fast as before (AB_M_BOT `SlowEnemy` 96613, 19069).
    pub fn slow(&mut self, slowdown: Option<f64>) {
        self.slowdown = slowdown;
    }

    /// Dies in a box of the map (AB_C_Trainer 65349), and tells whether that takes the player to a spawn point. Without one, nothing but the count changes, and nobody gives
    /// health back.
    pub fn fall(&mut self, now: f64) -> bool {
        self.falls += 1;
        self.renew(now);
        self.comes_back()
    }

    /// Begins a round for all that the body came to in its last movement.
    pub(crate) fn pass_by(&mut self, round: &mut Round, things: &Things) {
        self.run.pass_by(round, things);
    }

    /// Goes on with a round until the body comes to a box that takes it away or ends the run, and returns the number of that.
    pub(crate) fn notice(&mut self, round: &mut Round, things: &mut Things) -> Option<usize> {
        self.run.notice(round, things)
    }

    /// Leaves all launch pads and teleporters, because the game has destroyed the body (0x142d50ceb, 0x142a32e60).
    pub(crate) fn leave_all(&mut self, doors: &mut Doors) {
        self.run.leave_all(doors);
    }

    /// Begins the next life at a moment. The same body goes on walking or falling as it did, but it stands on nothing yet (`RespawnAtRandomSpawnPoint` 65973
    /// to 66724, 0x140b71080). So who fell goes on falling, and who walked has no way to go before the floor there is found. The last throw of a launch pad waits in the
    /// movement component, which the new life keeps, so it still comes. The keys accelerate nobody any more until the next movement (`StopMovementImmediately` at 66724, 0x1411494c0
    /// and 0x142a0eef0), so a leap before that only leads up. In a map without a spawn point, the player just goes on (65963).
    fn renew(&mut self, now: f64) {
        self.deaths += 1;
        if self.stand.stays {
            return;
        }
        self.appear(now);
        self.leaps.last.acceleration = 0.0;
        let count = self.stand.views.len();
        let place = self.dice.pick(count);
        if let Some(view) = self.stand.views.get(place) {
            let [aside, _, _] = view.degrees();
            self.view = Some(view.apply(Point::new(1.0, 0.0, 0.0)));
            (self.turns, self.tilt) = (self.view, aside);
        }
    }

    /// Begins the first life of a run at a moment that somebody has begun again. The player appears with all health back and without a speed, and nothing holds them any more: whoever fell goes on
    /// falling. Their pushes, the wait for the next leap and a blink on its way stay (`RestartSession` 7531 to 7603 in `T_HUD`, `TPMainSpawn` 66803 to 67572). In a map without a spawn
    /// point, the player stays where they are, as they are (67071). The view begins where that of the first run did.
    pub(crate) fn restart(&mut self, now: f64) {
        self.before = self.before.wrapping_add(self.deaths).wrapping_add(1);
        (self.deaths, self.falls, self.is_new) = (0, 0, true);
        if self.stand.stays {
            return;
        }
        self.appear(now);
        self.slowdown = None;
        (self.view, self.turns) = (None, None);
        let [yaw, _, aside] = self.turn();
        self.tilt = aside;
        self.hold_camera(yaw);
    }

    /// Puts the player at a spawn point at a moment, where the next life begins.
    fn appear(&mut self, now: f64) {
        self.born = now;
        let others = self.before.wrapping_add(self.deaths);
        let life = self.stand.life(others, self.deaths == 0);
        let mut last = std::mem::replace(&mut self.run, life);
        self.run.inherit(&last);
        self.run.pending = last.pending;
        self.run.climb.stands = last.climb.stands;
        if let Some((feet, old)) = self.run.feet.as_mut().zip(last.feet.as_mut()) {
            feet.remember(old);
        }
        self.run.climb.come_back();
        self.stance = Stance::default();
    }

    /// Tells whether the body has left the world. One that is too low is destroyed at once (0x142a37df0), and one that is too far to a side a moment later
    /// (0x142e9b680, where the player has no `InitialLifeSpan`, which would end their life by itself, 0x142a312ef).
    fn leaves(&mut self, now: f64) -> bool {
        let body = capsule(self.stand.traveler.character, self.middle());
        if !self.is_lost && is_outside(&body) {
            self.is_lost = true;
            self.is_gone = is_below(&body);
            self.fades = now + SIMULATION.zones_hero.fade;
        }
        self.is_gone |= now > self.fades;
        self.is_lost
    }

    /// Lives for a frame, if the body is still in the world. The controller hears the keys before it turns the body (0x142f1873f and 0x142f18874), so they lead along
    /// the turn of the body at the end of the last frame (`AB_C_Trainer` 29001 to 29684). The highest speed that the keys and the hits of it give the player only counts
    /// from the next one on, because the player moves first (`ReceiveTick` 52533 to 52888, 0x142b93610). A jump of this frame comes before
    /// the push of the last one, which takes its speed, but not the use of the key (0x1429f819f, 0x142b33b90, 0x1429f9990, 0x1429ffac8,
    /// 0x1429fc800). A leap takes the place of that push, and a ball of this frame pushes after the leap. If something carries the body, the player looks where they did before, because the one of the game has
    /// `bIgnoreBaseRotation`. A jump leaves that at once (0x1429ff066).
    pub fn step(&mut self, keys: Keys, now: f64) {
        self.next = now + self.stand.beat;
        self.run.feet.iter_mut().for_each(Feet::forget);
        if self.leaves(now) {
            return;
        }
        let age = now - self.born;
        let Self {
            run,
            stand,
            reins,
            movement,
            leaps,
            targets,
            shoved,
            waits,
            others,
            is_held,
            is_new: is_begin,
            jump_held,
            ..
        } = self;
        let character = stand.traveler.character;
        let is_dead = run.suffer(age, &mut Fate::default()) && character.health > 0.0;
        if is_dead {
            self.renew(now + self.stand.beat);
            return;
        }
        let (y, x) = keys.yaw.sine_cosine();
        if std::mem::take(is_held) {
            run.thaw(movement);
            run.face([x, y]);
        }
        if let Some(reins) = reins.as_mut().filter(|_| std::mem::take(is_begin)) {
            reins.start(&around(run, targets));
        }
        let middle = run.middle();
        run.feet
            .iter_mut()
            .for_each(|feet| feet.begin_frame(middle));
        let stood = run.climb.stands;
        let own = if movement.rules.ignores_keys {
            Keys::default()
        } else {
            keys
        };
        let last = run.front();
        let front = [last, [-last[1], last[0]]];
        let leapt = movement.rules.leap.and_then(|leap| {
            let [jump, blink] = keys.pressed;
            let (is_down, is_new) = if leap.up.is_some() {
                (keys.jumps, jump)
            } else {
                (keys.blinks, blink)
            };
            leaps.press(
                &leap,
                (run, targets),
                (Press { is_down, is_new }, stood),
                last,
            )
        });
        leaps.last = Lead {
            ways: own.ways,
            opposed: own.opposed,
            front,
            acceleration: movement.acceleration,
        };
        leaps.cool(stand.beat);
        let led = reins.as_mut().map(Reins::lead);
        let [is_new, _] = own.pressed;
        let was_held = std::mem::replace(jump_held, own.jumps);
        if own.jumps && (is_new || !was_held) || led.is_some_and(|(_, jumps)| jumps) {
            run.press(movement.jump_speed.max);
        }
        run.spring(SIMULATION.zones_hero.jumps);
        run.climb.stoops = own.crouches;
        run.climb.bow(movement, stood);
        run.ride(others);
        let old = waits.take();
        let tossed = run.pending.take();
        if let Some(speed) = shoved.take().or(leapt).or(old).or(tossed) {
            run.leave(speed);
        }
        let ((ways, press), front) = match led {
            Some((way, _)) => along(way),
            None => (run.lean.pressed(own.ways), front),
        };
        run.body.press = press;
        let up = run.lean.up([x, y]);
        if let Some(feet) = &mut run.feet {
            feet.lean(up);
            feet.look([x, y], self.stand.beat);
        }
        let mut landing = run.tread(movement, (ways, front));
        while let Some(rest) = landing {
            landing = run.go_on(movement, (ways, front), rest);
        }
        run.rest();
        self.moved = Some((age, keys.aims));
    }

    /// Takes the own step of the frame in which the body has just moved, which comes after all bodies have (0x142b93610, 0x142a4d170): a blink goes on, and the keys and the
    /// hits of the frame give a new highest speed. Tells whether a blink has moved the body.
    pub(crate) fn act(&mut self) -> bool {
        let Some((age, aims)) = self.moved.take() else {
            return false;
        };
        let Self {
            run,
            reins,
            stance,
            movement,
            slowdown,
            leaps,
            top,
            ..
        } = self;
        let from = run.middle();
        if let Some(leap) = movement.rules.leap {
            leaps.travel(&leap, run);
            run.note(from);
        }
        let has_moved = run.middle() != from;
        bow(run, stance, movement, age);
        if let Some([upright, low]) = movement.rules.aimed.filter(|_| aims) {
            movement.speed = if run.climb.is_low { low } else { upright };
        }
        let is_still = reins.as_ref().is_some_and(Reins::is_still);
        let part = if is_still {
            0.0
        } else {
            slowdown.unwrap_or(1.0)
        };
        *top = f64::from(movement.speed as f32 * part as f32);
        movement.speed = top.max(0.0);
        reins.iter_mut().for_each(Reins::tick);
        self.nod();
        has_moved
    }

    /// Returns the keys of a turn that count, without those that the player has held since before the run, unless a crouch or the sights have been pressed anew in it.
    /// The game only hears presses. Those before the run do nothing while `DisablePlayerMov?` holds the player (`AB_C_Trainer` 16304 and 16657), and loading the
    /// character lets go of the crouch and the sights (`UpdateCharacter` 9980 and 12033).
    pub(crate) fn hear(&mut self, keys: Keys, anew: [bool; 2]) -> Keys {
        let [jump, blink] = keys.pressed;
        for (key, is_new) in [1, 3].into_iter().zip(anew) {
            self.stale[key] &= !is_new;
        }
        let held = [
            keys.jumps && !jump,
            keys.crouches,
            keys.blinks && !blink,
            keys.aims,
        ];
        for (stale, is_held) in self.stale.iter_mut().zip(held) {
            *stale &= is_held;
        }
        let [jump, crouch, blink, sights] = self.stale;
        Keys {
            jumps: keys.jumps && !jump,
            crouches: keys.crouches && !crouch,
            blinks: keys.blinks && !blink,
            aims: keys.aims && !sights,
            ..keys
        }
    }

    /// Lets the clock of the timers of a recording go on for a frame.
    pub(crate) fn pass_bells(&mut self) {
        self.reins.iter_mut().for_each(Reins::pass);
    }

    /// Returns when the timer with a number of a recording ends, if there is one that leads the player.
    pub(crate) fn bell(&self, number: usize) -> f64 {
        let reins = self.reins.as_ref().filter(|_| !self.is_lost);
        reins.map_or(f64::INFINITY, |reins| reins.end(number))
    }

    /// Lets this timer ring, and tells whether that goes on by itself.
    pub(crate) fn ring(&mut self, number: usize) -> bool {
        let Self {
            run,
            reins,
            targets,
            ..
        } = self;
        reins
            .as_mut()
            .is_some_and(|reins| reins.ring(number, &around(run, targets)))
    }

    /// Notes how the body is turned and that the player looks so far to the right of the x axis in degrees, as the arm that holds the camera follows the view
    /// (0x142c88813).
    pub fn hold_camera(&mut self, view: f64) {
        self.arm = (self.turn(), view);
    }

    /// Returns how the camera is turned away from where the player looks now, until its arm follows the view again. It hangs on the body, which a blink, a
    /// teleporter and a new life turn too. The controller may not have turned the body in this frame yet, but only what comes after that.
    pub fn stray(&self, view: f64, is_ahead: bool) -> Rotation {
        let turn = |[yaw, up, aside]: [f64; 3]| Rotation::from_degrees(aside, up, yaw);
        let [yaw, up, aside] = self.turn();
        let (held, seen) = self.arm;
        let now = turn([if is_ahead { view } else { yaw }, up, aside]);
        now.after(turn(held).inverse())
            .after(turn([seen - view, 0.0, 0.0]))
    }

    /// Returns how far the body is turned to the right of the x axis, up and to its right side, in degrees.
    fn turn(&self) -> [f64; 3] {
        turn(&self.run, self.run.front())
    }

    /// Tells whether the player's own keys lead somewhere and do anything but shooting, aiming, leaping and blinking.
    pub fn heeds_keys(&self) -> bool {
        !self.movement.rules.ignores_keys
    }

    /// Lets the eyes go down or up for a frame, if they do that by themselves.
    fn nod(&mut self) {
        if let Some(nod) = self.stand.traveler.character.movement.crouch.nod {
            let end = if self.run.climb.is_low { 1.0 } else { -1.0 };
            self.nod = (self.nod + end * self.stand.beat / nod.time).clamp(0.0, 1.0);
        }
    }
}

/// Tells whether a body has left the world, which the game asks before each step (0x142a32bd0, called at 0x142a0f43c).
pub(crate) fn is_outside(body: &Capsule) -> bool {
    let far = |at: f64, half: f64| at.abs() + half > SIMULATION.zones_hero.widest;
    is_below(body)
        || body
            .middle
            .axes()
            .into_iter()
            .zip(body.reach())
            .any(|(at, half)| far(at, half))
}

/// Tells whether a body is below the lowest height of the world.
fn is_below(body: &Capsule) -> bool {
    body.middle.z < SIMULATION.zones_hero.deepest
}

/// Returns a player whom a recording moves, with what is around.
fn around<'a>(run: &Run<'a>, targets: &'a [Capsule]) -> Around<'a> {
    Around {
        place: run.middle(),
        axes: run.lean.axes(run.front()),
        obstacles: run.traveler.obstacles,
        targets,
    }
}

/// Returns the keys that lead along a level way, how much of a whole key they are together, and the directions ahead and to the right for them. A way counts
/// up to a length of 1 (0x1429f80e0).
fn along(way: [f64; 2]) -> (([f64; 2], f64), [[f64; 2]; 2]) {
    let far = way[0].hypotenuse(way[1]);
    if far == 0.0 {
        return (([0.0; 2], 1.0), [[1.0, 0.0], [0.0, 1.0]]);
    }
    let [x, y] = way.map(|part| part / far);
    (([1.0, 0.0], far.min(1.0)), [[x, y], [-y, x]])
}

/// Lets a player go down or up for a frame, after the jump key and the ground have decided whether the crouch key works
/// (docs/porting-followup.md, C-022).
fn bow(run: &mut Run, stance: &mut Stance, movement: &mut Movement, now: f64) {
    let own = &run.traveler.character.movement;
    stance.step(own.crouch.low, run.climb.is_low, now);
    movement.speed = own.speed * stance.speed() + stance.own_speed();
    movement.acceleration = own.acceleration * stance.acceleration() + stance.own_acceleration();
    if own.crouch.shrinks_body {
        run.shrink(stance.height(now));
    }
}

#[cfg(test)]
mod tests;
