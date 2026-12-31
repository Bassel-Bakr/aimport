//! What somebody who moves comes to and leaves, in the order in which the engine of both games tells it (0x142b7b730 in the program of KovaaKs,
//! 0x142b9bbd0 in that of Aimbeast).

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

use super::Run;
use super::doors::{Doors, Trigger};
use contracts::scenario::map::{Effect, Map};
use geometry::space::Point;
use physics::ground::Way;
use physics::obstacles::Capsule;

/// When somebody came to a thing: on which way of a movement and after which part of it. After that, the number of the thing.
pub(crate) type Passed = ((usize, f64), usize);

/// Returns when a body first came to a thing on its ways, if it did.
pub(crate) fn first(
    ways: impl Iterator<Item = Way>,
    touch: impl Fn(&Way) -> Option<f64>,
) -> Option<(usize, f64)> {
    let mut touched = ways
        .enumerate()
        .filter_map(|(index, way)| Some((index, touch(&way)?)));
    touched.next()
}

/// Sorts things by when somebody came to them, and those of the same moment by their numbers.
pub(crate) fn sort(passed: &mut [Passed]) {
    passed.sort_unstable_by(|((way, part), thing), ((other_way, other_part), other)| {
        let ways = way.cmp(other_way).then(part.total_cmp(other_part));
        ways.then(thing.cmp(other))
    });
}

/// Something that is still to happen to somebody who has moved.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Step {
    /// The map compares what the body touches where it is with what it touched before (0x142b9bd0a).
    Look,
    /// The body comes to the thing with a number (0x142b78780).
    Come(usize),
    /// The body leaves the thing with a number (0x142b81170).
    Leave(usize),
    /// All launch pads that the body touches throw it, also those that have done that already (`LaunchpadFix` in AB_C_Trainer).
    Throw,
    /// A teleporter that has moved the body gives it this speed.
    Go(Point),
}

/// What is still to happen to somebody who has moved, with the next thing at the end. If one of these moves the body again, what the
/// body touches there comes first, and the rest after it (0x142bac3ce takes the movement off its list before 0x142bac582 tells about it).
#[derive(Debug, Clone, Default)]
pub(crate) struct Round {
    /// These things.
    steps: Vec<Step>,
    /// What the body came to on its ways.
    passed: Vec<Passed>,
    /// Which things the body touches where it is.
    near: Vec<bool>,
    /// The numbers of the launch pads that have thrown the player again.
    pub again: Vec<usize>,
}

impl Round {
    /// Begins it for a body that has only appeared or been moved without a way.
    pub fn begin(&mut self) {
        self.clear();
        self.look();
    }

    /// Forgets everything that is still to happen.
    fn clear(&mut self) {
        self.again.clear();
        self.steps.clear();
    }

    /// Lets the map compare what the body touches before anything else.
    pub fn look(&mut self) {
        self.steps.extend([Step::Look]);
    }

    /// Lets the map do that, and after it all launch pads there throw the body.
    pub fn look_and_throw(&mut self) {
        self.steps.extend([Step::Throw, Step::Look]);
    }
}

/// A box of a map that takes somebody away or ends the run, as it is now.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Snare {
    /// Its sides, if it does something now.
    pub trigger: Option<Trigger>,
    /// How often it has ended all of its touches, which it does whenever it changes (0x142b9c5cb).
    pub shifts: u32,
}

/// What a map has for those who move in it, and the body of one of them.
pub(crate) struct Things<'a> {
    /// What the teleporters remember.
    pub doors: &'a mut Doors,
    /// The boxes that take somebody away or end the run. Their numbers come after those of the zones of the map.
    pub boxes: &'a [Snare],
    /// The bodies that this one cannot get into where a teleporter leads.
    pub others: &'a [Capsule],
    /// The way from the middle of the run to that of the body which the things notice.
    pub above: Point,
    /// The radius of that body and half of its height.
    pub size: [f64; 2],
    /// The direction from its lower end to its upper one.
    pub axis: Point,
}

impl Things<'_> {
    /// Returns the body if its run is somewhere.
    pub(super) fn body(&self, middle: Point) -> Capsule {
        let [radius, half] = self.size;
        Capsule {
            middle: middle + self.above,
            radius,
            half,
            axis: self.axis,
            turn: None,
            coat: 0.0,
        }
    }

    /// Returns the box of the thing with a number, if it notices anybody now.
    fn trigger(&self, map: &Map, number: usize) -> Option<Trigger> {
        match map.zones.get(number) {
            Some(zone) => Trigger::of(zone),
            None => self.boxes[number - map.zones.len()].trigger,
        }
    }
}

/// Tells whether the thing with a number is one of those that all characters use together.
fn is_shared(map: &Map, number: usize) -> bool {
    let zone = map.zones.get(number);
    zone.is_none_or(|zone| matches!(zone.effect, Effect::Pad(_) | Effect::Gate(_)))
}

impl Run<'_> {
    /// Tells whether anything of its body has moved since it last asked what it touches. If not, it does not ask (0x142bac46e to 0x142bac499 in the program of
    /// Aimbeast).
    fn has_moved(&self, things: &Things) -> bool {
        self.is_sized || !self.ways.is_empty() || self.asked != Some(things.body(self.middle()))
    }

    /// Begins a round for all that the body came to on the ways of its last movement (0x142b9bcc1 to 0x142b9bcfe). Nothing happens to one that has not moved.
    pub(crate) fn pass_by(&mut self, round: &mut Round, things: &Things) {
        round.clear();
        if !self.has_moved(things) {
            return;
        }
        round.look();
        let map = self.traveler.map;
        let body = things.body(Point::default());
        let ways = self.ways.iter().map(|way| Way {
            capsule: Capsule {
                middle: way.capsule.middle + body.middle,
                ..body
            },
            step: way.step,
        });
        round.passed.clear();
        round.passed.extend(
            (0..map.zones.len() + things.boxes.len()).filter_map(|number| {
                let trigger = things.trigger(map, number)?;
                Some((first(ways.clone(), |way| trigger.first(way))?, number))
            }),
        );
        sort(&mut round.passed);
        let passed = round.passed.iter().rev();
        round
            .steps
            .extend(passed.map(|(_, number)| Step::Come(*number)));
        self.ways.clear();
    }

    /// Goes on with a round until the body comes to a box that takes somebody away or ends the run, and returns the number of that.
    pub(crate) fn notice(&mut self, round: &mut Round, things: &mut Things) -> Option<usize> {
        let map = self.traveler.map;
        self.inside
            .resize(map.zones.len() + things.boxes.len(), false);
        self.forget_changed(things);
        things.doors.fit(map);
        while let Some(step) = round.steps.pop() {
            match step {
                Step::Look => self.compare(round, things),
                Step::Leave(number) => {
                    self.inside[number] = false;
                    things.doors.leave(map, number);
                }
                Step::Come(number) => {
                    if std::mem::replace(&mut self.inside[number], true) {
                        continue;
                    }
                    let Some(zone) = map.zones.get(number) else {
                        return Some(number - map.zones.len());
                    };
                    match zone.effect {
                        Effect::Pad(pad) => self.toss(pad),
                        Effect::Gate(gate) => {
                            let speed = self.pass_through(things, (number, gate));
                            let step = speed.map(|speed| [Step::Go(speed), Step::Look]);
                            round.steps.extend(step.into_iter().flatten());
                        }
                        _ => {}
                    }
                }
                Step::Throw => {
                    let begin = round.again.len();
                    let is_pad =
                        |number: &usize| matches!(map.zones[*number].effect, Effect::Pad(_));
                    round.again.extend(
                        (0..map.zones.len())
                            .filter(is_pad)
                            .filter(|number| self.inside[*number]),
                    );
                    round.again[begin..]
                        .iter()
                        .for_each(|number| self.throw_again(*number));
                }
                Step::Go(speed) => self.fling(speed),
            }
        }
        None
    }

    /// Forgets that it touches the boxes that have ended that by a change of their own (0x142b9c5cb).
    fn forget_changed(&mut self, things: &Things) {
        self.shifts.resize(things.boxes.len(), 0);
        let inside = &mut self.inside[self.traveler.map.zones.len()..];
        let own = self.shifts.iter_mut().zip(inside);
        for ((shifts, is_inside), snare) in own.zip(things.boxes) {
            *is_inside &= *shifts == snare.shifts;
            *shifts = snare.shifts;
        }
    }

    /// Lets the launch pad with a number throw it again, if its body touches that.
    pub(super) fn throw_again(&mut self, number: usize) {
        let zone = self.traveler.map.zones.get(number);
        if let Some(Effect::Pad(pad)) = zone
            .map(|zone| zone.effect)
            .filter(|_| self.inside.get(number) == Some(&true))
        {
            self.toss(pad);
        }
    }

    /// Leaves all launch pads and teleporters, because nothing touches its body any more (0x142a494b0, 0x142b7a2c0).
    pub(super) fn leave_all(&mut self, doors: &mut Doors) {
        let map = self.traveler.map;
        doors.fit(map);
        for (number, is_inside) in self.inside.iter_mut().enumerate() {
            if is_shared(map, number) && std::mem::replace(is_inside, false) {
                doors.leave(map, number);
            }
        }
    }

    /// Goes on with what the body touched in the last life, because it is the same body in the game.
    pub(super) fn inherit(&mut self, last: &Self) {
        let map = self.traveler.map;
        let touched = last.inside.iter().enumerate();
        self.inside.clear();
        self.inside
            .extend(touched.map(|(number, is_inside)| *is_inside && is_shared(map, number)));
        self.shifts.clear();
        self.shifts.extend(&last.shifts);
    }

    /// Lets the body first leave what it does not touch any more, and then come to what it did not touch before (0x142b9c5cb, 0x142b9c6bb).
    fn compare(&mut self, round: &mut Round, things: &Things) {
        let map = self.traveler.map;
        let body = things.body(self.middle());
        (self.asked, self.is_sized) = (Some(body), false);
        let count = self.inside.len();
        round.near.clear();
        round.near.extend((0..count).map(|number| {
            let trigger = things.trigger(map, number);
            trigger.is_some_and(|trigger| trigger.touches(&body))
        }));
        let known = |number: &usize| is_shared(map, *number);
        let news = (0..count)
            .rev()
            .filter(|number| round.near[*number] && !self.inside[*number]);
        round.steps.extend(news.map(Step::Come));
        let old = (0..count).rev().filter(known);
        let old = old.filter(|number| self.inside[*number] && !round.near[*number]);
        round.steps.extend(old.map(Step::Leave));
    }

    /// Notes the way of its body from a place to where it is now.
    pub(super) fn note(&mut self, from: Point) {
        let step = self.middle() - from;
        if step != Point::default() {
            let capsule = super::capsule(self.traveler.character, from);
            self.ways.extend([Way { capsule, step }]);
        }
    }
}
