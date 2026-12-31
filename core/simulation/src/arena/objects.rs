//! What the objects on a map do to characters: teleporters, jump pads, places that hurt, and the box below the map
//! (`SpawnableTeleporter`, `SpawnableJumpPad`, `SpawnableHurtKillVolume` and `TriggerRespawner` of KovaaKs,
//! docs/porting-followup.md, C-107).

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

use super::bodies::{Corners, Limbs, Part, turned};
use super::health::single;
use super::skins::Piece;
use crate::SIMULATION;
use contracts::scenario::map::{Effect, Harm, Passage, Zone};
use geometry::space::{Point, Rotation};

/// How many parts of a character objects can notice.
pub const PARTS: usize = 5;

/// How many these are with the shapes that only a character has that never got a profile.
const ALL: usize = PARTS + 4;

/// The part that a whole model is, because the game only asks whether any of its capsules touches an object (0x142f805d0).
const MODEL: usize = 1;

/// An object on the map.
#[derive(Debug, Clone, PartialEq)]
pub struct Object {
    /// The corners of its box.
    corners: Corners,
    /// What it does.
    pub effect: Effect,
    /// Whether everything that it does also begins when only the capsule around a character touches it.
    feels_all: bool,
    /// Whether it only notices that a character comes to it, and not that another of its parts does (`ReceiveActorBeginOverlap` of the Blueprint
    /// `TriggerRespawner`, 0x142b578e0 and 0x142a005a0).
    feels_once: bool,
    /// What it knows about each character.
    known: Vec<Known>,
    /// Whom it has hurt and cannot hurt yet, in the order in which it goes through them.
    turns: Vec<Option<usize>>,
    /// The places among these that are free again. The last one gets the next character.
    holes: Vec<usize>,
}

/// What an object knows about a character.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct Known {
    /// Which parts touch it: the capsule around everything, and those of the body with the head.
    touches: [bool; ALL],
    /// Whether it does something to the character while it is in it.
    has_it: bool,
    /// When it can hurt the character again.
    ready: Option<f64>,
}

/// What an object does to a character now.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Deed {
    /// It moves the character to another place after a time.
    Move(Passage),
    /// It gives the character this speed for its next step.
    Throw(Point),
    /// It takes some health.
    Hurt(f64),
    /// It kills the character.
    Kill,
}

/// The parts of a character with which it touches objects.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Touch<'b> {
    /// Its number.
    pub index: usize,
    /// The capsule around everything, and the parts of its body with its head. It touches nothing while it has no collision.
    pub parts: Option<[Option<Part>; PARTS]>,
    /// The shapes that it has besides, if it never got a profile ([`super::bodies::Shells::rest`]). They are empty while it has no collision.
    pub rest: Option<Limbs>,
    /// The capsules of its model, if these notice what they overlap.
    pub pieces: &'b [Piece],
    /// Where its middle is.
    pub middle: Point,
    /// How fast it gets faster as it falls.
    pub gravity: f64,
    /// Whether it is the player.
    pub is_player: bool,
}

impl Touch<'_> {
    /// Returns the numbers of its parts in the order in which the game made them.
    pub fn order(&self) -> impl Iterator<Item = usize> + use<> {
        let first = if self.rest.is_some() { ALL } else { PARTS };
        let half = PARTS + (first - PARTS) / 2;
        (0..1).chain(PARTS..half).chain(1..PARTS).chain(half..first)
    }

    /// Returns the part with a number, if it has that.
    fn part(&self, number: usize) -> Option<Part> {
        match number.checked_sub(PARTS) {
            None => self.parts.as_ref()?[number],
            Some(number) => self.rest.as_ref()?[number].map(|limb| limb.part),
        }
    }
}

impl Object {
    /// Returns an object of a map with some characters.
    pub fn new(zone: &Zone, count: usize) -> Self {
        let mut known = Vec::new();
        known.resize(count, Known::default());
        Self {
            corners: turned(zone.position, zone.rotation.axes(), zone.size),
            effect: zone.effect,
            feels_all: !matches!(zone.effect, Effect::Hurt(_)),
            feels_once: false,
            known,
            turns: Vec::new(),
            holes: Vec::new(),
        }
    }

    /// Returns what kills everybody below a map with some characters (the Blueprint `TriggerRespawner`, 0x1411129d0).
    pub fn pit(lowest: f64, count: usize) -> Self {
        let [x, y, z] = SIMULATION.arena_place.pit;
        let harm = Harm {
            damage: f64::INFINITY,
            pause: 0.0,
            spares_player: false,
        };
        let zone = Zone {
            position: Point::new(0.0, 0.0, lowest - SIMULATION.arena_place.depth),
            rotation: Rotation::default(),
            size: Point::new(x, y, z),
            effect: Effect::Hurt(harm),
        };
        Self {
            feels_all: true,
            feels_once: true,
            ..Self::new(&zone, count)
        }
    }

    /// Tells whether it has a step in each frame, as only zones that hurt have (`ReceiveTick` of the Blueprint `SpawnableHurtKillVolume`). The box below the map has none
    /// (`TriggerRespawner`, 0x143055f50).
    pub fn has_step(&self) -> bool {
        matches!(self.effect, Effect::Hurt(_)) && !self.feels_once
    }

    /// Hurts the characters in it whose pause is over, in a frame that ends now. The next pause follows the last one without a rest. They come in
    /// the order of its list (`VictimsInCooldown` of the Blueprint `SpawnableHurtKillVolume`).
    pub fn tick(&mut self, now: f64, mut tell: impl FnMut(usize, Deed)) {
        let Effect::Hurt(harm) = self.effect else {
            return;
        };
        for (place, turn) in self.turns.iter_mut().enumerate() {
            let Some(index) = *turn else { continue };
            let known = &mut self.known[index];
            let Some(ready) = known.ready.filter(|ready| now >= *ready) else {
                continue;
            };
            known.ready = known.has_it.then_some(single(ready + single(harm.pause)));
            if known.has_it {
                tell(index, Deed::Hurt(harm.damage));
            } else {
                *turn = None;
                self.holes.extend([place]);
            }
        }
    }

    /// Writes a character down that it has just hurt.
    fn note(&mut self, index: usize) {
        if let Some(place) = self.holes.pop() {
            self.turns[place] = Some(index);
        } else {
            self.turns.extend([Some(index)]);
        }
    }

    /// Returns the corners of its box.
    pub fn corners(&self) -> &Corners {
        &self.corners
    }

    /// Notices whether a part of a character has left it, and tells whether that part has come to it. Only the parts of the body feel what
    /// hurts (0x142b7b730). A part only finds it if nothing in the map hides it.
    pub fn is_new(&mut self, touch: &Touch, part: usize, finds: impl Fn(&Part) -> bool) -> bool {
        let limb = touch.part(part);
        let mut pieces = touch.pieces.iter().filter(|_| part == MODEL);
        let is_near = |part: &Part| part.touches(&self.corners) && finds(part);
        let is_in =
            limb.is_some_and(|limb| is_near(&limb)) || pieces.any(|piece| is_near(&piece.part));
        let known = &mut self.known[touch.index];
        if known.touches[part] && !is_in {
            known.touches[part] = false;
            known.has_it &= part == 0 && !self.feels_all;
        }
        is_in && !known.touches[part]
    }

    /// Lets a part of a character come to it, and returns what it does then. Nothing happens if the part is there already (0x142b578e0).
    pub fn begin(&mut self, touch: &Touch, part: usize, now: f64) -> Option<Deed> {
        let known = &mut self.known[touch.index];
        let was_near = self.feels_once && known.touches.contains(&true);
        let was_in = std::mem::replace(&mut known.touches[part], true);
        let counts = !was_in && !was_near && (part > 0 || self.feels_all);
        counts.then(|| self.act(touch, now))?
    }

    /// Returns what it does to a character that has come to it.
    fn act(&mut self, touch: &Touch, now: f64) -> Option<Deed> {
        let known = &mut self.known[touch.index];
        match self.effect {
            Effect::Hurt(harm) if touch.is_player && harm.spares_player => None,
            Effect::Hurt(harm) if harm.damage.is_infinite() => Some(Deed::Kill),
            Effect::Hurt(harm) => {
                known.has_it = true;
                let is_ready = known.ready.is_none();
                known.ready = known.ready.or(Some(single(now + single(harm.pause))));
                is_ready.then(|| {
                    self.note(touch.index);
                    Deed::Hurt(harm.damage)
                })
            }
            Effect::Move(passage) => Some(Deed::Move(passage)),
            effect => {
                let is_new = !std::mem::replace(&mut known.has_it, true);
                let speed = effect.speed(touch.middle, touch.gravity);
                speed.filter(|_| is_new).map(Deed::Throw)
            }
        }
    }
}
