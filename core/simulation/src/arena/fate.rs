//! What hits, deaths and new lives do to the characters of a run (0x14106bbf0, 0x141065350, 0x14102a1f0, 0x141070a60 and 0x141064600 in
//! KovaaKs, docs/porting-followup.md, C-107).

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

use super::Arena;
use super::aim::Trigger;
use super::being::{Being, Wits};
use super::cells::{Ball, Watch};
use super::health::By;
use super::lives::Terms;
use super::objects::Deed;
use super::places::Guest;
use super::role::Corpse;
use super::sight::Around;
use crate::SIMULATION;
use crate::clocks::Clock;
use crate::zones::figure::Mind;
use crate::zones::passing::sort;
use contracts::scenario::map::Passage;
use geometry::space::Point;
use geometry::turns::{exact, quaternion};
use logic::When;
use physics::ground::Way;
use physics::heights::dice::Dice;
use physics::obstacles::{Probe, numbers, put};

/// Something that hits a character.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Blow {
    /// The damage. Below 0, it heals.
    pub damage: f64,
    /// The number of the character that did it, if one did.
    pub by: Option<usize>,
    /// Where it came from.
    pub from: Point,
    /// How far it pushes a character that stands, and one in the air.
    pub push: [f64; 2],
}

impl Blow {
    /// Returns damage that pushes nobody.
    pub(super) fn still(damage: f64, by: Option<usize>) -> Self {
        Self {
            damage,
            by,
            from: Point::default(),
            push: [0.0; 2],
        }
    }
}

/// Returns the direction of a way, which stays as it is if it is very short (0x141063480).
fn direction(way: Point) -> Point {
    if way.dot(way) > SIMULATION.arena_place.short {
        way.unit()
    } else {
        way
    }
}

/// Draws how far a character is away from the place where it appears. Nothing is drawn if there is no choice.
fn drawn([least, most]: [Point; 2], dice: &mut Dice) -> Point {
    if least == most {
        return least;
    }
    let z = dice.span([least.z, most.z]);
    let y = dice.span([least.y, most.y]);
    let x = dice.span([least.x, most.x]);
    Point::new(x, y, z)
}

impl Arena<'_> {
    /// Ends the run, if it still goes on. Its projectiles are gone at once, and what the player has reached by now counts, also if that is in the middle
    /// of a hit (0x1411ec590, 0x1411eba20 and 0x141293120).
    pub(super) fn end_run(&mut self) {
        if self.is_over {
            return;
        }
        self.result = Some((self.points(), self.score.sums()));
        self.is_over = true;
        self.end_darts();
    }

    /// Lets something hit a character, unless nothing can hurt it or the run is over. All weapons, projectiles, abilities and zones do so (0x141451620 and
    /// 0x14106fa10).
    pub fn hurt(&mut self, index: usize, blow: &Blow) {
        let being = &self.all[index];
        if !self.is_over && !being.health.is_protected && !being.figure.is_recalled() {
            self.strike(index, blow);
        }
    }

    /// Lets something hit a character in any case (0x14106bbf0). A bot looks for a new target then, also after a hit without damage.
    pub fn strike(&mut self, index: usize, blow: &Blow) {
        self.within(index, |arena| arena.suffer(index, blow));
    }

    /// Lets a character take a hit in its own time.
    fn suffer(&mut self, index: usize, blow: &Blow) {
        let now = self.now;
        self.push(index, blow);
        if blow.damage < 0.0 {
            self.all[index].health.heal(-blow.damage);
            return;
        }
        let thief = blow.by.filter(|by| *by != index);
        if let Some(thief) = thief {
            let being = &mut self.all[thief];
            let share = being.member.traits.theft * SIMULATION.arena_place.share;
            being.health.heal(blow.damage * share);
            self.mark(thief, index);
        }
        if !self.all[index].health.is_alive() {
            return;
        }
        self.feel(index, blow);
        let by = match blow.by {
            None => By::Nothing,
            Some(by) if by == index => By::Itself,
            Some(by) if self.seen[index].is_mate(&self.seen[by]) => By::Mate,
            Some(_) => By::Other,
        };
        let being = &mut self.all[index];
        let hit = being.health.hit(blow.damage, by, now);
        if let Some(by) = blow.by.filter(|_| hit.counts) {
            being.attackers[by] = true;
        }
        let taken = being.health.taken;
        if hit.kills {
            self.count_kills(index, blow.by);
            self.fall(index);
        }
        let most = self.stage.limits.damage;
        if most > 0.0 && most < taken {
            self.end_run();
        }
    }

    /// Pushes a character away from where a hit came from (0x141063480), also if that heals it (0x14106bbf0 and 0x14106c3d0). The game multiplies
    /// the speed by 100 and divides it by the mass, which is 100 for everybody (0x142b2d290 and 0x142b2c560).
    fn push(&mut self, index: usize, blow: &Blow) {
        let being = &mut self.all[index];
        let [ground, air] = blow.push;
        let factor = if being.figure.stands() { ground } else { air };
        let way = direction(being.figure.middle() - blow.from);
        let traits = being.member.traits;
        let speed = factor * blow.damage.abs() * traits.lightness;
        being.figure.push(way * speed);
    }

    /// Lets a bot notice a hit: its abilities and its way of moving do if somebody else did it, its aim always does, and it may take who
    /// did it as its target.
    fn feel(&mut self, index: usize, blow: &Blow) {
        let now = self.now;
        let being = &mut self.all[index];
        if blow.by != Some(index) {
            being.figure.feel_pain(blow.damage, now);
            if let Mind::Pilot(pilot) = &mut being.figure.mind {
                pilot.hit(blow.damage, now, &mut being.dice);
            }
        }
        self.obey(index, now);
        self.think(index, |wits, around, now, dice| {
            around.aim.flinch(&around.eyes, &mut around.view, dice);
            if let Some(by) = blow.by {
                wits.meet(by, around, now, dice);
            }
        });
    }

    /// Notices for the difficulty that the player has killed a character of another team, once for each that has taken some of its health
    /// (0x14106bbf0).
    fn count_kills(&mut self, index: usize, by: Option<usize>) {
        let is_foe = |by: usize| !self.seen[index].is_mate(&self.seen[by]);
        if by.is_some_and(|by| Some(by) == self.player && is_foe(by)) {
            let count = self.all[index]
                .attackers
                .iter()
                .filter(|has_hit| **has_hit)
                .count();
            (0..count).for_each(|_| self.adapted.kill());
        }
    }

    /// Lets a character die in its own time, for which all others that have taken some of its health get something.
    pub(super) fn fall(&mut self, index: usize) {
        for other in 0..self.all.len() {
            if other != index && self.all[index].attackers[other] {
                self.within(other, |arena| arena.credit(other, index));
            }
        }
        self.within(index, |arena| arena.die(index));
    }

    /// Gives a character what it gets for a kill. Its health for that is a hit by itself with as much damage below 0 (0x141070410), so without
    /// such health it is one without damage, and with less than 0 it hurts. Only what the player kills gives more time or ends the run
    /// (0x1411f2030 and `GotKillCredit` of the Blueprint `FPSCharacter`).
    fn credit(&mut self, index: usize, victim: usize) {
        let counts = !self.all[victim].member.traits.is_uncounted;
        let killer = &mut self.all[index];
        killer.figure.win_charges(self.now);
        let prize = Blow::still(-killer.member.traits.bounty, Some(index));
        self.strike(index, &prize);
        let killer = &mut self.all[index];
        killer.kills += u32::from(counts);
        let kills = killer.kills;
        self.reward(index, victim);
        if self.player == Some(index) {
            self.refill();
            let most = self.stage.limits.kills;
            if most > 0 && most <= kills {
                self.end_run();
            }
        }
    }

    /// Lets a character die (0x141065350). First, its recording ends with all that this does. It lets go of its trigger before it loses its
    /// health, so if something else than damage kills it, a charged weapon still shoots. A bot that has lost its last life stays as it is until the next timers take it away, only without its
    /// controller (`RanOutOfLives` of the Blueprint `FPSCharacter` and 0x141034ee0). All others leave the objects of the map at once (0x142a08820).
    pub(super) fn die(&mut self, index: usize) {
        let now = self.now;
        let being = &mut self.all[index];
        let is_bot = being.wits.is_some();
        if let Mind::Pilot(pilot) = &mut being.figure.mind {
            pilot.feel_life(being.health.is_alive());
        }
        being.figure.end_track(now);
        self.obey_track(index);
        self.leave_corpse(index);
        let being = &mut self.all[index];
        if being.lives.lose() && is_bot {
            being.is_gone = true;
            self.recorders.end(index);
            Clock::Leave.list(index, &self.ledger).soon(0);
            self.refresh(index);
            self.end(index);
            return;
        }
        being.lives.deaths += 1;
        self.end(index);
        self.use_trigger(index, Trigger::Release);
        let being = &mut self.all[index];
        being.health.left = 0.0;
        being.figure.leave(now);
        self.refresh(index);
        self.touch(index);
        if !is_bot {
            self.lower_sights(index);
        }
        self.wait(index);
        if is_bot {
            self.give_way(index);
        }
    }

    /// Lets a character that dies leave a body behind for some time, which only takes places in the queue here. If its model forbids that, its last body
    /// stays too. The first settings of the game hide all of them (0x14106b440).
    fn leave_corpse(&mut self, index: usize) {
        let corpse = self.all[index].corpse;
        if corpse != Corpse::Nothing && !SIMULATION.arena_lives.hides_husks {
            self.recorders.fall(index, corpse == Corpse::Loose);
            Clock::Husk
                .list(index, &self.ledger)
                .set(0, self.time + SIMULATION.arena_lives.husk);
        }
    }

    /// Ends the run if the player has just lost his last life, or if no bot is left (0x1411f1e60).
    fn end(&mut self, index: usize) {
        let being = &self.all[index];
        let is_out = being.wits.is_none() && being.lives.is_out();
        let mut bots = self.all.iter().filter(|being| being.wits.is_some());
        if is_out || bots.all(|bot| bot.is_gone) {
            self.end_run();
        }
    }

    /// Takes a bot out of the run that is gone for good (0x141034ee0).
    pub(super) fn take_away(&mut self, index: usize) {
        let now = self.now;
        let being = &mut self.all[index];
        self.recorders.leave(index);
        if std::mem::replace(&mut being.has_left, true) {
            return;
        }
        being.figure.leave(now);
        self.refresh(index);
        self.touch(index);
    }

    /// Lets a dead character wait until it comes back. Those of a group wait until all of them are dead (0x141064120 and 0x141073330).
    fn wait(&mut self, index: usize) {
        let being = &mut self.all[index];
        let terms = being.member.terms;
        if being.wits.is_none() {
            let [least, _] = terms.delay;
            being.again = Some(if least > 0.0 {
                self.time + least
            } else {
                f64::NEG_INFINITY
            });
        }
        if terms.group == 0 || being.wits.is_none() {
            self.wait_for(index, &terms);
            return;
        }
        let is_in = |being: &Being| {
            being.wits.is_some() && !being.has_left && being.member.terms.group == terms.group
        };
        if self
            .all
            .iter()
            .any(|being| is_in(being) && being.health.is_alive())
        {
            return;
        }
        for other in 0..self.all.len() {
            if is_in(&self.all[other]) {
                self.wait_for(other, &terms);
            }
        }
    }

    /// Begins the time until a character comes back. The player can come back earlier by hand, and else waits for the longest one.
    fn wait_for(&mut self, index: usize, terms: &Terms) {
        let being = &mut self.all[index];
        let [_, most] = terms.delay;
        let terms = if being.wits.is_some() {
            *terms
        } else {
            Terms {
                delay: [most; 2],
                ..*terms
            }
        };
        if being.lives.wait(&terms, self.time, &mut being.dice) {
            self.within(index, |arena| arena.respawn(index));
        }
    }

    /// Lets the controller of a dead bot forget what it did and let go of its keys. With a rotation, the next bot takes its place after that
    /// (0x14102a1f0).
    fn give_way(&mut self, index: usize) {
        let now = self.now;
        let being = &mut self.all[index];
        if let Mind::Pilot(pilot) = &mut being.figure.mind {
            pilot.die(now, &mut being.dice);
        }
        self.obey(index, now);
        let being = &mut self.all[index];
        let has_turned = being.turns.is_some();
        let loss = being.turn_over([now, self.time], &Clock::Relic.list(index, &self.ledger));
        if has_turned && !being.member.keeps {
            self.recorders.renew(index, being);
            self.recorders.load(index, being);
        }
        if being.is_gone && !being.has_left {
            self.recorders.end(index);
            Clock::Leave.list(index, &self.ledger).soon(0);
        }
        if let Some(damage) = loss {
            self.strike(index, &Blow::still(damage, Some(index)));
        }
        let being = &mut self.all[index];
        if has_turned {
            being.load_sights(&mut self.simple);
        }
        let being = &mut self.all[index];
        let brain = being.member.brain.as_ref();
        if let Mind::Pilot(pilot) = &mut being.figure.mind {
            let nature = brain
                .filter(|_| has_turned)
                .map(|brain| brain.nature.clone());
            pilot.start_anew(nature, now, &mut being.dice);
        }
        if let Some(brain) = brain.filter(|_| has_turned) {
            let ways = [brain.is_aimless, brain.sees_through];
            self.plan_changes(index);
            self.think(index, |wits, around, now, dice| {
                wits.load(ways, around, now, dice)
            });
            self.all[index].figure.wish(now);
        }
        self.obey(index, now);
        self.all[index].figure.halt_all();
        self.unmark(index);
        self.refresh(index);
    }

    /// Lets the player come back before his time is over, because he has pressed the key for shooting or for jumping, if he may already
    /// (0x141139150 and 0x141137230). The timer for that ran out at the end of an earlier frame, as soon as its time was over (0x141065350).
    pub(super) fn return_by_hand(&mut self, index: usize) {
        let latest = self.start + SIMULATION.arena.early;
        if self.all[index].again.is_some_and(|time| latest >= time) {
            self.within(index, |arena| arena.respawn(index));
        }
    }

    /// Lets a character come back as if it were new (0x141070a60).
    pub(super) fn respawn(&mut self, index: usize) {
        let walls = self.stage.walls;
        let being = &mut self.all[index];
        being
            .figure
            .renew(being.lives.is_new, self.now, being.sway(), |from, to| {
                walls.has_room(from, to)
            });
        self.obey_track(index);
        let being = &mut self.all[index];
        being.health.fill();
        being.attackers.fill(false);
        being.lives.forget();
        being.arms.fill();
        being.figure.come_to();
        (being.passage, being.again) = (None, None);
        for clock in [Clock::Daze, Clock::Passage] {
            clock.list(0, &being.ledger).set(0, f64::INFINITY);
        }
        self.place(index);
    }

    /// Tells whether no body of another one is in a place where a character wants to appear (0x14106e520).
    fn is_clear(&self, index: usize, middle: Point) -> bool {
        let being = &self.all[index];
        let room = being.member.room;
        let half = Point::new(0.0, 0.0, being.half_room());
        let way = [middle - half, middle + half];
        let radius = room.width * SIMULATION.arena_place.apart;
        let mut others = (0..self.all.len()).filter(|other| *other != index);
        room.is_loose
            || !others.any(|other| self.parts(other).any(|(part, _)| part.meets(&way, radius)))
    }

    /// Returns the view out of which a bot appears, if the player has one. That is the one of the camera in his eyes, also if another one is
    /// behind him (0x141068ac0).
    fn watch(&self) -> Option<Watch> {
        let player = self.player?;
        let gaze = self.all[player].member.gaze?;
        let seen = &self.seen[player];
        Some(Watch {
            place: seen.end.middle,
            view: self.all[player].figure.lens(),
            angle: gaze.angle,
            distance: gaze.distance,
            is_inverted: gaze.is_inverted,
        })
    }

    /// Returns where a character can appear now: the number of the place, and where its middle is. Bots that are gone still count until they are
    /// taken out, and so do those of free play, which wait far above the map.
    pub(super) fn find_place(&mut self, index: usize) -> Option<(usize, Point)> {
        let room = self.all[index].member.room;
        let radius = room.apart.max(room.width * SIMULATION.arena_place.apart);
        self.balls.clear();
        if radius > 0.0 {
            let others = self
                .seen
                .iter()
                .zip(&self.all)
                .filter(|(_, being)| !being.has_left);
            self.balls.extend(others.map(|(seen, _)| Ball {
                middle: seen.end.middle,
                radius,
            }));
            if self.frames <= 1 && self.recorders.has_earlier() {
                let middle = SIMULATION.arena_lives.birth.into();
                self.balls.extend([Ball { middle, radius }]);
            }
        }
        let watch = self.watch().filter(|_| self.all[index].wits.is_some());
        let being = &mut self.all[index];
        let guest = Guest {
            name: &being.member.name,
            team: being.slot.mask(),
        };
        let around = (self.balls.as_slice(), watch.as_ref());
        let (place, point) =
            self.search
                .choose(self.stage.places, &guest, around, &mut being.dice)?;
        let lift = Point::new(0.0, 0.0, room.lift);
        let middle = point + drawn(room.offset, &mut being.dice) + lift;
        self.is_clear(index, middle).then_some((place, middle))
    }

    /// Puts a character where it can appear, where it touches nothing until it is there (0x142b7b730). If that is nowhere, it looks again with
    /// the next timers (0x141064600).
    pub(super) fn place(&mut self, index: usize) {
        let now = self.now;
        let Some((place, middle)) = self.find_place(index) else {
            self.all[index].lives.seek();
            return;
        };
        let being = &mut self.all[index];
        if let Mind::Pilot(pilot) = &mut being.figure.mind {
            pilot.take_path(place, now, &mut being.dice);
        }
        being.figure.come(middle, now);
        being.figure.face(self.stage.places[place].view);
        let is_first = being.lives.arrive();
        self.refresh(index);
        self.touch(index);
        if is_first {
            self.show(index);
        }
        let being = &mut self.all[index];
        being.health.protect(being.member.traits.protection, now);
        being.trails.forget(being.figure.own_skills());
        being.grasp();
        self.begin_way(index);
        self.appear(index, place);
    }

    /// Lets the controller of a character begin a new life at a place (0x14102f7a0).
    fn appear(&mut self, index: usize, place: usize) {
        let now = self.now;
        if self.all[index].wits.is_some() {
            self.recorders.wake(index);
        }
        let view = self.stage.places[place].view;
        let sense = self.all[index].sense(false, None, self.beat_of(index));
        self.think(index, |wits, around, _, dice| {
            wits.forget();
            around.eyes.target = None;
            around.aim.clear(&around.eyes, &mut around.view, dice);
        });
        let being = &mut self.all[index];
        if let Mind::Pilot(pilot) = &mut being.figure.mind {
            pilot.appear(&sense, now, &mut being.dice);
        }
        being.figure.begin_tries(now);
        match &mut being.figure.mind {
            Mind::Player(hands) => hands.appear(view),
            Mind::Pilot(pilot) => {
                let past = pilot.have_appeared(now, &mut being.dice);
                for (clock, due) in [Clock::Answer, Clock::Learn].into_iter().zip(past) {
                    if due < f64::INFINITY {
                        clock.list(0, &being.ledger).add(When::At(due));
                    }
                }
            }
        }
        self.obey(index, now);
        self.think(index, |wits, around, now, dice| {
            wits.begin(around, now, dice)
        });
        self.refresh(index);
    }

    /// Begins the recording that comes each time that a character appears (0x14106d320).
    pub(super) fn play_first(&mut self, index: usize) {
        let now = self.now;
        let being = &mut self.all[index];
        being.figure.mind.play_first(now, &mut being.dice);
        self.obey(index, now);
    }

    /// Lets a character be there from now on, if nobody is in its place, and else come back anew a little later. What it touches there
    /// does something at once, and only then its health is full (offset 5636 of the Blueprint `FPSCharacter`). In any case, the recording for
    /// that waits for its next frame (offset 9017).
    pub(super) fn show(&mut self, index: usize) {
        self.all[index].lives.play();
        if !self.is_clear(index, self.all[index].figure.middle()) {
            self.all[index].lives.retry(self.time);
            return;
        }
        let was_away = self.all[index].figure.is_away();
        if was_away {
            self.all[index].figure.show();
            self.touch(index);
        }
        let being = &mut self.all[index];
        being.health.fill();
        being.lives.land();
        self.refresh(index);
        if was_away {
            self.clash(index);
        }
    }

    /// Lets the objects of the map notice a character after it has moved (0x142b7b730). First it comes to all that its capsule has passed
    /// on its way. After that, one of its parts after the other first leaves what
    /// it does not touch any more, and then comes to what it did not touch before. What that does takes effect at once. If it puts the
    /// character somewhere else, all parts notice that first, and then the part still comes to the rest that it touched before. Teleporters
    /// that lead to each other without a delay would never end in the game, and stop here after as many as there are objects.
    pub(super) fn touch(&mut self, index: usize) {
        if self.leaps > self.objects.len() {
            return;
        }
        self.leaps += 1;
        self.all[index].hang();
        self.pass_by(index);
        let bodies = self.stage.walls.bodies;
        let mut touch = self.all[index].touch(index, &self.seen[index]);
        for part in touch.order() {
            let base = self.met.len();
            let news = self.objects.iter_mut().enumerate();
            let news = news.filter_map(|(object, it)| {
                it.is_new(&touch, part, |part| bodies.notices(object, || part.probe()))
                    .then_some(object)
            });
            self.met.extend(news);
            for place in base..self.met.len() {
                let object = &mut self.objects[self.met[place]];
                if let Some(deed) = object.begin(&touch, part, self.time) {
                    self.do_deed(index, deed);
                    self.all[index].hang();
                    touch = self.all[index].touch(index, &self.seen[index]);
                }
            }
            self.met.truncate(base);
        }
        self.leaps -= 1;
    }

    /// Lets a character come to all objects that its capsule touched on its ways in the last frame, in the order in which it did.
    fn pass_by(&mut self, index: usize) {
        let base = self.passed.len();
        if !self.all[index].figure.is_hidden() {
            let figure = &self.all[index].figure;
            let objects = self.objects.iter().enumerate();
            let bodies = self.stage.walls.bodies;
            let shows = |object: usize, way: &Way| {
                bodies.notices(object, || Probe::moving(&way.capsule, way.step))
            };
            let passed = objects.filter_map(|(object, it)| {
                Some((
                    figure.passes(it.corners(), |way| shows(object, way))?,
                    object,
                ))
            });
            self.passed.extend(passed);
            sort(&mut self.passed[base..]);
        }
        self.all[index].figure.forget_ways();
        let mut touch = self.all[index].touch(index, &self.seen[index]);
        for place in base..self.passed.len() {
            let (_, object) = self.passed[place];
            if let Some(deed) = self.objects[object].begin(&touch, 0, self.time) {
                self.do_deed(index, deed);
                self.all[index].hang();
                touch = self.all[index].touch(index, &self.seen[index]);
            }
        }
        self.passed.truncate(base);
    }

    /// Does what the objects of the map want.
    pub(super) fn do_deeds(&mut self) {
        let mut next = 0;
        while let Some((index, deed)) = self.deeds.get(next).copied() {
            next += 1;
            self.within(index, |arena| arena.do_deed(index, deed));
        }
        self.deeds.clear();
    }

    /// Does to a character what an object of the map wants.
    fn do_deed(&mut self, index: usize, deed: Deed) {
        match deed {
            Deed::Move(passage) => self.lead_away(index, passage),
            Deed::Throw(speed) => self.all[index].figure.throw(speed),
            Deed::Hurt(damage) => self.hurt(index, &Blow::still(damage, None)),
            Deed::Kill => self.fall(index),
        }
    }

    /// Lets a teleporter take a character, at once or after a time, and never if that is below 0. While one waits to do that, all others do
    /// nothing (0x141074f00).
    fn lead_away(&mut self, index: usize, passage: Passage) {
        let being = &mut self.all[index];
        if being.passage.is_some() {
            return;
        }
        if passage.delay > 0.0 {
            being.passage = Some(passage);
            Clock::Passage
                .list(0, &being.ledger)
                .set(0, self.now + passage.delay);
        } else if passage.delay == 0.0 {
            self.teleport(index, &passage);
        }
    }

    /// Lets a teleporter take a character that has waited for it. Until that is over, all others still do nothing, also the one in which the
    /// character arrives (0x141074f00). Who has died by then waits for the teleporter of its next life, if for any.
    pub(super) fn go_through(&mut self, index: usize) {
        let being = &self.all[index];
        let Some(passage) = being.passage else { return };
        let deaths = being.lives.deaths;
        self.teleport(index, &passage);
        let being = &mut self.all[index];
        being.passage.take_if(|_| being.lives.deaths == deaths);
    }

    /// Puts a character where a teleporter leads, if there is room for it, where objects notice it at once, and its body turns too. In any
    /// case its controller looks another way and it stands still then (0x1410752b0 and 0x142a0c050).
    pub(super) fn teleport(&mut self, index: usize, passage: &Passage) {
        let being = &self.all[index];
        let up = being.member.room.lift * passage.rise;
        let mut capsule = self.seen[index].capsule;
        capsule.middle = passage.place + Point::new(0.0, 0.0, up);
        let [roll, pitch, yaw] = passage.rotation.degrees();
        let view = [yaw, pitch, roll];
        capsule.axis = passage.rotation.apply(Point::new(0.0, 0.0, 1.0));
        let own = numbers(capsule.turn.unwrap_or_default());
        capsule.turn = Some(exact(put(
            quaternion([pitch, yaw, roll].map(|angle| angle as f32)),
            own,
        )));
        self.show_others(index);
        let step = self.all[index].figure.free_step(&capsule, false);
        if let Some(step) = step {
            let figure = &mut self.all[index].figure;
            figure.jump_to(capsule.middle + step);
            figure.face(view);
            self.refresh(index);
            self.touch(index);
        }
        let figure = &mut self.all[index].figure;
        figure.rig.lead = view;
        if let Mind::Player(hands) = &mut figure.mind {
            hands.turn(view);
        }
        figure.stand_still();
        self.refresh(index);
    }

    /// Lets a bot do something with its targets, for which it looks around. Nothing happens to a player. A camera on a body that leans stays as it is until
    /// the bot turns it.
    pub(super) fn think(
        &mut self,
        index: usize,
        act: impl FnOnce(&mut super::targets::Seeker, &mut Around, f64, &mut Dice),
    ) {
        let (now, locks_head) = (self.now, self.locks_head());
        let being = &mut self.all[index];
        let eyes = being.eyes(&self.seen, (index, locks_head), [now, self.time]);
        let (leads, mut view) = (being.leads(), being.figure.mind.view());
        let Some(Wits { seeker, aim }) = &mut being.wits else {
            return;
        };
        view[1] = being.figure.raised();
        aim.hold(being.figure.is_level.then_some(being.figure.rig));
        let mut around = Around {
            walls: self.stage.walls,
            all: &self.seen,
            index,
            leads,
            aim,
            eyes,
            view,
        };
        act(seeker, &mut around, now, &mut being.dice);
        let view = around.view;
        if aim.turned() {
            let turn = being.figure.turn();
            being.figure.mind.look(view);
            being.figure.straighten();
            being.figure.rig = aim.rig().unwrap_or(being.figure.rig);
            being.figure.aim_from(turn);
        }
        if let Some(trigger) = aim.trigger() {
            self.use_trigger(index, trigger);
        }
    }
}
