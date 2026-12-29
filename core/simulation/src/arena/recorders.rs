//! The queue of the game: in which order everything has its step in a frame, and what is new in it (docs/porting-followup.md, C-107).

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

use super::being::Being;
use crate::SIMULATION;
use logic::{Ledger, When};
use std::collections::VecDeque;

/// The parts of a bot that have a step as it is made, in the order of the game: its controller with two parts, and its body with six of them
/// (0x141034450 and 0x14105d270). Its weapons and what holds these come after them.
const MADE: [Part; 10] = [
    Part::Mind,
    Part::Ways,
    Part::Actions,
    Part::Body,
    Part::Walk,
    Part::Model,
    Part::Limb,
    Part::Limb,
    Part::Limb,
    Part::Limb,
];

/// A part of a bot that has a step for as long as it is there, in the order in which they end. All but the first two end as it leaves for good
/// (0x14102cdd0, 0x141065830, 0x142a01bd0 and 0x142a06090).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Part {
    /// Its controller, whose step ends as it dies (0x142a09520).
    Mind,
    /// The part of its controller for actions, whose step ends by itself in its first frame (0x1433630c0).
    Actions,
    /// What holds its abilities (0x141053050).
    Kit,
    /// The weapon with this number.
    Weapon(usize),
    /// What holds its weapons (0x14107f120).
    Rack,
    /// The part of its body that moves it.
    Walk,
    /// Its model.
    Model,
    /// Another part of its body.
    Limb,
    /// Its body.
    Body,
    /// The part of its controller for ways.
    Ways,
}

/// Something that lives in the first part of a frame, because its step waits for no other one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    /// What holds the abilities of the character with this number, which hears the keys for them.
    Kit(usize),
    /// What holds the weapons of a character.
    Rack(usize),
    /// The controller of a character.
    Mind(usize),
    /// The movement of a character whose controller has no step, so that it waits for nothing.
    Walk(usize),
    /// The ability with this number of a character: first the number of that one.
    Skill([usize; 2]),
    /// The weapon that only this ability shoots.
    Gun([usize; 2]),
    /// The weapon with this number of a character.
    Weapon([usize; 2]),
    /// The object of the map with this number.
    Object(usize),
    /// The projectile with this number, which flies. Its own step waits for that.
    Dart(usize),
    /// The own step of a projectile that lies still.
    Burn(usize),
    /// The time line by which the view of a character sways after a landing (`CameraViewBob` of the Blueprint `FPSCharacter`).
    Sway(usize),
    /// The time line by which a character gets its speed back after a hit (`UnTag`).
    Slow(usize),
}

impl Step {
    /// Returns the number of the character to which it belongs, if it is none of the map.
    pub fn index(self) -> Option<usize> {
        match self {
            Self::Kit(index) | Self::Rack(index) | Self::Mind(index) | Self::Walk(index) => {
                Some(index)
            }
            Self::Sway(index) | Self::Slow(index) => Some(index),
            Self::Skill([index, _]) | Self::Gun([index, _]) | Self::Weapon([index, _]) => {
                Some(index)
            }
            Self::Object(_) | Self::Dart(_) | Self::Burn(_) => None,
        }
    }
}

/// Who has a place in the queue of the game.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Owner {
    /// Nobody.
    Nobody,
    /// Something that lives in the first part of a frame.
    Step(Step),
    /// Something else: a recorder, which lives later, or what does nothing that counts.
    Other,
}

/// Something that gets a step during a frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fresh {
    /// The projectile with this number, which flies first.
    Dart(usize),
    /// The own step of that projectile, which waits until it has flown.
    Burn(usize),
    /// The new abilities of the character with this number.
    Skills(usize),
    /// The weapon that the next bot of a rotation has and the last one had not: the number of the character, and that of the weapon.
    Weapon([usize; 2]),
    /// The recorder of the character with this number.
    Recorder(usize),
    /// A time line that has begun to play.
    Reel(Step),
}

/// What has a step in each frame, and in which order. Everything gets a place as its step goes on, and gives it away as that goes off (0x142b268b0,
/// 0x14304fe10, 0x14304cc40 and 0x1430424c0). A free place is taken again before the end, the one that became free last first (0x14180bdc0). So what
/// was made late can live first.
///
/// Each bot is there twice. The game makes all of them as it loads the scenario for free play, and takes these away as the run begins. Their numbers
/// come after those of all characters.
#[derive(Debug)]
pub struct Recorders {
    /// Where all recorders write down that their step goes on, which is a timer that runs soon, or off, which is one that never runs.
    ledger: Ledger,
    /// Who has each place.
    places: Vec<Owner>,
    /// The places that are free, the one that became free last at the end.
    free: Vec<usize>,
    /// Whose recorders have a step in this frame: first those who had one as it began, and then those who got one since. Nobody gets a second turn.
    queue: Vec<usize>,
    /// How many of them had one as the frame began.
    old: usize,
    /// What has got a step since the queue has last taken in what is new.
    fresh: Vec<Option<Fresh>>,
    /// The places among these that somebody has left again, the last one at the end.
    gaps: Vec<usize>,
    /// What still has its turn in this group of the queue, or in the next one.
    waiting: VecDeque<Fresh>,
    /// What lives first in this frame, with its place, in the order in which the queue comes to it.
    turns: Vec<(usize, Step)>,
    /// The number of each character, in the order in which their controllers live in this frame. Those whose controller has no step come first.
    order: Vec<usize>,
    /// The first place at which the queue comes to the controller of each character: that of itself, or of something that waits for it.
    leads: Vec<usize>,
    /// Whether the controller of each of them has a step.
    led: Vec<bool>,
    /// Whether something has got or lost its step in the first part of a frame since both orders were made.
    is_stale: bool,
    /// The place of the recorder of each character, if it has a step.
    films: Vec<Option<usize>>,
    /// The number of each character and of each ability that it has, with its place. A second one is that of the weapon that only this ability shoots.
    skills: Vec<([usize; 2], usize)>,
    /// The number of each bot and a part of it, with the place of that.
    parts: Vec<(usize, Part, usize)>,
    /// The number of each projectile, the place of its own step, and that of its movement until that stops.
    darts: Vec<(usize, usize, Option<usize>)>,
    /// The time lines that play, with the place of each.
    reels: Vec<(Step, usize)>,
    /// The number of each character whose last body still lies there, with the places of that: that of its model, and one for
    /// after the physics if it falls.
    husks: Vec<(usize, [Option<usize>; 2])>,
    /// The places of the objects of the map, in the order of its list.
    map: Vec<usize>,
    /// How many characters there are.
    count: usize,
    /// How long the sky of the level still has a step, and its place, until it gives that away.
    sky: Option<(f32, usize)>,
}

impl Recorders {
    /// Returns the order for a number of characters, whose recorders all have no step yet (0x141046430).
    pub fn new(count: usize) -> Self {
        let mut films = Vec::new();
        films.resize(count, None);
        Self {
            ledger: Ledger::new(),
            places: Vec::new(),
            free: Vec::new(),
            queue: Vec::new(),
            old: 0,
            fresh: Vec::new(),
            gaps: Vec::new(),
            waiting: VecDeque::new(),
            turns: Vec::new(),
            order: Vec::new(),
            leads: Vec::new(),
            led: Vec::new(),
            is_stale: true,
            films,
            skills: Vec::new(),
            parts: Vec::new(),
            darts: Vec::new(),
            reels: Vec::new(),
            husks: Vec::new(),
            map: Vec::new(),
            count,
            sky: None,
        }
    }

    /// Begins with what the level has before it knows any scenario: of the player, what holds his abilities, what holds his weapons, and his controller. The
    /// sky is there too, and gives its place away because it has nothing to do without a day of its own (offset 499 of the Blueprint `BP_GoodSky`).
    pub fn open(&mut self, player: usize) {
        self.fit(player, Part::Kit);
        self.sky = Some((SIMULATION.arena_lives.sky as f32, self.take(Owner::Other)));
        self.fit(player, Part::Rack);
        self.fit(player, Part::Mind);
    }

    /// Gives a place to an ability, or to the weapon that only it shoots.
    fn own(&mut self, name: [usize; 2], step: Step) {
        let [index, _] = name;
        let owner = self.owner(index, step);
        let place = self.take(owner);
        self.skills.extend([(name, place)]);
    }

    /// Returns who has the place of something that belongs to a character. What bots of free play have does nothing.
    fn owner(&self, index: usize, step: Step) -> Owner {
        if index < self.count {
            Owner::Step(step)
        } else {
            Owner::Other
        }
    }

    /// Gives places to the new abilities of a character, each of them before the weapon that only it shoots (0x141053330 and 0x141040b40).
    pub fn renew(&mut self, index: usize, being: &Being) {
        self.add(Fresh::Skills(index));
        for skill in being.figure.own_skills() {
            let name = [index, skill];
            self.own(name, Step::Skill(name));
            if being
                .figure
                .gun(skill)
                .is_some_and(|gun| being.arms.arm(being.arms.slots() + gun).is_some())
            {
                self.own(name, Step::Gun(name));
            }
        }
    }

    /// Lets the weapons of a character have a step if a profile has loaded them, one after the other (0x14107f9b0). One that had none gets a place, and one
    /// that is not there any more gives its place away (0x141090980 and 0x142a09520).
    pub fn load(&mut self, index: usize, being: &Being) {
        self.hear();
        for weapon in 0..being.arms.slots() {
            let part = Part::Weapon(weapon);
            let had = self
                .parts
                .iter()
                .any(|(bot, own, _)| (*bot, *own) == (index, part));
            let has = being.arms.arm(weapon).is_some();
            if had && !has {
                self.drop_first(|own| own == (index, part));
            } else if has && !had {
                self.fit(index, part);
                self.put(Fresh::Weapon([index, weapon]));
            }
        }
    }

    /// Gives places to everything of a new bot (0x141034450): to its controller and its body, its weapons, what holds these, its abilities, and what holds
    /// these. The controller of an entry without a file gives its place away again before the bot gets its body (0x1410322c0). The abilities of a bot may have a number of their own, because they end apart from it.
    pub fn make(&mut self, [index, skills]: [usize; 2], being: &Being) {
        for part in MADE {
            if part == Part::Body && !being.slot.has_file {
                self.end(index);
            }
            self.fit(index, part);
        }
        self.load(index, being);
        self.fit(index, Part::Rack);
        self.renew(skills, being);
        self.fit(index, Part::Kit);
    }

    /// Returns the number that a bot of free play has here, out of that of the character that takes its place, and the number of the first abilities of
    /// one in a rotation, which end by themselves.
    pub fn earlier(&self, index: usize) -> [usize; 2] {
        [self.count + index, 2 * self.count + index]
    }

    /// Tells whether a bot is still there.
    pub fn is_there(&self, index: usize) -> bool {
        self.parts.iter().any(|(bot, ..)| *bot == index)
    }

    /// Tells whether bots of free play are still there.
    pub fn has_earlier(&self) -> bool {
        self.parts.iter().any(|(index, ..)| *index >= self.count)
    }

    /// Gives places to the objects of the map that have a step, in the order of its list. As the map is built once more, those of the old one do nothing any
    /// more. They keep their places until the engine collects garbage, which is after more than a minute (0x1409d8190, 0x1429f01e0 and 0x14305bfb0).
    pub fn lay(&mut self, objects: impl Iterator<Item = usize>) {
        for place in self.map.drain(..) {
            self.places[place] = Owner::Other;
        }
        for object in objects {
            let place = self.take(Owner::Step(Step::Object(object)));
            self.map.extend([place]);
        }
    }

    /// Gives a place to a part of a bot.
    fn fit(&mut self, index: usize, part: Part) {
        let owner = match part {
            Part::Mind => self.owner(index, Step::Mind(index)),
            Part::Kit => self.owner(index, Step::Kit(index)),
            Part::Rack => self.owner(index, Step::Rack(index)),
            Part::Weapon(weapon) => self.owner(index, Step::Weapon([index, weapon])),
            Part::Actions | Part::Walk | Part::Model | Part::Limb | Part::Body | Part::Ways => {
                Owner::Other
            }
        };
        let place = self.take(owner);
        self.parts.extend([(index, part, place)]);
    }

    /// Lets the controller of a bot have a step from now on if it has none, because its bot gets a place (0x14102f7a0). It has nothing to do in the same frame,
    /// because nobody can see the bot then.
    pub fn wake(&mut self, index: usize) {
        if !self
            .parts
            .iter()
            .any(|(bot, part, _)| (*bot, *part) == (index, Part::Mind))
        {
            self.hear();
            self.fit(index, Part::Mind);
        }
    }

    /// Takes the place of the controller of a bot away that has died for good or that belongs to free play, and tells whether it had one.
    pub fn end(&mut self, index: usize) -> bool {
        self.hear();
        self.drop_first(|(bot, part)| bot == index && part == Part::Mind)
    }

    /// Takes the places of all parts for actions away, whose first frame ends them in the order of these places.
    pub fn settle(&mut self) {
        self.hear();
        let mut last = None;
        while let Some(place) = self.next_action(last) {
            self.parts.retain(|(.., own)| *own != place);
            self.give(place);
            last = Some(place);
        }
    }

    /// Returns the place of the part for actions that comes after another place.
    fn next_action(&self, last: Option<usize>) -> Option<usize> {
        let actions = self
            .parts
            .iter()
            .filter(|(_, part, _)| *part == Part::Actions);
        actions
            .map(|(.., place)| *place)
            .filter(|place| last.is_none_or(|last| *place > last))
            .min()
    }

    /// Takes all places of a bot away that leaves for good: first those of its abilities, and then those of its parts.
    pub fn leave(&mut self, index: usize) {
        while let Some(([_, skill], _)) = self.skills.iter().find(|([bot, _], _)| *bot == index) {
            self.lose(index, *skill);
        }
        self.hear();
        while self.drop_first(|(bot, part)| bot == index && part < Part::Body) {}
        while let Some((step, _)) = self
            .reels
            .iter()
            .find(|(step, _)| step.index() == Some(index))
        {
            self.stop(*step);
        }
        while self.drop_first(|(bot, _)| bot == index) {}
    }

    /// Gives a place to a time line that begins to play, unless it already does (0x142b11ee0).
    pub fn play(&mut self, step: Step) {
        self.hear();
        if !self.reels.iter().any(|(own, _)| *own == step) {
            let place = self.take(Owner::Step(step));
            self.reels.extend([(step, place)]);
            self.put(Fresh::Reel(step));
        }
    }

    /// Takes the place of a time line away that is over (0x143051a80).
    pub fn stop(&mut self, step: Step) {
        self.hear();
        if let Some(at) = self.reels.iter().position(|(own, _)| *own == step) {
            let (_, place) = self.reels.remove(at);
            self.give(place);
        }
    }

    /// Gives places to the body that a character leaves behind as it dies, and which the physics may let fall. The last one goes if it is still there
    /// (0x14106b440).
    pub fn fall(&mut self, index: usize, is_loose: bool) {
        self.clear(index);
        let places = [true, is_loose].map(|has_step| has_step.then(|| self.take(Owner::Other)));
        self.husks.extend([(index, places)]);
    }

    /// Takes the places of the last body of a character away.
    pub fn clear(&mut self, index: usize) {
        self.hear();
        if let Some(at) = self.husks.iter().position(|(own, _)| *own == index) {
            let (_, places) = self.husks.remove(at);
            places
                .into_iter()
                .flatten()
                .for_each(|place| self.give(place));
        }
    }

    /// Takes the place of that part away which ends first of some, and tells whether there was one. Of two that are alike, that is the one that was
    /// made first.
    fn drop_first(&mut self, is_meant: impl Fn((usize, Part)) -> bool) -> bool {
        let parts = self.parts.iter().enumerate();
        let meant = parts.filter(|(_, (bot, part, _))| is_meant((*bot, *part)));
        let Some((at, _)) = meant.min_by_key(|(_, (_, part, _))| *part) else {
            return false;
        };
        let (_, _, place) = self.parts.remove(at);
        self.give(place);
        true
    }

    /// Notices that something has got a step.
    pub fn add(&mut self, fresh: Fresh) {
        self.hear();
        self.put(fresh);
    }

    /// Puts something that is new behind all others, or into the place that one of them has left last.
    fn put(&mut self, fresh: Fresh) {
        if let Some(gap) = self.gaps.pop() {
            self.fresh[gap] = Some(fresh);
        } else {
            self.fresh.extend([Some(fresh)]);
        }
    }

    /// Lets the queue take in what is new, as a group ends for which the engine waits (0x14304e390 and 0x14304bb50). Tells whether something waits for
    /// its turn.
    pub fn admit(&mut self) -> bool {
        self.hear();
        self.waiting.extend(self.fresh.drain(..).flatten());
        self.gaps.clear();
        !self.waiting.is_empty()
    }

    /// Lets a step go to the end of the queue, because it has waited for another one (0x143043ff0).
    pub fn put_off(&mut self, fresh: Fresh) {
        self.waiting.extend([fresh]);
    }

    /// Returns what has its turn next.
    pub fn take_next(&mut self) -> Option<Fresh> {
        self.hear();
        self.waiting.pop_front()
    }

    /// Gives places to a new projectile: first to its own step, and then to its movement (0x1429f02f0).
    pub fn shoot(&mut self, id: usize) {
        self.add(Fresh::Dart(id));
        let own = self.take(Owner::Other);
        let flight = self.take(Owner::Other);
        self.darts.extend([(id, own, Some(flight))]);
        self.is_stale = true;
    }

    /// Takes the place of the movement of a projectile away that lies still now (0x142b9cb40 and 0x142b7c7d0).
    pub fn land(&mut self, id: usize) {
        self.hear();
        let dart = self.darts.iter_mut().find(|(own, ..)| *own == id);
        if let Some(place) = dart.and_then(|(.., flight)| flight.take()) {
            self.give(place);
            self.is_stale = true;
        }
    }

    /// Takes all places of a projectile away that is gone.
    pub fn forget(&mut self, id: usize) {
        self.land(id);
        if let Some(at) = self.darts.iter().position(|(own, ..)| *own == id) {
            let (_, place, _) = self.darts.remove(at);
            self.give(place);
            self.is_stale = true;
        }
    }

    /// Takes the place of an ability away that a character has lost, after that of the weapon that only it shoots (0x141040bd0).
    pub fn lose(&mut self, index: usize, skill: usize) {
        self.hear();
        while let Some(at) = self
            .skills
            .iter()
            .rposition(|(name, _)| *name == [index, skill])
        {
            let (_, place) = self.skills.remove(at);
            self.give(place);
        }
    }

    /// Takes a place for somebody, and returns it.
    fn take(&mut self, owner: Owner) -> usize {
        self.is_stale |= matches!(owner, Owner::Step(_));
        if let Some(place) = self.free.pop() {
            self.places[place] = owner;
            place
        } else {
            self.places.extend([owner]);
            self.places.len() - 1
        }
    }

    /// Gives a place away.
    fn give(&mut self, place: usize) {
        let owner = std::mem::replace(&mut self.places[place], Owner::Nobody);
        self.is_stale |= matches!(owner, Owner::Step(_));
        self.free.extend([place]);
    }

    /// Returns where the recorder of a character writes.
    pub fn list(&self, index: usize) -> Ledger {
        self.ledger.of(index)
    }

    /// Tells whether the recorder of a character has a step.
    pub fn is_on(&self, index: usize) -> bool {
        self.films[index].is_some()
    }

    /// Begins a frame of some length, in which those go on first whose step is on already, in the order of their places (0x14304b890). The sky counts the
    /// frame before anybody can begin a recording in it (0x142d37680).
    pub fn begin(&mut self, beat: f64) {
        self.hear();
        self.queue.clear();
        self.queue
            .extend((0..self.count).filter(|index| self.films[*index].is_some()));
        self.queue.sort_unstable_by_key(|index| self.films[*index]);
        self.old = self.queue.len();
        if std::mem::take(&mut self.is_stale) {
            self.sort();
        }
        self.fresh.clear();
        self.gaps.clear();
        self.waiting.clear();
        if let Some((left, place)) = self.sky {
            let left = left - beat as f32;
            self.sky = (left > 0.0).then_some((left, place));
            if self.sky.is_none() {
                self.give(place);
            }
        }
    }

    /// Learns at which place the queue comes to the controller of each character. A step that waits for others brings them along: the movement waits for the
    /// controller, and the model, the body and the recorder wait for the movement (0x14304bf40, 0x142bd2a20, 0x142aff4a0, 0x142b73050 and 0x141047600).
    fn find_leads(&mut self) {
        self.leads.clear();
        self.leads
            .extend(self.films.iter().map(|film| film.unwrap_or(usize::MAX)));
        for (index, part, place) in &self.parts {
            let leads = matches!(part, Part::Mind | Part::Walk | Part::Model | Part::Body);
            if let Some(lead) = self.leads.get_mut(*index).filter(|_| leads) {
                *lead = (*place).min(*lead);
            }
        }
    }

    /// Puts what lives in the first part of a frame in the order in which the queue comes to it, and all characters in that of their controllers.
    fn sort(&mut self) {
        self.find_leads();
        self.turns.clear();
        let owners = self.places.iter().enumerate();
        self.turns
            .extend(owners.filter_map(|(place, owner)| match owner {
                Owner::Step(step) => Some((place, *step)),
                _ => None,
            }));
        self.led.clear();
        self.led.resize(self.count, false);
        for (_, step) in &self.turns {
            if let Step::Mind(index) = step {
                self.led[*index] = true;
            }
        }
        let walks = self.parts.iter().filter(|(_, part, _)| *part == Part::Walk);
        let free = walks.filter(|(index, ..)| self.led.get(*index) == Some(&false));
        self.turns
            .extend(free.map(|(index, _, place)| (*place, Step::Walk(*index))));
        self.turns
            .extend(self.darts.iter().map(|(id, own, flight)| match flight {
                Some(flight) => (*own.min(flight), Step::Dart(*id)),
                None => (*own, Step::Burn(*id)),
            }));
        let leads = &self.leads;
        self.turns.sort_unstable_by_key(|(place, step)| match step {
            Step::Mind(index) | Step::Walk(index) => leads[*index],
            _ => *place,
        });
        self.order.clear();
        self.order.extend(0..self.count);
        self.order
            .sort_unstable_by_key(|index| (self.led[*index], leads[*index], *index));
    }

    /// Returns what lives next in the first part of a frame, after some others, and whether it still has its step (0x1430453c0).
    pub fn first(&self, at: usize) -> Option<(Step, bool)> {
        let (place, step) = *self.turns.get(at)?;
        let is_other = matches!(step, Step::Walk(_) | Step::Dart(_) | Step::Burn(_));
        let is_on = is_other || self.places[place] == Owner::Step(step);
        Some((step, is_on))
    }

    /// Tells whether the controller of a character had a step as the frame began.
    pub fn is_led(&self, index: usize) -> bool {
        self.led[index]
    }

    /// Returns which character has its turn after some others, wherever each of them waits for its own controller first (0x14304bf40 and 0x143043ff0).
    pub fn after(&self, at: usize) -> Option<usize> {
        self.order.get(at).copied()
    }

    /// Notices whose step has gone on or off since the last time. One that goes on during a frame is new in it, unless it was in the queue of that already
    /// (0x14304bf40).
    pub fn hear(&mut self) {
        let ledger = self.ledger.clone();
        ledger.take(|entry| {
            let [index, _] = entry.name;
            match (entry.when, self.films[index]) {
                (When::Soon, None) => {
                    self.films[index] = Some(self.take(Owner::Other));
                    self.is_stale = true;
                    if !self.queue.contains(&index) {
                        self.queue.extend([index]);
                        self.put(Fresh::Recorder(index));
                    }
                }
                (When::At(_), Some(place)) => {
                    self.films[index] = None;
                    self.is_stale = true;
                    self.give(place);
                    self.withdraw(index);
                }
                _ => {}
            }
        });
    }

    /// Forgets a new recorder whose step has gone off before the queue has taken it in (0x14304cc40).
    fn withdraw(&mut self, index: usize) {
        if let Some(gap) = self
            .fresh
            .iter()
            .position(|fresh| *fresh == Some(Fresh::Recorder(index)))
        {
            self.fresh[gap] = None;
            self.gaps.extend([gap]);
            self.queue.retain(|other| *other != index);
        }
    }

    /// Returns whose turn it is at a place of the queue, out of those who had a step as the frame began. Nobody goes on whose step has gone off since
    /// (0x1430453c0).
    pub fn turn(&self, at: usize) -> Option<(usize, bool)> {
        self.queue[..self.old]
            .get(at)
            .map(|index| (*index, self.is_on(*index)))
    }
}

#[cfg(test)]
mod tests;
