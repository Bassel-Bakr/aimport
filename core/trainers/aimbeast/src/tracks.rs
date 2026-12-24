//! Lets bots follow their paths along tracks of launch pads (docs/porting-followup.md, C-052).
//!
//! A launch pad replaces the whole speed of a body that begins to touch it. A bot that floats and has no
//! movement of its own keeps that speed until the next pad. So pads along a path, each turned like the
//! way where it lies and with the speed of the path, let the bot follow the path smoothly as one bot
//! with one spawn. A step by step check makes sure that it stays on the track.

use crate::heights::search::{Genes, Size, search};
use crate::model::map::{Area, Path};
use crate::model::solid::Surface;
use crate::model::space::{Point, Rotation, bends, off_line};
use crate::model::{Scenario as Model, Sourced};
use crate::obstacles::Obstacles;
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

/// Distance in centimetres from a straight way within which a point gets no gate.
const STRAIGHT: f64 = 2.0;

/// Farthest that a track with gates only at bends may lie beside its path, in centimetres.
const BESIDE: f64 = 20.0;

/// Way in centimetres past the first point of a path at which the bot appears.
const START: f64 = 1.0;

/// Reason for the turns at the pads.
const LATE: &str = "the bot turns where it touches a launch pad, at most a frame late";

/// Reason for the corners of the path.
const SHARP: &str = "it takes corners as sharp as the points of its path";

/// Most layers in depth of all tracks.
const MOST_LAYERS: usize = 4;

/// Least distance of a layer to the player, as a share of that of the path.
const NEAREST: f64 = 0.5;

/// Depth in centimetres to which a body may be in something solid because of rounding.
const ROUNDING: f64 = 0.5;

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

/// Reason for parts of a path that lie nearer.
const NEARER: &str = "parts of its path lie a little nearer to the player, so that they keep apart, and it looks a little \
     larger there";

/// Reason for scenery that had to make room.
const OPENED: &str = "scenery that nothing touches is left out where the bot passes through it, because it would be solid";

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
#[derive(Clone)]
struct Track {
    /// Points along the path, as far apart as two pads, which come back to the first one.
    points: Vec<Point>,
    /// The gates, one at each point but the last, which is the first again.
    pads: Vec<TrackPad>,
    /// Radius of the body.
    radius: f64,
    /// Speed along the path.
    speed: f64,
    /// Speed on the way after each gate, which differs where a layer made that way longer or shorter.
    paces: Vec<f64>,
    /// How far in centimetres the path lies beside the track, before its layers.
    beside: f64,
}

/// A point of a track in its layer.
struct Placed {
    /// Number of its track.
    track: usize,
    /// Its number along the track.
    index: usize,
    /// Number of points of the track.
    count: usize,
    /// The point before it on the track, if there is one.
    before: Option<Point>,
    /// Where it is.
    place: Point,
    /// Radius of the body that comes there.
    radius: f64,
}

impl Placed {
    /// Tells whether a body could touch the gates of both points at once, or, if the ways between the points count too,
    /// the gate of one on its way to the other. Points that follow each other on a track do not count.
    fn is_near(&self, other: &Self, with_ways: bool) -> bool {
        let apart = self.index.abs_diff(other.index);
        let apart = if self.track == other.track {
            apart.min(self.count - apart)
        } else {
            usize::MAX
        };
        let gap = reach(self.radius.max(other.radius));
        let is_on = |one: &Self, other: &Self| {
            let before = one.before.unwrap_or(one.place);
            off_line(other.place, before, one.place) <= gap
        };
        let is_close = (self.place - other.place).length() <= gap;
        let has_ways = with_ways && apart > NEIGHBOURS + 1;
        apart > NEIGHBOURS && is_close || has_ways && (is_on(self, other) || is_on(other, self))
    }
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
    let ways = Vec::from_iter(paths.iter().map(|(index, path)| (*index, &path.value)));
    let walls = Obstacles::of(&map);
    let (tracks, deeper) =
        at_bends(model, &ways, eyes, &walls).or_else(|| in_layers(model, &ways, eyes, &walls))?;
    let mut new = model.clone();
    let is_open = clear_way(&mut new, &tracks);
    for (((index, path), track), deeper) in paths.iter().zip(&tracks).zip(deeper) {
        follow(&mut new, *index, track);
        report_track(path, track, deeper, is_open, report);
    }
    Some((
        new,
        tracks.into_iter().flat_map(|track| track.pads).collect(),
    ))
}

/// Returns tracks with gates only where the paths of spawn groups bend, in layers seen from the eyes of the player if
/// they need any, and how much deeper each one gets, if the bots stay on them.
fn at_bends(
    model: &Model,
    paths: &[(usize, &Path)],
    eyes: Point,
    walls: &Obstacles,
) -> Option<(Vec<Track>, Vec<f64>)> {
    let tracks = paths
        .iter()
        .map(|(index, path)| bent(path, body(model, *index, path)?));
    let mut tracks = tracks.collect::<Option<Vec<_>>>()?;
    let have_room = |tracks: &[Track]| {
        tracks.iter().all(|track| track.blocked().is_empty()) && are_pairs_apart(tracks)
    };
    let is_open = have_room(&tracks) && tracks.iter().all(|track| track.is_clear(walls));
    let deeper = if is_open {
        vec![0.0; tracks.len()]
    } else {
        let others = obstacles(model);
        layer(&mut tracks, eyes, &others, walls, true)?
    };
    let is_clear = have_room(&tracks) && others_stay_away(model, &tracks);
    (is_clear && are_held(model, &mut tracks)).then_some((tracks, deeper))
}

/// Returns a track for a body of a radius with gates only where a path bends. Leaves out gates without enough room, as
/// long as the track stays close to the path, so some of them may remain.
fn bent(path: &Path, radius: f64) -> Option<Track> {
    let way = closed(path.points.clone());
    let mut kept = bends(&path.points, STRAIGHT);
    loop {
        let points = closed(kept.iter().map(|&index| way[index]).collect());
        let track = Track::new(points, radius, path);
        let blocked = track.blocked().into_iter().filter(|&gate| gate > 0);
        let detours = blocked.map(|gate| (gate, detour(&way, &kept, gate)));
        let small = detours.filter(|(_, beside)| *beside <= BESIDE);
        let Some((gate, _)) = small.min_by(|one, other| one.1.total_cmp(&other.1)) else {
            return (kept.len() > 1).then_some(track);
        };
        kept.remove(gate);
    }
}

/// Returns how far a way lies beside a track along some of its points if the track leaves out one of them.
fn detour(way: &[Point], kept: &[usize], left_out: usize) -> f64 {
    let from = kept[left_out - 1];
    let to = kept.get(left_out + 1).copied().unwrap_or(way.len() - 1);
    let between = way[from..to].iter();
    between
        .map(|point| off_line(*point, way[from], way[to]))
        .fold(0.0, f64::max)
}

/// Returns tracks with gates spread evenly along the paths of spawn groups, in layers seen from the eyes of the player,
/// and how much deeper each one gets, if the bots stay on them.
fn in_layers(
    model: &Model,
    paths: &[(usize, &Path)],
    eyes: Point,
    walls: &Obstacles,
) -> Option<(Vec<Track>, Vec<f64>)> {
    let tracks = paths.iter().map(|(index, path)| {
        let radius = body(model, *index, path)?;
        let spaced = spacing(radius, path.speed);
        let points = blunt(even_points(&path.points, spaced), spaced);
        Some(Track::new(points, radius, path))
    });
    let mut tracks = tracks.collect::<Option<Vec<_>>>()?;
    let deeper = layer(&mut tracks, eyes, &obstacles(model), walls, false)?;
    let is_clear = are_apart(&tracks) && others_stay_away(model, &tracks);
    (is_clear && are_held(model, &mut tracks)).then_some((tracks, deeper))
}

/// Tells whether the bots stay on tracks that do not need too many pads, and tunes their gates.
fn are_held(model: &Model, tracks: &mut [Track]) -> bool {
    let run = run_time(model);
    let pads = tracks.iter().map(|track| track.pads.len()).sum::<usize>();
    pads <= MOST_PADS && tracks.iter_mut().all(|track| track.tune(run))
}

/// Returns the length of the way along points.
fn length(points: &[Point]) -> f64 {
    let ways = points.windows(2);
    ways.map(|ends| (ends[1] - ends[0]).length()).sum()
}

/// Returns the points of a path with its first one again at the end.
fn closed(mut points: Vec<Point>) -> Vec<Point> {
    points.extend(points.first().copied());
    points
}

/// Leaves out the scenery that tracks lead through, because it becomes solid. Tells whether there was any.
fn clear_way(model: &mut Model, tracks: &[Track]) -> bool {
    let Some(map) = model.geometry.as_mut().map(|map| &mut map.value) else {
        return false;
    };
    let count = map.solids.len();
    map.solids.retain(|solid| {
        let shape = Obstacles::new([solid]);
        let is_met = |track: &Track| track.places().any(|place| track.meets(&shape, place));
        solid.surface != Surface::Scenery || !tracks.iter().any(is_met)
    });
    map.solids.len() < count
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

/// Gives the points of all tracks their layers in depth, away from the player, or towards the player if something
/// solid is in the way there. The ways between the points may count too. Returns for each track how much farther its farthest point lies, which is negative for
/// nearer ones, or nothing if a point finds no free layer.
fn layer(
    tracks: &mut [Track],
    eyes: Point,
    others: &[(Point, f64)],
    walls: &Obstacles,
    with_ways: bool,
) -> Option<Vec<f64>> {
    let (new, deeper) = [1.0, -1.0].into_iter().find_map(|side| {
        let mut new = tracks.to_vec();
        let deeper = stack(&mut new, eyes, others, side, with_ways)?;
        let is_clear = new.iter().all(|track| track.is_clear(walls));
        is_clear.then_some((new, deeper))
    })?;
    tracks.clone_from_slice(&new);
    Some(deeper)
}

/// Gives the points of all tracks their layers on one side: 1 is away from the eyes of the player, -1 is towards them.
/// The ways between the points may count too. Builds their gates. Returns how much farther the farthest point of each track lies, or nothing if a point finds no
/// free layer.
fn stack(
    tracks: &mut [Track],
    eyes: Point,
    obstacles: &[(Point, f64)],
    side: f64,
    with_ways: bool,
) -> Option<Vec<f64>> {
    let mut placed: Vec<Placed> = Vec::new();
    let mut deeper = Vec::with_capacity(tracks.len());
    for (number, track) in tracks.iter_mut().enumerate() {
        let count = track.points.len() - 1;
        let mut layers = Vec::with_capacity(count);
        let mut current = 0;
        let step = side * (reach(track.radius) + ALLOWED);
        for index in 0..count {
            let point = track.points[index];
            let moved = |layer: usize| point + direction(point - eyes) * (layer as f64 * step);
            let is_free = |layer: usize| {
                let place = moved(layer);
                let new = Placed {
                    track: number,
                    index,
                    count,
                    before: placed.last().filter(|_| index > 0).map(|last| last.place),
                    place,
                    radius: track.radius,
                };
                let mut earlier = placed.iter();
                let near_points = earlier.any(|other| new.is_near(other, with_ways));
                let mut fixed = obstacles.iter();
                let near_obstacle = fixed.any(|&(other_place, radius)| {
                    (other_place - place).length() <= reach(track.radius) / 2.0 + radius
                });
                let is_far = (place - eyes).length() >= NEAREST * (point - eyes).length();
                !near_points && !near_obstacle && is_far
            };
            if !is_free(current) {
                current = (0..MOST_LAYERS).find(|&layer| is_free(layer))?;
            }
            placed.push(Placed {
                track: number,
                index,
                count,
                before: placed.last().filter(|_| index > 0).map(|last| last.place),
                place: moved(current),
                radius: track.radius,
            });
            layers.push(current);
        }
        let old = track.points.clone();
        for (point, layer) in track.points.iter_mut().zip(&layers) {
            *point = *point + direction(*point - eyes) * (*layer as f64 * step);
        }
        let last = count;
        track.points[last] = track.points[0];
        track.keep_time(&old);
        let deepest = layers.iter().copied().max().unwrap_or_default();
        deeper.push(deepest as f64 * step);
    }
    Some(deeper)
}

/// Returns the time of a run in seconds of the game, if a run ends.
fn run_time(model: &Model) -> Option<f64> {
    (!model.infinite_time.value).then_some(model.time_limit.value * model.time_scale.value)
}

/// Returns the radius of the largest bot of a spawn group, if it can follow a track along a path.
fn body(model: &Model, index: usize, path: &Path) -> Option<f64> {
    let group = &model.geometry.as_ref()?.value.spawn_groups[index];
    let kinds = model.bots.value.kinds.iter();
    let radius = kinds
        .filter(|kind| group.bots.contains(&kind.name))
        .filter_map(|kind| kind.profile.as_ref())
        .map(|bot| bot.value.character.hitbox.radius)
        .fold(None, |most: Option<f64>, radius| {
            Some(most.map_or(radius, |most| most.max(radius)))
        })?;
    (path.speed > 0.0 && path.points.len() > 1).then_some(radius)
}

/// Builds the gates at the points of a closed path for a body with a radius and a speed on each way, tuned by how
/// far each one stands before its point and how much it aims to the inside of its bend.
fn gates(points: &[Point], radius: f64, paces: &[f64], [lead, bend]: Genes<2>) -> Vec<TrackPad> {
    let count = points.len() - 1;
    let way = |index: usize| direction(points[index + 1] - points[index]);
    let gates = (0..count).map(|index| {
        let before = way((index + count - 1) % count);
        let after = way(index);
        let aim = direction(after + (after - before) * bend);
        gate(
            points[index] - before * lead,
            before,
            aim,
            radius,
            paces[index],
        )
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
    tracks.iter().all(Track::keeps_apart) && are_pairs_apart(tracks)
}

/// Tells whether no track comes so close to the points of another one that a bot could touch its pads there.
fn are_pairs_apart(tracks: &[Track]) -> bool {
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

/// Reports the track of a path, how much farther its farthest part lies, or how much nearer if that is negative, and
/// whether scenery had to make room.
fn report_track(
    path: &Sourced<Path>,
    track: &Track,
    deeper: f64,
    is_open: bool,
    report: &mut Report,
) {
    let mut target = format!("track of {} launch pads", track.pads.len());
    if track.beside > STRAIGHT {
        target += &format!(", up to {} cm beside the path", track.beside.round());
    }
    if deeper != 0.0 {
        let way = if deeper > 0.0 {
            "farther away"
        } else {
            "nearer"
        };
        target += &format!(", up to {} cm {way}", deeper.abs().round());
    }
    let reasons = [
        Some(LATE),
        Some(SHARP),
        Some(FEW_FRAMES),
        (deeper > 0.0).then_some(DEEPER),
        (deeper < 0.0).then_some(NEARER),
        is_open.then_some(OPENED),
    ];
    report.add_value(
        path,
        Some(target),
        &Vec::from_iter(reasons.into_iter().flatten()),
    );
}

impl Track {
    /// Returns a track along points with untuned gates for a body of a radius that follows a path.
    fn new(points: Vec<Point>, radius: f64, path: &Path) -> Self {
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
    fn places(&self) -> impl Iterator<Item = Point> {
        self.points.windows(2).flat_map(|ends| {
            let way = ends[1] - ends[0];
            let count = (way.length() / (self.radius / 2.0).max(1.0))
                .ceil()
                .max(1.0);
            (0..=count as usize).map(move |step| ends[0] + way * (step as f64 / count))
        })
    }

    /// Tells whether the body touches some things at a place.
    fn meets(&self, things: &Obstacles, place: Point) -> bool {
        things.touch(place, self.radius - ROUNDING)
    }

    /// Tells whether the body touches nothing solid on the track.
    fn is_clear(&self, walls: &Obstacles) -> bool {
        !self.places().any(|place| self.meets(walls, place))
    }

    /// Builds new gates that let each way take as long as it did between the points where they were before.
    fn keep_time(&mut self, old: &[Point]) {
        let ways = self.points.windows(2).zip(old.windows(2));
        let paces = ways.zip(&self.paces);
        let paces = paces.map(|((new, old), pace)| pace * length(new) / length(old).max(ROUNDING));
        self.paces = paces.collect();
        self.pads = gates(&self.points, self.radius, &self.paces, UNTUNED);
    }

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

    /// Returns the gates without enough room: those that are too close to the one before or after, and those that another
    /// way of the track comes so close to that the bot could touch them there.
    fn blocked(&self) -> Vec<usize> {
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

    /// Returns how far a place is beside the line along which the last gate that the bot touched sent it.
    fn off_path(&self, place: Point, last: usize) -> f64 {
        let along = direction(self.pads[last].speed);
        let from = place - self.points[last];
        (from - along * from.dot(along)).length()
    }
}

/// Tests for the tracks.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::solid::{Shape, Solid, Surface};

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
        Track::new(even_points(&path.points, spacing(20.0, speed)), 20.0, &path)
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
        let pace = track.paces[0];
        assert!((first.speed - Point::new(0.0, pace, 0.0)).length() < 1e-9);
        assert!((pace - 800.0 * length(&track.points) / 1600.0).abs() < 1e-6 && pace < 800.0);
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
        let path = Path {
            points: corners,
            speed,
        };
        Track::new(points, radius, &path)
    }

    /// A path with narrow corners, whose legs come close to each other there, needs gates only at its corners, and the bot
    /// goes round it with three late turns or more a second. Evenly spread gates are too close to each other there.
    #[test]
    fn narrow_corners_need_few_gates() {
        let mut corners = Vec::from_iter((0..8).map(|index: u32| {
            let height = if index.is_multiple_of(2) { 0.0 } else { 350.0 };
            Point::new(500.0, 60.0 * f64::from(index), height)
        }));
        corners.push(Point::new(500.0, 480.0, 500.0));
        corners.push(Point::new(500.0, -60.0, 500.0));
        let rounded = corners.iter().flat_map(|corner| {
            let side = Point::new(0.0, if corner.z < 500.0 { 6.0 } else { 0.0 }, 0.0);
            [*corner - side, *corner + side]
        });
        let path = Path {
            points: rounded.collect(),
            speed: 272.0,
        };
        let mut track = bent(&path, 8.0).expect("the gates have room");
        assert_eq!(track.pads.len(), corners.len());
        assert!(
            (STRAIGHT..BESIDE).contains(&track.beside),
            "{}",
            track.beside
        );
        assert!(track.tune(Some(45.0)));
        assert!(!along(corners, 8.0, 272.0).keeps_apart());
    }

    /// A path that comes back along the same corners gets its whole way back in one layer, and stays on its track.
    #[test]
    fn ways_back_along_corners_get_one_layer() {
        let corner = |index: usize| {
            let height = if index.is_multiple_of(2) { 0.0 } else { 350.0 };
            Point::new(900.0, 60.0 * index as f64, height)
        };
        let path = Path {
            points: (0..8).chain((1..7).rev()).map(corner).collect(),
            speed: 272.0,
        };
        let mut tracks = [bent(&path, 8.0).expect("the path bends")];
        assert!(!tracks[0].blocked().is_empty());
        let walls = Obstacles::default();
        let deeper = layer(&mut tracks, Point::default(), &[], &walls, true);
        assert_eq!(deeper, Some(vec![reach(8.0) + ALLOWED]));
        let nearer = tracks[0].paces.iter().filter(|pace| **pace > 280.0);
        assert!(nearer.count() >= 5, "{:?}", tracks[0].paces);
        assert!(tracks[0].blocked().is_empty());
        assert!(tracks[0].tune(Some(45.0)));
    }

    /// A bot goes to and fro between two gates, although it has fewer of them than the check looks at.
    #[test]
    fn two_gates_send_bots_back() {
        let path = Path {
            points: vec![Point::default(), Point::new(0.0, 300.0, 0.0)],
            speed: 400.0,
        };
        let track = bent(&path, 20.0).expect("the gates have room");
        assert_eq!(track.pads.len(), 2);
        assert!(track.holds(None));
    }

    /// Returns a track that runs back over itself, 30 m away.
    fn way_and_back() -> Track {
        let corners = vec![
            Point::new(3000.0, 0.0, 0.0),
            Point::new(3000.0, 1600.0, 0.0),
            Point::new(3000.0, 1600.0, 5.0),
            Point::new(3000.0, 0.0, 5.0),
        ];
        along(corners, 20.0, 400.0)
    }

    /// Returns a wall across the way of the player's view at a distance.
    fn wall(distance: f64) -> Solid {
        Solid {
            shape: Shape::Box,
            position: Point::new(distance, 0.0, 0.0),
            rotation: Rotation::default(),
            size: Point::new(20.0, 8000.0, 8000.0),
            surface: Surface::Wall,
        }
    }

    /// A wall right behind a path moves its layers towards the player, and one on both sides leaves none.
    #[test]
    fn walls_move_layers_to_the_player() {
        let track = way_and_back();
        let mut tracks = [track.clone()];
        let behind = wall(3040.0);
        let walls = Obstacles::new([&behind]);
        let deeper = layer(&mut tracks, Point::default(), &[], &walls, false).expect("one is free");
        assert!(deeper[0] <= -reach(20.0), "{deeper:?}");
        assert!(tracks[0].keeps_apart());
        assert!(tracks[0].points.iter().all(|point| point.x < 3000.1));
        let walls = Obstacles::new([&behind, &wall(2960.0)]);
        assert_eq!(
            layer(&mut [track], Point::default(), &[], &walls, false),
            None
        );
    }

    /// A path that runs back over itself gets a layer farther away from the player for its way back, and
    /// then keeps apart from itself.
    #[test]
    fn ways_back_get_layers() {
        let track = way_and_back();
        let mut tracks = [track];
        assert!(!tracks[0].keeps_apart());
        let walls = Obstacles::default();
        let deeper = layer(&mut tracks, Point::default(), &[], &walls, false).expect("one is free");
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
