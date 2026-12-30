//! Lets bots follow their paths along tracks of launch pads (docs/porting-followup.md, C-052).
//!
//! A launch pad replaces the whole speed of a body that begins to touch it. A bot that floats and has no
//! movement of its own keeps that speed until the next pad. So pads along a path, each turned like the
//! way where it lies and with the speed of the path, let the bot follow the path smoothly as one bot
//! with one spawn. A step by step check makes sure that it stays on the track.

use crate::AIMBEAST;
use crate::common::bodies::player_eyes;
use crate::common::pads::TrackPad;
use crate::common::steering::Steering;
use crate::path::gates::{reach, spacing};
use crate::path::layers::layer;
use crate::path::track::{Track, are_apart, are_pairs_apart};
use crate::path::ways::{bent, blunt, closed, even_points};
use contracts::report::Report;
use contracts::scenario::map::{Area, Effect, Launch, Path, Zone};
use contracts::scenario::profiles::{Bot, Movement, Range};
use contracts::scenario::{Scenario, Sourced};
use geometry::solid::Surface;
use geometry::space::{Point, off_line};
use physics::obstacles::Obstacles;
use simulation::zones::Fate;

/// Reason for the turns at the pads.
const LATE: &str = "the bot turns where it touches a launch pad, at most a frame late";

/// Reason for the corners of the path.
const SHARP: &str = "it takes corners as sharp as the points of its path";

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

/// Returns the scenario in which every bot that follows a path does so along a track of launch pads,
/// and the pads, if all paths can have one. Reports each path then.
pub(crate) fn lay(scenario: &Scenario, report: &mut Report) -> Option<(Scenario, Vec<TrackPad>)> {
    let map = &scenario.geometry.as_ref()?.value;
    let paths = Vec::from_iter(
        map.spawn_groups
            .iter()
            .enumerate()
            .filter_map(|(index, group)| Some((index, group.path.as_ref()?))),
    );
    let eyes = player_eyes(scenario)?;
    let ways = Vec::from_iter(paths.iter().map(|(index, path)| (*index, &path.value)));
    let is_gone = |(index, path): &(usize, &Path)| {
        body(scenario, *index, path).is_some_and(|radius| is_gone(path, radius))
    };
    if ways.is_empty() || !ways.iter().all(is_gone) {
        return None;
    }
    let walls = Obstacles::of(map);
    let is_followed = |found: &(Vec<Track>, Vec<f64>)| {
        let (new, _) = rebuild(scenario, &ways, &found.0);
        are_followed(new, &ways, &found.0)
    };
    let (tracks, deeper) = at_bends(scenario, &ways, eyes, &walls)
        .filter(is_followed)
        .or_else(|| in_layers(scenario, &ways, eyes, &walls).filter(is_followed))?;
    let (new, is_open) = rebuild(scenario, &ways, &tracks);
    for (((_, path), track), deeper) in paths.iter().zip(&tracks).zip(deeper) {
        report_track(path, track, deeper, is_open, report);
    }
    Some((
        new,
        tracks.into_iter().flat_map(|track| track.pads).collect(),
    ))
}

/// Tells whether a bot of a radius stays on its path once it goes round, if somebody has played it. Walls can keep it from that, and then only its trip is right.
/// It turns a little earlier or later in each round.
fn is_gone(path: &Path, radius: f64) -> bool {
    let way = closed(path.points.clone());
    let places = path
        .trip
        .iter()
        .flat_map(|trip| trip.places.iter().skip(trip.places.len() / 2));
    let mut away = places.map(|place| {
        let ways = way
            .windows(2)
            .map(|ends| off_line(*place, ends[0], ends[1]));
        ways.fold(f64::INFINITY, f64::min)
    });
    let loose = path.trip.as_ref().map_or(0.0, |trip| trip.loose);
    away.all(|away| away <= radius + path.speed * loose)
}

/// Returns the scenario with bots that follow their tracks, and whether scenery had to make room.
fn rebuild(scenario: &Scenario, paths: &[(usize, &Path)], tracks: &[Track]) -> (Scenario, bool) {
    let mut new = scenario.clone();
    let is_open = clear_way(&mut new, tracks);
    for ((index, _), track) in paths.iter().zip(tracks) {
        follow(&mut new, *index, track);
    }
    (new, is_open)
}

/// Plays the scenario with the pads of all tracks in its map, and tells whether each bot gets from pad to pad in their
/// order and never leaves its track.
fn are_followed(mut scenario: Scenario, paths: &[(usize, &Path)], tracks: &[Track]) -> bool {
    let Some(map) = scenario.geometry.as_mut().map(|map| &mut map.value) else {
        return false;
    };
    let walls = Obstacles::of(map);
    let mut first = map.zones.len();
    let pads = tracks.iter().flat_map(|track| &track.pads);
    map.zones.extend(pads.map(zone));
    paths.iter().zip(tracks).all(|((index, _), track)| {
        let names = &map.spawn_groups[*index].bots;
        let own = first..first + track.pads.len();
        first = own.end;
        let kinds = scenario.bots.value.kinds.iter();
        let mut bots = kinds
            .filter(|kind| names.contains(&kind.name))
            .filter_map(|kind| Some((&kind.name, &kind.profile.as_ref()?.value)));
        bots.all(|(name, bot)| {
            let fate = Fate::of_bot(name, &gliding(bot), map, &walls);
            fate.is_some_and(|fate| track.is_kept(&fate, own.clone()))
        })
    })
}

/// Returns a bot of a track the way Aimbeast moves it: nothing slows it down between two pads.
fn gliding(bot: &Bot) -> Bot {
    let mut bot = bot.clone();
    let movement = Steering::of_bot(&bot, 1.0).applied(&bot.character.movement);
    bot.character.movement = Movement {
        flight: None,
        ..movement
    };
    bot
}

/// Returns what a launch pad does in the map.
fn zone(pad: &TrackPad) -> Zone {
    let speed = pad.speed.length();
    Zone {
        position: pad.middle,
        rotation: pad.rotation,
        size: pad.size,
        effect: Effect::Launch(Launch {
            way: pad.speed.unit(),
            speed: Range::new(speed, speed),
        }),
    }
}

/// Returns tracks with gates only where the paths of spawn groups bend, in layers seen from the eyes of the player if
/// they need any, and how much deeper each one gets, if the bots stay on them.
fn at_bends(
    scenario: &Scenario,
    paths: &[(usize, &Path)],
    eyes: Point,
    walls: &Obstacles,
) -> Option<(Vec<Track>, Vec<f64>)> {
    let tracks = paths
        .iter()
        .map(|(index, path)| bent(path, body(scenario, *index, path)?));
    let mut tracks = tracks.collect::<Option<Vec<_>>>()?;
    let have_room = |tracks: &[Track]| {
        tracks.iter().all(|track| track.blocked().is_empty()) && are_pairs_apart(tracks)
    };
    let is_open = have_room(&tracks) && tracks.iter().all(|track| track.is_clear(walls));
    let deeper = if is_open {
        vec![0.0; tracks.len()]
    } else {
        let others = obstacles(scenario);
        layer(&mut tracks, eyes, &others, walls, true)?
    };
    let is_clear = have_room(&tracks) && others_stay_away(scenario, &tracks);
    (is_clear && are_held(scenario, &mut tracks)).then_some((tracks, deeper))
}

/// Returns tracks with gates spread evenly along the paths of spawn groups, in layers seen from the eyes of the player,
/// and how much deeper each one gets, if the bots stay on them.
fn in_layers(
    scenario: &Scenario,
    paths: &[(usize, &Path)],
    eyes: Point,
    walls: &Obstacles,
) -> Option<(Vec<Track>, Vec<f64>)> {
    let tracks = paths.iter().map(|(index, path)| {
        let radius = body(scenario, *index, path)?;
        let spaced = spacing(radius, path.speed);
        let points = blunt(even_points(&path.points, spaced), spaced);
        Some(Track::new(points, radius, path))
    });
    let mut tracks = tracks.collect::<Option<Vec<_>>>()?;
    let deeper = layer(&mut tracks, eyes, &obstacles(scenario), walls, false)?;
    let is_clear = are_apart(&tracks) && others_stay_away(scenario, &tracks);
    (is_clear && are_held(scenario, &mut tracks)).then_some((tracks, deeper))
}

/// Tells whether the bots stay on tracks that do not need too many pads, and tunes their gates.
fn are_held(scenario: &Scenario, tracks: &mut [Track]) -> bool {
    let run = run_time(scenario);
    let pads = tracks.iter().map(|track| track.pads.len()).sum::<usize>();
    pads <= AIMBEAST.path_write.most_pads && tracks.iter_mut().all(|track| track.tune(run))
}

/// Leaves out the scenery that tracks lead through, because it becomes solid. Tells whether there was any.
fn clear_way(scenario: &mut Scenario, tracks: &[Track]) -> bool {
    let Some(map) = scenario.geometry.as_mut().map(|map| &mut map.value) else {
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

/// Returns the places where other bots appear, each with how far from it a track has to stay: their
/// radius and the size of the place.
fn obstacles(scenario: &Scenario) -> Vec<(Point, f64)> {
    let Some(map) = scenario.geometry.as_ref().map(|map| &map.value) else {
        return Vec::new();
    };
    let others = map.spawn_groups.iter().filter(|group| group.path.is_none());
    let found = others.flat_map(|group| {
        let kinds = scenario.bots.value.kinds.iter();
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

/// Returns the time of a run in seconds of the game, if a run ends.
fn run_time(scenario: &Scenario) -> Option<f64> {
    (!scenario.infinite_time.value).then_some(scenario.time_limit.value * scenario.time_scale.value)
}

/// Returns the radius of the largest bot of a spawn group, if it can follow a track along a path.
pub(crate) fn body(scenario: &Scenario, index: usize, path: &Path) -> Option<f64> {
    let group = &scenario.geometry.as_ref()?.value.spawn_groups[index];
    let kinds = scenario.bots.value.kinds.iter();
    let radius = kinds
        .filter(|kind| group.bots.contains(&kind.name))
        .filter_map(|kind| kind.profile.as_ref())
        .map(|bot| bot.value.character.hitbox.radius)
        .fold(None, |most: Option<f64>, radius| {
            Some(most.map_or(radius, |most| most.max(radius)))
        })?;
    (path.speed > 0.0 && path.points.len() > 1).then_some(radius)
}

/// Tells whether every other bot stands still and appears away from all tracks: farther from each gate
/// than the layers keep it, and, if two bots can be there at once, farther from each way than the bodies
/// reach.
fn others_stay_away(scenario: &Scenario, tracks: &[Track]) -> bool {
    let Some(map) = scenario.geometry.as_ref().map(|map| &map.value) else {
        return false;
    };
    let others = map.spawn_groups.iter().filter(|group| group.path.is_none());
    let kinds = scenario.bots.value.kinds.iter();
    let mut bots = kinds.filter(|kind| others.clone().any(|group| group.bots.contains(&kind.name)));
    let still = bots.all(|kind| {
        kind.profile
            .as_ref()
            .is_none_or(|bot| stands_still(&bot.value))
    });
    let away = obstacles(scenario).iter().all(|&(place, radius)| {
        tracks.iter().all(|track| {
            let mut gates = track.points.iter();
            let gates_away =
                gates.all(|point| (*point - place).length() > reach(track.radius) / 2.0 + radius);
            let alone = scenario.bots.value.count <= 1;
            gates_away && (alone || track.distance(place) > track.radius + radius)
        })
    });
    still && away
}

/// Tells whether a bot never moves by itself.
fn stands_still(bot: &Bot) -> bool {
    bot.patterns.is_empty() && bot.boost.is_none() && bot.dash.is_none() && bot.approach.is_none()
}

/// Lets the bots of a spawn group follow its track: they float, have no movement of their own, and
/// appear just past its first point.
fn follow(scenario: &mut Scenario, index: usize, track: &Track) {
    let Some(map) = scenario.geometry.as_mut().map(|map| &mut map.value) else {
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
    let kinds = scenario
        .bots
        .value
        .kinds
        .iter_mut()
        .filter(|kind| names.contains(&kind.name));
    for bot in kinds.filter_map(|kind| kind.profile.as_mut()) {
        let movement = &mut bot.value.character.movement;
        (movement.gravity, movement.air_friction) = (0.0, 0.0);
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
    if track.beside > AIMBEAST.path_ways.straight {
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
