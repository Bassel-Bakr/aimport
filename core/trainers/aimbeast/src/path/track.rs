//! A track of gates along a path, and a step by step check whether a bot stays on it.

#[cfg(test)]
mod tests;

use crate::common::pads::TrackPad;
use crate::path::gates::{
    ALLOWED, JITTER, SLOWEST_FRAMES, UNTUNED, direction, gates, reach, spacing,
};
use crate::path::ways::{closed, length};
use contracts::scenario::map::Path;
use geometry::space::{Point, bounds, off_line};
use physics::heights::search::{Genes, Size, search};
use physics::obstacles::Obstacles;
use simulation::zones::{Fate, Thrown};

/// Frames a second that the check plays.
const FRAMES: [f64; 3] = [60.0, 144.0, 240.0];

/// Most rounds that the check plays.
const MOST_ROUNDS: f64 = 10.0;

/// Pads before and after the last one that the bot touched, which the check looks at. Others are too far
/// away to touch, because no track comes close to itself.
const NEAR: usize = 6;

/// Gates before and after one that may come close to it, because they lead to it and away from it.
pub(crate) const NEIGHBOURS: usize = 1;

/// Steps of the search for the nearest point of a way to a pad. The distance along a straight way is
/// convex, so each step keeps two thirds.
const SEARCH: usize = 20;

/// Way in centimetres past the first point of a path at which the bot appears.
const START: f64 = 1.0;

/// Depth in centimetres to which a body may be in something solid because of rounding.
const ROUNDING: f64 = 0.5;

/// Largest share of the turn at a gate by which a tuned gate aims to the inside of the bend.
const MOST_BEND: f64 = 0.5;

/// How large the search for tuned gates is.
const TUNING: Size = Size {
    people: 12,
    generations: 30,
    patience: 5.0,
    reachable: 0.0,
};

/// A path that a bot follows along a track.
#[derive(Clone)]
pub(crate) struct Track {
    /// Points along the path, as far apart as two pads, which come back to the first one.
    pub(crate) points: Vec<Point>,
    /// The gates, one at each point but the last, which is the first again.
    pub(crate) pads: Vec<TrackPad>,
    /// Radius of the body.
    pub(crate) radius: f64,
    /// Speed along the path.
    speed: f64,
    /// Speed on the way after each gate, which differs where a layer made that way longer or shorter.
    pub(crate) paces: Vec<f64>,
    /// How far in centimetres the path lies beside the track, before its layers.
    pub(crate) beside: f64,
}

impl Track {
    /// Returns a track along points with untuned gates for a body of a radius that follows a path.
    pub(crate) fn new(points: Vec<Point>, radius: f64, path: &Path) -> Self {
        let share = length(&points) / length(&closed(path.points.clone())).max(ROUNDING);
        let paces = vec![path.speed * share; points.len() - 1];
        let mut track = Self {
            pads: gates(&points, radius, &paces, UNTUNED),
            points,
            radius,
            speed: path.speed,
            paces,
            beside: 0.0,
        };
        let distances = path.points.iter().map(|point| track.distance(*point));
        track.beside = distances.fold(0.0, f64::max);
        track
    }

    /// Returns places along the track, half a radius of the body apart.
    pub(crate) fn places(&self) -> impl Iterator<Item = Point> {
        self.points.windows(2).flat_map(|ends| {
            let way = ends[1] - ends[0];
            let count = (way.length() / (self.radius / 2.0).max(1.0))
                .ceil()
                .max(1.0);
            (0..=count as usize).map(move |step| ends[0] + way * (step as f64 / count))
        })
    }

    /// Tells whether the body touches some things at a place.
    pub(crate) fn meets(&self, things: &Obstacles, place: Point) -> bool {
        things.touch(place, self.radius - ROUNDING)
    }

    /// Tells whether the body touches nothing solid on the track.
    pub(crate) fn is_clear(&self, walls: &Obstacles) -> bool {
        !self.places().any(|place| self.meets(walls, place))
    }

    /// Builds new gates that let each way take as long as it did between the points where they were before. Where the
    /// path turned back between two points, they were close together, and the bot keeps its speed.
    pub(crate) fn keep_time(&mut self, old: &[Point]) {
        let spaced = spacing(self.radius, self.speed);
        let ways = self.points.windows(2).zip(old.windows(2));
        let paces = ways.zip(&self.paces);
        let paces = paces.map(|((new, old), pace)| match length(old) {
            old if old < spaced / 2.0 => *pace,
            old => pace * length(new) / old,
        });
        self.paces = paces.collect();
        self.pads = gates(&self.points, self.radius, &self.paces, UNTUNED);
    }

    /// Returns where the bot appears: a little past the first point, along the way to it.
    pub(crate) fn start(&self) -> Point {
        let before = self.pads[0].rotation.apply(Point::new(1.0, 0.0, 0.0));
        self.points[0] + before * START
    }

    /// Tells whether no part of the track comes so close to a part farther along that the bot could touch
    /// its pads there.
    pub(crate) fn keeps_apart(&self) -> bool {
        let count = self.pads.len();
        let gap = reach(self.radius);
        (0..count).all(|one| {
            let far = (0..count).filter(|other| {
                let apart = (other + count - one) % count;
                apart > NEIGHBOURS && apart < count - NEIGHBOURS
            });
            far.into_iter()
                .all(|other| (self.points[one] - self.points[other]).length() > gap)
        })
    }

    /// Returns the gates without enough room: those that are too close to the one before or after, and those that another
    /// way of the track comes so close to that the bot could touch them there.
    pub(crate) fn blocked(&self) -> Vec<usize> {
        let count = self.pads.len();
        let spaced = spacing(self.radius, self.speed);
        let is_short = |way: usize| (self.points[way + 1] - self.points[way]).length() < spaced;
        let is_blocked = |&index: &usize| {
            let before = (index + count - 1) % count;
            let pad = &self.pads[index];
            let gap = self.radius + ALLOWED + pad.size.length() / 2.0;
            let mut others = (0..count).filter(|&way| way != index && way != before);
            is_short(index)
                || is_short(before)
                || others
                    .any(|way| off_line(pad.middle, self.points[way], self.points[way + 1]) <= gap)
        };
        (0..count).filter(is_blocked).collect()
    }

    /// Returns the distance of a point from the path.
    pub(crate) fn distance(&self, point: Point) -> f64 {
        let ways = self.points.windows(2);
        ways.map(|pair| off_line(point, pair[0], pair[1]))
            .fold(f64::INFINITY, f64::min)
    }

    /// Tells whether a bot whose fate was played got from pad to pad in their order and never left the space around the
    /// track. In a sharp turn, it may touch the pad before again, which sends it the right way. The pads have these
    /// numbers in the map. Each run begins at the same place.
    pub(crate) fn is_kept(&self, fate: &Fate, pads: std::ops::Range<usize>) -> bool {
        let Some(first) = fate.throws.first() else {
            return false;
        };
        let count = pads.len();
        let follows = |[one, next]: &[Thrown; 2]| {
            let ahead = (next.zone + count - one.zone) % count;
            next.place == first.place || ahead <= NEIGHBOURS || ahead >= count - NEIGHBOURS
        };
        let is_own = fate.throws.iter().all(|it| pads.contains(&it.zone));
        let (low, high) = bounds(&self.points);
        let room = ALLOWED + self.radius;
        let is_near = |[from, to]: [Point; 2]| {
            let ends = low.axes().into_iter().zip(from.axes());
            let others = to.axes().into_iter().zip(high.axes());
            ends.chain(others).all(|(less, more)| less - more <= room)
        };
        is_own && fate.throws.array_windows().all(follows) && fate.way.is_some_and(is_near)
    }

    /// Tells whether the bot stays on the track, and tunes its gates if it does not. Keeps the tuned gates
    /// if the bot stays on the track with them.
    pub(crate) fn tune(&mut self, run: Option<f64>) -> bool {
        if self.holds(run) {
            return true;
        }
        let lead = self.speed * (1.0 + JITTER) / SLOWEST_FRAMES;
        let judge = |genes: &Genes<2>, _: f64| {
            let tuned = Track {
                pads: gates(&self.points, self.radius, &self.paces, *genes),
                points: self.points.clone(),
                paces: self.paces.clone(),
                ..*self
            };
            let slowest = tuned.drift(run, &FRAMES[..1]);
            [slowest, slowest.max(tuned.drift(run, &FRAMES))]
        };
        let found = search(&[UNTUNED], &[[0.0, lead], [0.0, MOST_BEND]], TUNING, judge);
        let best = found.first().copied().unwrap_or(UNTUNED);
        self.pads = gates(&self.points, self.radius, &self.paces, best);
        self.holds(run)
    }

    /// Tells whether the bot stays on the track for a run, or a few rounds if a run has no end, at every
    /// frame rate of the check.
    fn holds(&self, run: Option<f64>) -> bool {
        self.drift(run, &FRAMES) <= 1.0
    }

    /// Returns the largest drift of the bot at some frame rates, as a share of the most that lets it touch
    /// the next gate, or infinity if it misses one.
    fn drift(&self, run: Option<f64>, frames: &[f64]) -> f64 {
        let ways = self.points.windows(2).zip(&self.paces);
        let round = ways
            .map(|(pair, pace)| (pair[1] - pair[0]).length() / pace)
            .sum::<f64>();
        let time = run.unwrap_or(2.0 * round).min(MOST_ROUNDS * round);
        let drifts = frames.iter().map(|frames| self.plays(time, 1.0 / frames));
        drifts.fold(0.0, f64::max) / (ALLOWED + self.radius)
    }

    /// Plays the bot along the track for a time with frames of about this length, and returns its largest
    /// drift beside the line, or infinity if it misses a gate or leaves the track.
    fn plays(&self, time: f64, frame: f64) -> f64 {
        let mut most: f64 = 0.0;
        let count = self.pads.len();
        let mut place = self.start();
        let mut speed = Point::default();
        let mut last = count - 1;
        let mut touched = vec![false; count];
        let mut clock = 0.0;
        let mut step = 0_u32;
        let mut before = place;
        while clock < time {
            let near = self.near(last);
            let crossed = Vec::from_iter(
                near.iter()
                    .map(|&index| self.touches_on(index, before, place)),
            );
            let now = Vec::from_iter(near.iter().map(|&index| self.touches(index, place)));
            let fresh = near
                .iter()
                .zip(&crossed)
                .filter(|(index, is_on)| **is_on && !touched[**index]);
            let fresh = Vec::from_iter(fresh.map(|(index, _)| *index));
            touched.iter_mut().for_each(|it| *it = false);
            for (index, is_on) in near.iter().zip(now) {
                touched[*index] = is_on;
            }
            if let Some(&newest) = fresh
                .iter()
                .max_by_key(|&&index| (index + count - last) % count)
            {
                if (newest + count - last) % count != 1 {
                    return f64::INFINITY;
                }
                last = newest;
                speed = self.pads[newest].speed;
            }
            let off = self.off_path(place, last);
            if off > ALLOWED + self.radius {
                return f64::INFINITY;
            }
            most = most.max(off);
            let length = frame * (1.0 + JITTER * (f64::from(step) * 1.7).sin());
            before = place;
            place = place + speed * length;
            clock += length;
            step += 1;
        }
        most
    }

    /// Returns the pads near the last one that the bot touched, or all of them if there are not more.
    fn near(&self, last: usize) -> Vec<usize> {
        let count = self.pads.len();
        let most = count.min(2 * NEAR + 1);
        let first = last + count - most / 2;
        (0..most).map(|shift| (first + shift) % count).collect()
    }

    /// Tells whether the body touches a pad when its middle is at a place.
    fn touches(&self, index: usize, place: Point) -> bool {
        self.gap(index, place) <= self.radius
    }

    /// Tells whether the body touches a pad anywhere on its way between two places in a frame, as the
    /// engine finds while it sweeps the body along.
    fn touches_on(&self, index: usize, from: Point, to: Point) -> bool {
        let pad = &self.pads[index];
        let reach = (to - from).length() / 2.0 + pad.size.length() / 2.0 + self.radius;
        if ((from + to) * 0.5 - pad.middle).length() > reach {
            return false;
        }
        let at = |share: f64| self.gap(index, from + (to - from) * share);
        let (mut low, mut high) = (0.0, 1.0);
        for _ in 0..SEARCH {
            let [one, other] = [(2.0 * low + high) / 3.0, (low + 2.0 * high) / 3.0];
            if at(one) <= at(other) {
                high = other;
            } else {
                low = one;
            }
        }
        at((low + high) / 2.0).min(at(0.0)).min(at(1.0)) <= self.radius
    }

    /// Returns the distance from the middle of the body at a place to the box of a pad.
    fn gap(&self, index: usize, place: Point) -> f64 {
        let pad = &self.pads[index];
        let local = pad.rotation.inverse().apply(place - pad.middle);
        let half = pad.size * 0.5;
        let nearest = Point::new(
            local.x.clamp(-half.x, half.x),
            local.y.clamp(-half.y, half.y),
            local.z.clamp(-half.z, half.z),
        );
        (local - nearest).length()
    }

    /// Returns how far a place is beside the way from the last gate that the bot touched to the next one.
    fn off_path(&self, place: Point, last: usize) -> f64 {
        let along = direction(self.points[last + 1] - self.points[last]);
        let from = place - self.points[last];
        (from - along * from.dot(along)).length()
    }
}

/// Tells whether no two tracks, and no two parts of one track, come so close that a bot could touch
/// the pads of the other.
pub(crate) fn are_apart(tracks: &[Track]) -> bool {
    tracks.iter().all(Track::keeps_apart) && are_pairs_apart(tracks)
}

/// Tells whether no track comes so close to the points of another one that a bot could touch its pads there.
pub(crate) fn are_pairs_apart(tracks: &[Track]) -> bool {
    let mut each = tracks.iter().enumerate();
    each.all(|(index, one)| {
        let mut others = tracks.iter().enumerate();
        others.all(|(number, other)| {
            let gap = reach(one.radius.max(other.radius));
            let mut points = one.points.iter();
            number == index || points.all(|point| other.distance(*point) > gap)
        })
    })
}
