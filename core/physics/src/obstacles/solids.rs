//! What a capsule meets among the solids of a map and the bodies of others, as the engine of KovaaKs tells it (0x142af11e0 and 0x142af0d30).

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

use super::capsules::sweep_on;
use super::piles::{Kind, Pile};
use super::shells::Contact;
use super::{Body, Capsule, Obstacles, Probe, Ray, Trunk, is_clear, sweep};
use crate::PHYSICS;
use crate::ground::{Ground, Hit, Meeting, Way};
use geometry::gaps::{gap, gap_to};
use geometry::space::Point;

/// A rule for where a line meets something, by its begin and its way: after which part of the way, and the direction out of the side there. A line that
/// begins in it has none.
pub(super) type Rule<T> = fn(&T, Point, Point) -> Option<(f64, Option<Point>)>;

/// What is solid for somebody, and what it notices of that.
#[derive(Debug)]
pub struct Solids<'a> {
    /// What is solid in the map.
    pub obstacles: &'a Obstacles,
    /// The bodies of others.
    pub others: &'a [Capsule],
    /// Those of them with flat sides, whose places come after all others.
    pub trunks: &'a [Trunk],
    /// Whether anything is solid for it.
    pub is_solid: bool,
    /// Whether it moves through others, so that it does not touch most zones either.
    pub is_loose: bool,
    /// The directions out of the sides that have stopped it.
    pub bumps: &'a mut Vec<Point>,
    /// What it hears about at the end of its frame.
    pub met: &'a mut Vec<Meeting>,
    /// The ways that it went.
    pub ways: &'a mut Vec<Way>,
    /// The number of the thing that carries it, if nothing of that stops it now (0x142b99290 in Aimbeast).
    pub without: Option<usize>,
}

/// Returns the direction out of the side with which a full body stops something on its way, for the direction out of the body and the place
/// where both touch. It is the one that is most against its way: of a box, among the sides that lead away with that direction (0x142b198e0),
/// and of another body, among those that the place is in front of or hardly behind. If there is none of these, it is the side of which the place
/// is the least behind (0x1423200c0 and 0x142b19d80).
pub fn side(
    sides: impl Iterator<Item = (Point, f64)> + Clone,
    is_box: bool,
    way: Point,
    [normal, point]: [Point; 2],
) -> Point {
    let numbers = &PHYSICS.obstacles_solids;
    let from = point - way.unit() * numbers.before;
    let nearest = sides
        .clone()
        .filter(|_| !is_box)
        .map(|(out, distance)| (out, out.dot(from) - distance));
    let nearest = || nearest.reduce(|one, other| if other.1 > one.1 { other } else { one });
    let sides = sides.filter(|(out, distance)| {
        if is_box {
            out.dot(normal) > numbers.least
        } else {
            out.dot(from) - distance >= -numbers.behind
        }
    });
    let against = sides.map(|(out, _)| (out, out.dot(way)));
    let least = against.reduce(|one, other| if other.1 < one.1 { other } else { one });
    least.or_else(nearest).map_or(normal, |(out, _)| out)
}

/// Returns what a capsule is in, with the shortest way out of that and the place where it touches it after that.
fn inside(capsule: &Capsule, point: Point, out: Point, other: Option<usize>) -> Hit {
    let normal = out.unit();
    Hit {
        is_inside: true,
        time: 0.0,
        place: capsule.middle,
        point,
        normal,
        side: normal,
        rise: normal.z as f32,
        depth: out.length(),
        can_step: other.is_none(),
        other,
    }
}

/// Returns the place of a body with some corners that touches a capsule, for the line in that and the direction out of the body. If the line lies flat along a
/// side or an edge with the same length everywhere in its direction, all of it is equally near. The library compares both as a whole then, and the place is as far from the middle
/// of the side towards that of the line as the length of the side is a part of both lengths (0x18003b350).
pub(super) fn place_at(corners: &[Point], ends: [Point; 2], out: Point) -> Point {
    let (_, place) = gap_to(&ends, corners);
    place_along(corners, ends, out, place)
}

/// Returns the same if the place of the body that is the nearest one to the line is known already.
fn place_along(corners: &[Point], ends: [Point; 2], out: Point, place: Point) -> Point {
    let near = PHYSICS.obstacles_solids.level;
    let line = ends[1] - ends[0];
    let along = line.unit();
    let highest = corners
        .iter()
        .map(|corner| corner.dot(out))
        .fold(f64::NEG_INFINITY, f64::max);
    let side = || {
        corners
            .iter()
            .filter(|corner| highest - corner.dot(out) <= near)
    };
    let levels = side().map(|corner| corner.dot(along));
    let (low, high) = levels.fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), level| {
        (low.min(level), high.max(level))
    });
    let lengths = side()
        .filter(|corner| corner.dot(along) - low <= near)
        .map(|corner| *corner + along * (high - low));
    let is_even = lengths.clone().count() * 2 == side().count()
        && lengths
            .clone()
            .all(|end| side().any(|corner| (*corner - end).length() <= near));
    if line.length() <= near
        || along.dot(out).abs() * line.length() > near
        || high - low <= near
        || !is_even
    {
        return place;
    }
    let share = (ends[1].dot(along) - low) / (high - low + line.length());
    if (0.0..=1.0).contains(&share) {
        place + along * (low + (high - low) * share - place.dot(along))
    } else {
        place
    }
}

impl Body {
    /// Tells whether a capsule can touch it on a way, as far as the box around both tells.
    pub(super) fn is_on_way(&self, capsule: &Capsule, way: Point) -> bool {
        let sizes = capsule.reach();
        let (from, way) = (capsule.middle.axes(), way.axes());
        let (low, high) = (self.low.axes(), self.high.axes());
        (0..3).all(|axis| {
            let least = from[axis] + way[axis].min(0.0) - sizes[axis];
            let most = from[axis] + way[axis].max(0.0) + sizes[axis];
            least <= high[axis] && most >= low[axis]
        })
    }

    /// Tells whether a capsule stays outside of one of its sides on all of a way, by so much that no rounding decides whether both touch. It never touches
    /// the body then.
    fn is_past(&self, capsule: &Capsule, way: Point) -> bool {
        let far = capsule.radius * PHYSICS.obstacles_trunks.wider + PHYSICS.obstacles_solids.level;
        let [low, high] = capsule.ends(Point::default());
        self.sides.iter().any(|(normal, distance)| {
            let nearest = normal.dot(low).min(normal.dot(high));
            nearest + normal.dot(way).min(0.0) - distance > far
        })
    }

    /// Returns where a capsule meets it on a way, or how far it is in it before that.
    pub(super) fn hit(&self, capsule: &Capsule, way: Point) -> Option<Hit> {
        if !self.is_on_way(capsule, way) {
            return None;
        }
        if self.is_hollow() {
            return self
                .graze(capsule, way)
                .map(|contact| self.on_side(capsule, way, &contact));
        }
        if self.is_past(capsule, way) {
            return None;
        }
        let first = gap_to(&capsule.ends(Point::default()), &self.corners);
        if first.0.length() < capsule.radius {
            return self
                .exit(capsule)
                .map(|(out, depth, point)| inside(capsule, point, out * depth, None));
        }
        let ends = |step| capsule.ends(step);
        let (time, normal, place) = sweep_on(ends, &self.corners, capsule.radius, way, first)?;
        let point = place_along(&self.corners, capsule.ends(way * time), normal, place);
        let side = self.side(way, normal, point);
        Some(Hit {
            is_inside: false,
            time,
            place: capsule.middle + way * time,
            point,
            normal,
            side,
            rise: side.z as f32,
            depth: 0.0,
            can_step: true,
            other: None,
        })
    }

    /// Returns what a capsule meets of its flat sides on a way. If it touches some before, and nothing tells how far it is in them, the way out
    /// comes from what is around it.
    fn on_side(&self, capsule: &Capsule, way: Point, contact: &Contact) -> Hit {
        let place = capsule.middle + way * contact.time;
        let (normal, side, rise, depth) = match contact.depth {
            None => (contact.normal, contact.side, contact.rise, 0.0),
            Some(depth) if depth > 0.0 => (contact.normal, contact.side, contact.rise, depth),
            Some(_) => {
                let (out, depth) = self.way_away(capsule);
                (out, out, out.z as f32, depth)
            }
        };
        Hit {
            is_inside: contact.depth.is_some(),
            time: contact.time,
            place,
            point: contact.point,
            normal,
            side,
            rise,
            depth,
            can_step: true,
            other: None,
        }
    }

    /// Returns the direction out of its flat sides for a capsule that touches some, but that they do not push, and how far it is in them. It
    /// tries larger capsules first, then takes the side in front of which its middle is the farthest, and else the way from the middle of the
    /// box around all sides (0x142b17780).
    pub(super) fn way_away(&self, capsule: &Capsule) -> (Point, f64) {
        let numbers = &PHYSICS.obstacles_solids;
        let pushed = numbers.larger.iter().find_map(|more| {
            let [way, out] = self.way_out(&capsule.grown(*more))?;
            Some((out, (way.length() - more).max(0.0) + numbers.least))
        });
        pushed.unwrap_or_else(|| {
            let ahead = self
                .ahead_of(capsule)
                .or_else(|| self.ahead_of(&capsule.grown(numbers.larger[0])));
            (
                ahead.unwrap_or_else(|| (capsule.middle - (self.low + self.high) * 0.5).unit()),
                0.0,
            )
        })
    }

    /// Returns the direction out of the side with which it stops something.
    pub(super) fn side(&self, way: Point, normal: Point, point: Point) -> Point {
        side(
            self.sides.iter().copied(),
            self.is_box,
            way,
            [normal, point],
        )
    }

    /// Returns the part of a way after which a line meets it by the rules of the library of shapes, and the direction out of the side there. A line that
    /// begins in it has none.
    pub(super) fn met(&self, from: Point, way: Point) -> Option<(f64, Option<Point>)> {
        let ray = Ray::new(from, way);
        let (far, out) = self.cut(&ray).filter(|(far, _)| *far <= ray.length)?;
        let begins_in_it = far <= 0.0 && !self.is_hollow();
        Some((far / ray.length, (!begins_in_it).then_some(out)))
    }

    /// Returns the same by all of its sides in one way.
    pub(super) fn entry(&self, from: Point, way: Point) -> Option<(f64, Option<Point>)> {
        if self.is_hollow() {
            let length = way.length();
            let found = self
                .cross(from, way.unit())
                .filter(|(far, _)| *far <= length);
            return found.map(|(far, side)| (far / length, Some(side)));
        }
        let (mut start, mut end, mut side) = (0.0, 1.0_f64, None);
        for (normal, distance) in &self.sides {
            let (left, speed) = (distance - normal.dot(from), normal.dot(way));
            if speed < 0.0 && left / speed > start {
                (start, side) = (left / speed, Some(*normal));
            } else if speed > 0.0 {
                end = end.min(left / speed);
            } else if speed == 0.0 && left < 0.0 {
                return None;
            }
        }
        (start <= end).then_some((start, side))
    }
}

impl Capsule {
    /// Returns the part of a way after which a line meets it by the rules of the library of shapes, and the direction out of it there. A line that begins
    /// in it has none (0x18002f150 and 0x18002efb0).
    fn met(&self, from: Point, way: Point) -> Option<(f64, Option<Point>)> {
        let ray = Ray::new(from, way);
        let (far, out) = ray.round(self.ends(Point::default()), self.radius)?;
        Some((far / ray.length, (far > 0.0).then_some(out)))
    }

    /// Returns the same by steps towards it, unless the line begins in it.
    pub(super) fn entry(&self, from: Point, way: Point) -> Option<(f64, Option<Point>)> {
        let ends = self.ends(Point::default());
        let (time, side) = sweep(|step| [from + step], &ends, self.radius, way)?;
        Some((time, Some(side)))
    }

    /// Returns where another capsule meets this one, which has a place among the others, on a way, or how far it is in it before that. If both
    /// have the same middle, the way out is up (0x180038f60).
    fn stop(&self, place: usize, other: &Self, way: Point) -> Option<Hit> {
        let (ends, radius) = (self.ends(Point::default()), self.radius + other.radius);
        let start = other.ends(Point::default());
        if is_clear([&start, &other.ends(way)], &ends, radius) {
            return None;
        }
        let first = gap_to(&start, &ends);
        let (step, far) = (first.0, first.0.length());
        if far < radius {
            let is_apart = far > PHYSICS.obstacles_exits.apart;
            let away = if is_apart {
                step.unit() * -1.0
            } else {
                Point::new(0.0, 0.0, 1.0)
            };
            let out = away * (radius - far);
            let (_, point) = gap_to(&other.ends(out), &ends);
            return Some(inside(other, point + away * self.radius, out, Some(place)));
        }
        let (time, normal, point) = sweep_on(|step| other.ends(step), &ends, radius, way, first)?;
        Some(Hit {
            is_inside: false,
            time,
            place: other.middle + way * time,
            point: point + normal * self.radius,
            normal,
            side: normal,
            rise: normal.z as f32,
            depth: 0.0,
            can_step: false,
            other: Some(place),
        })
    }
}

/// Returns what a line meets after a part of its way.
fn on_line(from: Point, way: Point, time: f64, side: Option<Point>, other: Option<usize>) -> Hit {
    let place = from + way * time;
    let normal = side.unwrap_or_else(|| way.unit() * -1.0);
    Hit {
        is_inside: side.is_none(),
        time,
        place,
        point: place,
        normal,
        side: normal,
        rise: normal.z as f32,
        depth: 0.0,
        can_step: other.is_none(),
        other,
    }
}

impl Solids<'_> {
    /// Returns the bodies of others with their places among these, and with numbers after those of the map.
    pub(super) fn numbered(&self) -> impl Iterator<Item = (usize, (usize, &Capsule))> {
        let bodies = &self.obstacles.bodies;
        (bodies.still.len() + bodies.loose.len()..).zip(self.others.iter().enumerate())
    }

    /// Returns the same for those with flat sides, which come after these.
    fn trunks(&self) -> impl Iterator<Item = (usize, (usize, &Trunk))> {
        let (bodies, first) = (&self.obstacles.bodies, self.others.len());
        let places = (first..).zip(self.trunks);
        (bodies.still.len() + bodies.loose.len() + first..).zip(places)
    }

    /// Returns what a capsule meets of each body on a way, with the number of that.
    fn hits(&self, capsule: &Capsule, way: Point) -> impl Iterator<Item = (usize, Hit)> {
        let search = self.obstacles.search(|| Probe::moving(capsule, way));
        let bodies = self.obstacles.bodies.around(capsule, way, self.without);
        let bodies =
            bodies.filter(move |(index, _)| self.obstacles.opens((false, *index), search.as_ref()));
        let bodies =
            bodies.filter_map(move |(index, body)| body.hit(capsule, way).map(|hit| (index, hit)));
        let others = self.numbered().filter_map(move |(index, (place, other))| {
            other.stop(place, capsule, way).map(|hit| (index, hit))
        });
        let trunks = self.trunks().filter_map(move |(index, (place, trunk))| {
            trunk.stop(place, capsule, way).map(|hit| (index, hit))
        });
        bodies.chain(others).chain(trunks)
    }

    /// Returns the numbers of all zones that a capsule touches on a way, each with the part of the way before that. They only change the order of what
    /// it is in (0x142e95d70).
    fn touched(&self, capsule: &Capsule, way: Point) -> impl Iterator<Item = (usize, f64)> {
        let search = self.obstacles.search(|| Probe::moving(capsule, way));
        let guests = self.obstacles.guests.iter().enumerate();
        guests.filter_map(move |(index, guest)| {
            let hit = guest.touched(self.is_loose)?.hit(capsule, way)?;
            self.obstacles
                .opens((true, index), search.as_ref())
                .then_some((index, hit.time))
        })
    }

    /// Returns what a capsule meets of the body with a number on a way.
    fn hit(&self, number: usize, capsule: &Capsule, way: Point) -> Option<Hit> {
        let body = self.obstacles.bodies.iter_but(self.without).nth(number);
        body.map_or_else(
            || {
                let other = self.numbered().find(|(index, _)| *index == number);
                other.map_or_else(
                    || {
                        let (_, (place, trunk)) =
                            self.trunks().find(|(index, _)| *index == number)?;
                        trunk.stop(place, capsule, way)
                    },
                    |(_, (place, other))| other.stop(place, capsule, way),
                )
            },
            |body| body.hit(capsule, way),
        )
    }

    /// Returns what a line down meets first, by the rules for where it meets a body and the capsule of another one.
    pub(super) fn line_by(
        &self,
        from: Point,
        depth: f64,
        (entry, round): (Rule<Body>, Rule<Capsule>),
    ) -> Option<Hit> {
        if !self.is_solid {
            return None;
        }
        let way = Point::new(0.0, 0.0, -depth);
        let search = self.obstacles.search(|| Probe::line(from, way));
        let bodies = self.obstacles.bodies.iter().enumerate();
        let bodies =
            bodies.filter(|(index, _)| self.obstacles.opens((false, *index), search.as_ref()));
        let bodies = bodies.filter_map(|(index, body)| {
            let (time, side) = entry(&body, from, way)?;
            let hit = on_line(from, way, time, side, None);
            let rise = body.rise_at(hit.place, hit.side).unwrap_or(hit.rise);
            Some((index, Hit { rise, ..hit }))
        });
        let others = self.numbered().filter_map(|(index, (place, other))| {
            let (time, side) = round(other, from, way)?;
            Some((index, on_line(from, way, time, side, Some(place))))
        });
        let trunks = self.trunks().filter_map(|(index, (place, trunk))| {
            let (time, side) = entry(&*trunk.near(from, way, 0.0)?, from, way)?;
            Some((index, on_line(from, way, time, side, Some(place))))
        });
        let hits = bodies
            .chain(others)
            .chain(trunks)
            .map(|(index, hit)| (index, hit.time, hit));
        self.obstacles.bodies.order.first(way, hits)
    }
}

impl Solids<'_> {
    /// Returns all that a capsule is in, touches and meets on a way, in the order in which the engine hears of that.
    fn pile(&self, capsule: &Capsule, way: Point) -> Pile {
        let mut pile = Pile::default();
        for (index, hit) in self.hits(capsule, way) {
            let kind = if hit.is_inside {
                Kind::Inside
            } else {
                Kind::Ahead
            };
            pile.add(index, hit.time, kind);
        }
        self.touched(capsule, way)
            .for_each(|(index, time)| pile.add(index, time, Kind::Touched));
        pile.arrange(&self.obstacles.bodies.order, way);
        pile
    }
}

impl Ground for Solids<'_> {
    /// Tells whether anything is solid for it.
    fn is_solid(&self) -> bool {
        self.is_solid
    }

    /// Passes on what a capsule is in, in the order in which the engine hears of that, and then what it meets.
    fn meet(&self, capsule: &Capsule, way: Point, mut tell: impl FnMut(Hit)) {
        if !self.is_solid {
            return;
        }
        let mut around = None;
        let mut is_deep = false;
        let next = self.hits(capsule, way).filter_map(|(index, hit)| {
            if hit.is_inside {
                is_deep |= around.is_some();
                around = around.or(Some(index));
            }
            (!hit.is_inside).then_some((index, hit.time, hit))
        });
        let next = self.obstacles.bodies.order.first(way, next);
        let pile = is_deep.then(|| self.pile(capsule, way));
        let alone = around.filter(|_| !is_deep);
        pile.iter()
            .flat_map(Pile::inside)
            .chain(alone)
            .filter_map(|index| self.hit(index, capsule, way))
            .chain(next)
            .for_each(&mut tell);
    }

    /// Returns what a capsule meets first this far below it. If it stands in several things, that is the first one in the order of the library
    /// of shapes (0x142b372b0).
    fn below(&self, capsule: &Capsule, depth: f64) -> Option<Hit> {
        let way = Point::new(0.0, 0.0, -depth);
        let hits = self.hits(capsule, way).filter(|_| self.is_solid);
        let hits = hits.map(|(index, hit)| {
            (
                index,
                if hit.is_inside {
                    -hit.depth
                } else {
                    hit.time * depth
                },
                hit,
            )
        });
        self.obstacles.bodies.order.first(way, hits)
    }

    /// Tells whether a capsule touches something or somebody.
    fn touches(&self, capsule: &Capsule) -> bool {
        let (ends, nowhere) = (capsule.ends(Point::default()), Point::default());
        let is_near = |corners: &[Point], radius: f64| gap(&ends, corners).length() <= radius;
        let search = self.obstacles.search(|| Probe::staying(capsule));
        let bodies = self.obstacles.bodies.around(capsule, nowhere, None);
        let mut bodies = bodies
            .filter(|(index, _)| self.obstacles.opens((false, *index), search.as_ref()))
            .map(|(_, body)| body);
        let mut others = self.others.iter();
        self.is_solid
            && (bodies.any(|body| {
                let is_near = || {
                    if body.is_hollow() {
                        body.is_touched(capsule)
                    } else {
                        is_near(&body.corners, capsule.radius)
                    }
                };
                body.is_on_way(capsule, nowhere) && is_near()
            }) || others
                .any(|other| is_near(&other.ends(nowhere), capsule.radius + other.radius))
                || self.trunks.iter().any(|trunk| {
                    let body = trunk.near(capsule.middle, nowhere, capsule.half + capsule.radius);
                    body.is_some_and(|body| is_near(&body.corners, capsule.radius))
                }))
    }

    /// Returns what a line down meets first.
    fn line(&self, from: Point, depth: f64) -> Option<Hit> {
        self.line_by(from, depth, (Body::met, Capsule::met))
    }

    /// Notices the side that has stopped a capsule.
    fn bump(&mut self, hit: &Hit) {
        self.bumps.extend([hit.side]);
    }

    /// Notices what a capsule has met on a way.
    fn tell(&mut self, hit: &Hit, way: Point) {
        let Hit {
            normal,
            side,
            other,
            ..
        } = *hit;
        self.met.extend([Meeting {
            normal,
            side,
            way,
            other,
        }]);
    }

    /// Notices a way of the capsule.
    fn pass(&mut self, way: Way) {
        self.ways.extend([way]);
    }

    /// Returns how much it has met and how many ways it went.
    fn told(&self) -> [usize; 2] {
        [self.met.len(), self.ways.len()]
    }

    /// Forgets all of both but the first ones.
    fn forget(&mut self, [met, ways]: [usize; 2]) {
        self.met.truncate(met);
        self.ways.truncate(ways);
    }
}
