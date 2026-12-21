//! Lets bots follow their paths along tracks of launch pads (docs/porting-followup.md, C-052).
//!
//! A launch pad replaces the whole speed of a body that begins to touch it. A bot that floats and has no
//! movement of its own keeps that speed until the next pad. So pads along a path, each turned like the
//! way where it lies and with the speed of the path, let the bot follow the path smoothly as one bot
//! with one spawn. A step by step check makes sure that it stays on the track.

use crate::heights::search::{Genes, Size, search};
use crate::model::map::{Area, Path};
use crate::model::space::{Point, Rotation};
use crate::model::{Scenario as Model, Sourced};
use crate::report::Report;

/// Drift in centimetres from the path that the check allows, which is also half the width and height of
/// a gate.
const ALLOWED: f64 = 10.0;

/// Thickness in centimetres of a gate along the way to it.
const THICKNESS: f64 = 20.0;

/// Shortest way in centimetres between two pads.
const SPACING: f64 = 40.0;

/// Fewest frames a second, during each of which the bot must not cross a whole pad.
const SLOWEST_FRAMES: f64 = 60.0;

/// Frames a second that the check plays.
const FRAMES: [f64; 3] = [60.0, 144.0, 240.0];

/// Share by which the time of a frame varies in the check.
const JITTER: f64 = 0.1;

/// Most rounds that the check plays.
const MOST_ROUNDS: f64 = 10.0;

/// Most launch pads of all tracks.
const MOST_PADS: usize = 5000;

/// Pads before and after the last one that the bot touched, which the check looks at. Others are too far
/// away to touch, because no track comes close to itself.
const NEAR: usize = 6;

/// Sharpest bend in degrees at a gate. At a sharper one, the bot would touch the gate before it again.
const SHARPEST: f64 = 135.0;

/// Bend in degrees from which on a way turns back, which the layers resolve instead.
const REVERSAL: f64 = 170.0;

/// Most rounds of leaving out the points at sharper bends.
const MOST_CUTS: usize = 20;

/// Gates before and after one that may come close to it, because they lead to it and away from it.
const NEIGHBOURS: usize = 1;

/// Steps of the search for the nearest point of a way to a pad. The distance along a straight way is
/// convex, so each step keeps two thirds.
const SEARCH: usize = 20;

/// Way in centimetres past the first point of a path at which the bot appears.
const START: f64 = 1.0;

/// Reason for the turns at the pads.
const LATE: &str = "the bot turns where it touches a launch pad, at most a frame late";

/// Reason for the corners of the path.
const SHARP: &str = "it takes corners as sharp as the points of its path";

/// Most layers in depth of all tracks.
const MOST_LAYERS: usize = 4;

/// Untuned gates: they stand at their points and aim straight at the next one.
const UNTUNED: Genes<2> = [0.0, 0.0];

/// Largest share of the turn at a gate by which a tuned gate aims to the inside of the bend.
const MOST_BEND: f64 = 0.5;

/// How large the search for tuned gates is.
const TUNING: Size = Size {
    people: 12,
    generations: 30,
    patience: 5.0,
    reachable: 0.0,
};

/// Reason for parts of a path that lie farther away.
const DEEPER: &str = "parts of its path lie a little farther from the player, so that they keep apart, and it looks a little \
     smaller there";

/// Reason for frame rates that the check does not cover.
const FEW_FRAMES: &str = "below 60 frames a second, it may leave its track";

/// A launch pad of a track, in the coordinates of the model: a gate across the way to a point, which sends
/// the bot on to the next one.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct TrackPad {
    /// Middle of its box.
    pub middle: Point,
    /// How it is turned: its first axis leads along the way to its point.
    pub rotation: Rotation,
    /// Thickness of its box along that way, and its width and height.
    pub size: Point,
    /// Speed that it gives along the way to the next point.
    pub speed: Point,
}

/// A path that a bot follows along a track.
struct Track {
    /// Points along the path, as far apart as two pads, which come back to the first one.
    points: Vec<Point>,
    /// The gates, one at each point but the last, which is the first again.
    pads: Vec<TrackPad>,
    /// Radius of the body.
    radius: f64,
    /// Speed along the path.
    speed: f64,
}

/// Returns the scenario in which every bot that follows a path does so along a track of launch pads,
/// and the pads, if all paths can have one. Reports each path then.
pub(super) fn lay(model: &Model, report: &mut Report) -> Option<(Model, Vec<TrackPad>)> {
    let map = &model.geometry.as_ref()?.value;
    let paths = Vec::from_iter(
        map.spawn_groups
            .iter()
            .enumerate()
            .filter_map(|(index, group)| Some((index, group.path.as_ref()?))),
    );
    let eyes = player_eyes(model)?;
    if paths.is_empty() {
        return None;
    }
    let tracks: Option<Vec<_>> = paths
        .iter()
        .map(|(index, path)| track(model, *index, &path.value))
        .collect();
    let mut tracks = tracks?;
    let deeper = layer(&mut tracks, eyes, &obstacles(model));
    let deeper = deeper?;
    let pads = tracks.iter().map(|track| track.pads.len()).sum::<usize>();
    let run = run_time(model);
    let is_clear = are_apart(&tracks) && others_stay_away(model, &tracks);
    if pads > MOST_PADS || !is_clear || !tracks.iter_mut().all(|track| track.tune(run)) {
        return None;
    }
    let mut new = model.clone();
    for (((index, path), track), deeper) in paths.iter().zip(&tracks).zip(deeper) {
        follow(&mut new, *index, track);
        report_track(path, track, deeper, report);
    }
    Some((
        new,
        tracks.into_iter().flat_map(|track| track.pads).collect(),
    ))
}

/// Returns where the eyes of the player are, if the player cannot move, so that it never gets into a
/// track.
fn player_eyes(model: &Model) -> Option<Point> {
    let player = &model.player.as_ref()?.value.character;
    let spawn = model.geometry.as_ref()?.value.player_spawns.first()?;
    let eyes = spawn.position + Point::new(0.0, 0.0, player.eye_height);
    (player.movement.speed <= 0.0).then_some(eyes)
}

/// Returns the places where other bots appear, each with how far from it a track has to stay: their
/// radius and the size of the place.
fn obstacles(model: &Model) -> Vec<(Point, f64)> {
    let Some(map) = model.geometry.as_ref().map(|map| &map.value) else {
        return Vec::new();
    };
    let others = map.spawn_groups.iter().filter(|group| group.path.is_none());
    let found = others.flat_map(|group| {
        let kinds = model.bots.value.kinds.iter();
        let bots = kinds.filter(|kind| group.bots.contains(&kind.name));
        let radius = bots
            .filter_map(|kind| kind.profile.as_ref())
            .map(|bot| bot.value.character.hitbox.radius)
            .fold(0.0, f64::max);
        let areas = group.areas.iter();
        areas.map(move |area| (area.position, radius + area.size.length() / 2.0))
    });
    found.collect()
}

/// Gives the points of all tracks their layers in depth, seen from the eyes of the player, and builds
/// their gates. Returns for each track how much farther its farthest point lies, or nothing if a point
/// finds no free layer.
fn layer(tracks: &mut [Track], eyes: Point, obstacles: &[(Point, f64)]) -> Option<Vec<f64>> {
    let mut placed: Vec<(usize, usize, usize, Point, f64)> = Vec::new();
    let mut deeper = Vec::with_capacity(tracks.len());
    for (number, track) in tracks.iter_mut().enumerate() {
        let count = track.points.len() - 1;
        let mut layers = Vec::with_capacity(count);
        let mut current = 0;
        let step = reach(track.radius) + ALLOWED;
        for index in 0..count {
            let point = track.points[index];
            let moved = |layer: usize| point + direction(point - eyes) * (layer as f64 * step);
            let is_free = |layer: usize| {
                let place = moved(layer);
                let mut earlier = placed.iter();
                let near_points = earlier.any(|&(other, at, _, other_place, radius)| {
                    let apart = index.abs_diff(at).min(count - index.abs_diff(at));
                    let is_neighbour = other == number && apart <= NEIGHBOURS;
                    !is_neighbour
                        && (other_place - place).length() <= reach(radius.max(track.radius))
                });
                let mut fixed = obstacles.iter();
                let near_obstacle = fixed.any(|&(other_place, radius)| {
                    (other_place - place).length() <= reach(track.radius) / 2.0 + radius
                });
                !near_points && !near_obstacle
            };
            if !is_free(current) {
                current = (0..MOST_LAYERS).find(|&layer| is_free(layer))?;
            }
            placed.push((number, index, current, moved(current), track.radius));
            layers.push(current);
        }
        for (point, layer) in track.points.iter_mut().zip(&layers) {
            *point = *point + direction(*point - eyes) * (*layer as f64 * step);
        }
        let last = count;
        track.points[last] = track.points[0];
        track.pads = gates(&track.points, track.radius, track.speed, UNTUNED);
        let deepest = layers.iter().copied().max().unwrap_or_default();
        deeper.push(deepest as f64 * step);
    }
    Some(deeper)
}

/// Returns the time of a run in seconds of the game, if a run ends.
fn run_time(model: &Model) -> Option<f64> {
    (!model.infinite_time.value).then_some(model.time_limit.value * model.time_scale.value)
}

/// Builds the track of the path of a spawn group, if its bots can follow one.
fn track(model: &Model, index: usize, path: &Path) -> Option<Track> {
    let group = &model.geometry.as_ref()?.value.spawn_groups[index];
    let kinds = model.bots.value.kinds.iter();
    let radius = kinds
        .filter(|kind| group.bots.contains(&kind.name))
        .filter_map(|kind| kind.profile.as_ref())
        .map(|bot| bot.value.character.hitbox.radius)
        .fold(None, |most: Option<f64>, radius| {
            Some(most.map_or(radius, |most| most.max(radius)))
        })?;
    if path.speed <= 0.0 || path.points.len() < 2 {
        return None;
    }
    let spaced = spacing(radius, path.speed);
    let points = blunt(even_points(&path.points, spaced), spaced);
    Some(Track {
        pads: gates(&points, radius, path.speed, UNTUNED),
        points,
        radius,
        speed: path.speed,
    })
}

/// Builds the gates at the points of a closed path for a body with a radius and a speed, tuned by how
/// far each one stands before its point and how much it aims to the inside of its bend.
fn gates(points: &[Point], radius: f64, speed: f64, [lead, bend]: Genes<2>) -> Vec<TrackPad> {
    let count = points.len() - 1;
    let way = |index: usize| direction(points[index + 1] - points[index]);
    let gates = (0..count).map(|index| {
        let before = way((index + count - 1) % count);
        let after = way(index);
        let aim = direction(after + (after - before) * bend);
        gate(points[index] - before * lead, before, aim, radius, speed)
    });
    gates.collect()
}

/// Returns a way of length 1, or ahead along x if it has no length.
fn direction(way: Point) -> Point {
    let length = way.length();
    if length > 0.0 {
        way * (1.0 / length)
    } else {
        Point::new(1.0, 0.0, 0.0)
    }
}

/// Returns the way between two gates for a body of a radius and a speed: at least the way of the longest
/// frame of the check at the fewest frames, so that no frame crosses two gates, and at least the width of
/// the body and the thickness of a gate with room to spare, so that it never touches two at once.
fn spacing(radius: f64, speed: f64) -> f64 {
    let frame = speed * (1.0 + JITTER) / SLOWEST_FRAMES;
    SPACING.max(frame).max(2.0 * radius + THICKNESS + ALLOWED)
}

/// Leaves out the points of a closed path at bends of more than the sharpest, and spreads the others
/// evenly again with a spacing, until no bend is that sharp.
fn blunt(mut points: Vec<Point>, spacing: f64) -> Vec<Point> {
    for _ in 0..MOST_CUTS {
        let count = points.len() - 1;
        let way = |index: usize| direction(points[(index + 1) % count] - points[index % count]);
        let is_sharp = |index: usize| {
            let turn = way(index + count - 1).dot(way(index));
            turn < SHARPEST.to_radians().cos() && turn > REVERSAL.to_radians().cos()
        };
        let kept = Vec::from_iter(
            (0..count)
                .filter(|&index| !is_sharp(index))
                .map(|index| points[index]),
        );
        if kept.len() == count || kept.len() < 3 {
            break;
        }
        points = even_points(&kept, spacing);
    }
    points
}

/// Returns points along a closed path, all equally far apart and at most so far, from its first point on
/// and back to it.
fn even_points(corners: &[Point], spacing: f64) -> Vec<Point> {
    let mut closed = corners.to_vec();
    closed.extend(corners.first());
    let lengths = Vec::from_iter(closed.windows(2).map(|pair| (pair[1] - pair[0]).length()));
    let total: f64 = lengths.iter().sum();
    let count = (total / spacing).ceil().max(1.0) as usize;
    let step = total / count as f64;
    let mut found = Vec::with_capacity(count + 1);
    let (mut leg, mut start) = (0, 0.0);
    for number in 0..count {
        let distance = number as f64 * step;
        while leg + 1 < lengths.len() && start + lengths[leg] < distance {
            start += lengths[leg];
            leg += 1;
        }
        let share = if lengths[leg] > 0.0 {
            (distance - start) / lengths[leg]
        } else {
            0.0
        };
        found.push(closed[leg] + (closed[leg + 1] - closed[leg]) * share);
    }
    found.extend(corners.first());
    found
}

/// Builds the gate at a point that the bot comes to from a direction, which it touches when its middle
/// is there, and which sends it on in another direction.
fn gate(point: Point, before: Point, after: Point, radius: f64, speed: f64) -> TrackPad {
    TrackPad {
        middle: point + before * (radius + THICKNESS / 2.0),
        rotation: facing(before),
        size: Point::new(THICKNESS, 2.0 * ALLOWED, 2.0 * ALLOWED),
        speed: after * speed,
    }
}

/// Returns the turn whose first axis leads in a direction of length 1.
fn facing(along: Point) -> Rotation {
    let pitch = along.z.clamp(-1.0, 1.0).asin().to_degrees();
    let yaw = along.y.atan2(along.x).to_degrees();
    Rotation::from_degrees(0.0, pitch, yaw)
}

/// Tells whether no two tracks, and no two parts of one track, come so close that a bot could touch
/// the pads of the other.
fn are_apart(tracks: &[Track]) -> bool {
    let each_apart = tracks.iter().all(Track::keeps_apart);
    each_apart
        && tracks.iter().enumerate().all(|(index, one)| {
            tracks[index + 1..].iter().all(|other| {
                let gap = reach(one.radius.max(other.radius));
                one.points.iter().all(|point| other.distance(*point) > gap)
            })
        })
}

/// Returns how far from its path a body of a radius may reach a gate: its drift and radius, and the
/// half width and thickness of the gate.
fn reach(radius: f64) -> f64 {
    2.0 * (radius + ALLOWED) + THICKNESS
}

/// Tells whether every other bot stands still and appears away from all tracks: farther from each gate
/// than the layers keep it, and, if two bots can be there at once, farther from each way than the bodies
/// reach.
fn others_stay_away(model: &Model, tracks: &[Track]) -> bool {
    let Some(map) = model.geometry.as_ref().map(|map| &map.value) else {
        return false;
    };
    let others = map.spawn_groups.iter().filter(|group| group.path.is_none());
    let kinds = model.bots.value.kinds.iter();
    let mut bots = kinds.filter(|kind| others.clone().any(|group| group.bots.contains(&kind.name)));
    let still = bots.all(|kind| {
        kind.profile
            .as_ref()
            .is_none_or(|bot| stands_still(&bot.value))
    });
    let away = obstacles(model).iter().all(|&(place, radius)| {
        tracks.iter().all(|track| {
            let mut gates = track.points.iter();
            let gates_away =
                gates.all(|point| (*point - place).length() > reach(track.radius) / 2.0 + radius);
            let alone = model.bots.value.count <= 1;
            gates_away && (alone || track.distance(place) > track.radius + radius)
        })
    });
    still && away
}

/// Tells whether a bot never moves by itself.
fn stands_still(bot: &crate::model::profiles::Bot) -> bool {
    bot.patterns.is_empty() && bot.boost.is_none() && bot.dash.is_none() && bot.approach.is_none()
}

/// Lets the bots of a spawn group follow its track: they float, have no movement of their own, and
/// appear just past its first point.
fn follow(model: &mut Model, index: usize, track: &Track) {
    let Some(map) = model.geometry.as_mut().map(|map| &mut map.value) else {
        return;
    };
    let group = &mut map.spawn_groups[index];
    let first = group.areas.first().copied().unwrap_or_default();
    group.areas = vec![Area {
        position: track.start(),
        size: Point::default(),
        spread: Point::default(),
        ..first
    }];
    group.path = None;
    let names = group.bots.clone();
    let kinds = model
        .bots
        .value
        .kinds
        .iter_mut()
        .filter(|kind| names.contains(&kind.name));
    for bot in kinds.filter_map(|kind| kind.profile.as_mut()) {
        bot.value.character.movement.gravity = 0.0;
        bot.value.patterns.clear();
    }
}

/// Reports the track of a path, and how much farther its farthest part lies.
fn report_track(path: &Sourced<Path>, track: &Track, deeper: f64, report: &mut Report) {
    let mut target = format!("track of {} launch pads", track.pads.len());
    if deeper > 0.0 {
        target += &format!(", up to {} cm farther away", deeper.round());
    }
    let reasons = [
        Some(LATE),
        Some(SHARP),
        Some(FEW_FRAMES),
        (deeper > 0.0).then_some(DEEPER),
    ];
    report.add_value(
        path,
        Some(target),
        &Vec::from_iter(reasons.into_iter().flatten()),
    );
}

impl Track {
    /// Returns where the bot appears: a little past the first point, along the way to it.
    fn start(&self) -> Point {
        let before = self.pads[0].rotation.apply(Point::new(1.0, 0.0, 0.0));
        self.points[0] + before * START
    }

    /// Tells whether no part of the track comes so close to a part farther along that the bot could touch
    /// its pads there.
    fn keeps_apart(&self) -> bool {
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

    /// Returns the distance of a point from the path.
    fn distance(&self, point: Point) -> f64 {
        let ways = self.points.windows(2);
        ways.map(|pair| off_line(point, pair[0], pair[1]))
            .fold(f64::INFINITY, f64::min)
    }

    /// Tells whether the bot stays on the track, and tunes its gates if it does not. Keeps the tuned gates
    /// if the bot stays on the track with them.
    fn tune(&mut self, run: Option<f64>) -> bool {
        if self.holds(run) {
            return true;
        }
        let lead = self.speed * (1.0 + JITTER) / SLOWEST_FRAMES;
        let judge = |genes: &Genes<2>, _: f64| {
            let tuned = Track {
                pads: gates(&self.points, self.radius, self.speed, *genes),
                points: self.points.clone(),
                ..*self
            };
            let slowest = tuned.drift(run, &FRAMES[..1]);
            [slowest, slowest.max(tuned.drift(run, &FRAMES))]
        };
        let found = search(&[UNTUNED], &[[0.0, lead], [0.0, MOST_BEND]], TUNING, judge);
        let best = found.first().copied().unwrap_or(UNTUNED);
        self.pads = gates(&self.points, self.radius, self.speed, best);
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
        let round = self
            .points
            .windows(2)
            .map(|pair| (pair[1] - pair[0]).length())
            .sum::<f64>()
            / self.speed;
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
            let near =
                Vec::from_iter((0..=2 * NEAR).map(|shift| (last + count - NEAR + shift) % count));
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

    /// Returns how far a place is beside the line along which the last gate that the bot touched sent it.
    fn off_path(&self, place: Point, last: usize) -> f64 {
        let along = direction(self.pads[last].speed);
        let from = place - self.points[last];
        (from - along * from.dot(along)).length()
    }
}

/// Returns the distance of a point from the stretch between two others.
fn off_line(point: Point, start: Point, end: Point) -> f64 {
    let way = end - start;
    let length = way.dot(way);
    let share = if length > 0.0 {
        ((point - start).dot(way) / length).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (point - (start + way * share)).length()
}

/// Tests for the tracks.
#[cfg(test)]
mod tests {
    use super::*;

    /// Returns a track around a square with sides of this length.
    fn square(side: f64, speed: f64) -> Track {
        let path = Path {
            points: vec![
                Point::new(0.0, 0.0, 0.0),
                Point::new(0.0, side, 0.0),
                Point::new(0.0, side, side),
                Point::new(0.0, 0.0, side),
            ],
            speed,
        };
        let points = even_points(&path.points, spacing(20.0, speed));
        Track {
            pads: gates(&points, 20.0, speed, UNTUNED),
            points,
            radius: 20.0,
            speed,
        }
    }

    /// Points are equally far apart, and the last one is the first again.
    #[test]
    fn points_are_even() {
        let points = even_points(
            &[Point::new(0.0, 0.0, 0.0), Point::new(0.0, 100.0, 0.0)],
            40.0,
        );
        assert_eq!(points.len(), 6);
        assert_eq!(points[5], points[0]);
        assert!((points[1].y - 200.0 / 5.0).abs() < 1e-9);
    }

    /// A gate sends the bot on along the next way, and a body touches it when its middle reaches its point
    /// on the way there.
    #[test]
    fn gates_send_bots_on() {
        let track = square(400.0, 800.0);
        let first = track.pads[0];
        assert!((first.speed - Point::new(0.0, 800.0, 0.0)).length() < 1e-9);
        assert!(track.touches(0, Point::new(0.0, 0.0, -0.5)));
        assert!(!track.touches(0, Point::new(0.0, 0.0, 0.5)));
    }

    /// A bot goes round a square at the usual frame rates and stays on its track if it is slow enough to
    /// turn at each corner in time. At 1600 cm/s, it turns up to 29 cm late at 60 frames a second, and
    /// then misses the next gate.
    #[test]
    fn only_slow_bots_stay_on_sharp_tracks() {
        assert!(square(400.0, 800.0).holds(None));
        assert!(!square(400.0, 1600.0).holds(None));
    }

    /// Returns a track along points around a path for a body of a radius and a speed.
    fn along(corners: Vec<Point>, radius: f64, speed: f64) -> Track {
        let points = even_points(&corners, spacing(radius, speed));
        Track {
            pads: gates(&points, radius, speed, UNTUNED),
            points,
            radius,
            speed,
        }
    }

    /// A path that runs back over itself gets a layer farther away from the player for its way back, and
    /// then keeps apart from itself.
    #[test]
    fn ways_back_get_layers() {
        let corners = vec![
            Point::new(3000.0, 0.0, 0.0),
            Point::new(3000.0, 1600.0, 0.0),
            Point::new(3000.0, 1600.0, 5.0),
            Point::new(3000.0, 0.0, 5.0),
        ];
        let mut tracks = [along(corners, 20.0, 400.0)];
        assert!(!tracks[0].keeps_apart());
        let deeper = layer(&mut tracks, Point::default(), &[]).expect("a layer is free");
        assert!(deeper[0] >= reach(20.0), "{deeper:?}");
        assert!(tracks[0].keeps_apart());
        let farthest = tracks[0]
            .points
            .iter()
            .map(|point| point.x)
            .fold(0.0, f64::max);
        assert!(farthest > 3000.0 + reach(20.0), "{farthest}");
    }

    /// A bot on a ring drifts out at each late turn. Untuned gates lose it at 60 frames a second, and
    /// tuned ones keep it on the track.
    #[test]
    fn tuned_gates_keep_bots_on_curves() {
        let corners = Vec::from_iter((0..24).map(|index| {
            let angle = (f64::from(index) * 15.0).to_radians();
            Point::new(0.0, 400.0 * angle.cos(), 400.0 * angle.sin())
        }));
        let mut track = along(corners, 55.0, 700.0);
        assert!(!track.holds(None));
        assert!(track.tune(None));
    }
}
