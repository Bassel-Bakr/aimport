//! The characters that get into a zone, and what the new map needs to do the same to them.

use crate::AIMBEAST;
use crate::zone::parts::{divided, nearest};
use crate::zone::things::{PAD, Pad};
use contracts::scenario::map::{Passage, Zone, reach};
use contracts::scenario::profiles::Character;
use geometry::space::Point;
use simulation::zones::{Fate, Thrown};

/// The player of the source with what zones do to it.
pub(crate) struct Visitor<'a> {
    /// The character of the source.
    pub character: &'a Character,
    /// What happens to it if nobody touches a key.
    pub fate: &'a Fate,
    /// Whether the player can walk.
    pub walks: bool,
    /// How far the middle of the new body is above that of the old one.
    pub rise: f64,
    /// Where the middle of the new body gets through zones with these numbers, if that is another place.
    pub exits: Vec<(usize, Point)>,
}

impl Visitor<'_> {
    /// Moves a zone so that the new body touches it from a side when the old one does.
    fn fitted(&self, zone: &Zone, side: Point) -> Zone {
        let body = &self.character.hitbox;
        let wider = reach(
            side,
            AIMBEAST.common_bodies.player_radius,
            AIMBEAST.common_bodies.half_player,
        ) - reach(side, body.radius, body.height / 2.0);
        Zone {
            position: zone.position + side * wider + Point::new(0.0, 0.0, self.rise),
            ..zone.clone()
        }
    }
}

/// The characters that get into a zone.
pub(crate) struct Users<'a> {
    /// Number of the zone.
    pub(crate) index: usize,
    /// The bots with what happens to them.
    pub(crate) bots: Vec<(&'a Character, &'a Fate)>,
    /// The player.
    pub(crate) player: Option<&'a Visitor<'a>>,
}

impl Users<'_> {
    /// Returns the zone as the new player needs it if no bot gets into it. One that the player only gets
    /// into after a walk stays where it is, because the floor does, too.
    pub(crate) fn fitted(&self, zone: &Zone) -> Zone {
        let side = self
            .player
            .and_then(|it| Some((it, *it.fate.touched.get(&self.index)?)));
        match side {
            Some((player, side)) if self.bots.is_empty() => player.fitted(zone, side),
            _ => zone.clone(),
        }
    }

    /// Returns each time that the zone threw one of them. If it never did, it throws a player who stands
    /// in it.
    pub(crate) fn throws(&self, zone: &Zone) -> Vec<Thrown> {
        let fates = self.bots.iter().map(|(_, fate)| *fate);
        let fates = fates.chain(self.player.map(|it| it.fate));
        let throws = fates.flat_map(|fate| &fate.throws);
        let throws = throws.filter(|thrown| thrown.zone == self.index);
        let throws: Vec<_> = throws.copied().collect();
        match self.player {
            Some(player) if throws.is_empty() => {
                let half = player.character.hitbox.height / 2.0;
                let place = zone.position + Point::new(0.0, 0.0, half - zone.height() / 2.0);
                let speed = zone.effect.speed(place, player.character.movement.gravity);
                let thrown = speed.map(|speed| Thrown {
                    zone: self.index,
                    place,
                    speed,
                });
                thrown.into_iter().collect()
            }
            _ => throws,
        }
    }

    /// Returns the launch pads that throw like a zone, of which there are at most some. One is enough
    /// if all get about the same speed. Others throw from their middle as the zone does, or from as far
    /// outside as the bodies are that touch it.
    pub(crate) fn pads(&self, zone: &Zone, throws: &[Thrown], most: f64) -> Vec<Pad> {
        let Some(speed) = mean(throws.iter().map(|thrown| thrown.speed)) else {
            return Vec::new();
        };
        let pad = |zone: &Zone, speed: Point| Pad {
            block: PAD.fill(zone.position, zone.rotation, zone.size),
            speed,
        };
        let differs = |thrown: &Thrown| {
            (thrown.speed - speed).length() > AIMBEAST.zone_users.same * speed.length()
        };
        if !throws.iter().any(differs) {
            return vec![pad(zone, speed)];
        }
        let bodies = self.bots.iter().map(|(bot, _)| *bot);
        let gravity = bodies.clone().chain(self.player.map(|it| it.character));
        let gravity = gravity.map(|body| body.movement.gravity).next();
        let radius = bodies.map(|body| body.hitbox.radius).reduce(f64::min);
        let step = throws.iter().map(|it| it.place - nearest(zone, it.place));
        let step = mean(step).unwrap_or_default();
        let height = mean(throws.iter().map(|thrown| thrown.place))
            .unwrap_or_default()
            .z;
        let parts = divided(
            zone,
            radius.unwrap_or(AIMBEAST.common_bodies.player_radius),
            most,
        );
        let parts = parts.iter().map(|part| {
            let place = part.position + step;
            let place = Point::new(place.x, place.y, height);
            let own = zone.effect.speed(place, gravity.unwrap_or_default());
            pad(part, own.unwrap_or(speed))
        });
        parts.collect()
    }

    /// Returns the player as the only user of the zone with another number.
    pub(crate) fn of(&self, index: usize) -> Self {
        Self {
            index,
            bots: Vec::new(),
            player: self.player,
        }
    }

    /// Returns where the middle of the body gets that somebody moves through a passage.
    pub(crate) fn exit(&self, passage: &Passage) -> Point {
        let own = self.player.filter(|_| self.bots.is_empty());
        let mut own = own.iter().flat_map(|player| &player.exits);
        if let Some((_, place)) = own.find(|(index, _)| *index == self.index) {
            return *place;
        }
        let heights = self.bots.iter().map(|(bot, _)| bot.hitbox.height);
        let height = heights.reduce(f64::max);
        let up = height.map_or_else(
            || {
                self.player.map_or(0.0, |player| {
                    passage.rise * player.character.hitbox.height + player.rise
                })
            },
            |height| passage.rise * height,
        );
        passage.place + Point::new(0.0, 0.0, up)
    }
}

/// Returns the mean of some points or speeds.
fn mean(points: impl Iterator<Item = Point>) -> Option<Point> {
    let (count, sum) = points.fold((0, Point::default()), |(count, sum), point| {
        (count + 1, sum + point)
    });
    (count > 0).then(|| sum * (1.0 / f64::from(count)))
}
