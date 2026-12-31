//! What a player notices in a conversion, and which of it is fine. Nothing is fine because the
//! report mentions it. Every reason here has its own check and its own limit.

use geometry::maths::Maths;
use std::collections::BTreeSet;

use super::aimbeast;
use super::flights::{Flight, Way};
use super::space::{Vector, add, directions, length, sub, times};
use super::world::{Dash, Heading, Person, Place, Projectile, Rest, Solid, Target, World};

/// Something in which a conversion differs from its source.
#[derive(Debug)]
pub struct Finding {
    /// What differs, with the same words in every scenario.
    pub name: &'static str,
    /// Why that is fine, or none if it is a mistake.
    pub reason: Option<&'static str>,
    /// What differs here.
    pub detail: String,
}

impl Finding {
    /// Describes a mistake.
    fn wrong(name: &'static str, detail: String) -> Self {
        Self {
            name,
            reason: None,
            detail,
        }
    }
}

/// Largest distance in centimetres between things that are at the same place.
pub(super) const SAME_PLACE: f64 = 5.0;

/// Largest angle in degrees between the same directions.
const SAME_ANGLE: f64 = 1.0;

/// How much farther in centimetres a player may fall than in the source.
const FALL: f64 = 20.0;

/// Number of directions in which the player looks.
const RAYS: usize = 600;

/// Share of the distance to something seen that is too little to notice.
const NEAR_SHARE: f64 = 0.1;

/// Distance in centimetres that is too little to notice.
const NEAR: f64 = 30.0;

/// Share of the directions in which another sight is too little to notice, because round things
/// have flat sides here and edges are never the same.
const SAME_VIEW: f64 = 0.01;

/// Room in centimetres that a target needs behind its middle.
const TARGET: f64 = 60.0;

/// Largest share by which numbers that mean the same may differ.
const SAME_NUMBER: f64 = 0.02;

/// Largest share by which the mean time between two dashes may differ, which is a random one.
const SAME_PAUSE: f64 = 0.1;

/// Largest share by which the number of random jumps and their mean speed may differ.
const SAME_JUMPS: f64 = 0.1;

/// Largest difference in the share of its time that a bot is on the floor.
const SAME_SHARE: f64 = 0.1;

/// Name of the difference in what a player sees.
pub const VIEW: &str = "the player sees something else";

/// Name of the difference that only comes from blocks without collision.
pub const DECORATION: &str = "blocks that stop nothing are gone";

/// Name of the difference in what stops shots.
pub const LINES: &str = "something new stops shots at a target";

/// Name of the difference in the height of the eyes.
pub const EYES: &str = "the eyes are at another height";

/// Name of the difference in where the player starts.
pub const STARTS: &str = "the player starts elsewhere";

/// Name of the difference in how far the player falls.
pub const FALLS: &str = "the player falls at the start";

/// Name of the difference in the targets.
pub const TARGETS: &str = "a target is gone";

/// Name of the difference in where the targets appear.
pub const PLACES: &str = "a target appears elsewhere";

/// Name of the difference in the bullets.
pub const BULLETS: &str = "bullets do not come back";

/// Name of the opposite difference in the bullets.
pub const MORE: &str = "more bullets come back";

/// Name of the finding that a bot gives points in only one of the games.
pub const POINTS: &str = "another target gives points";

/// Name of the difference in how shots fly.
pub const FLIGHT: &str = "shots fly in another way";

/// Name of the finding that there are more or fewer targets at once.
pub const TARGET_COUNT: &str = "another number of targets";

/// Name of the difference in what an explosion does to others than the bot that was hit.
pub const BLAST: &str = "explosions hurt others in another way";

/// Name of the difference in how hard a hit of a projectile pushes.
pub const PUSH: &str = "a hit pushes a bot in another way";

/// Reason for a bot that does not fly at the player.
const GROWS: &str = "an Aimbeast bot cannot fly at the eyes, so it grows like one that does";

/// Name of the difference in the dashes of a bot.
pub const DASH: &str = "a bot dashes in another way";

/// Name of the difference in how a bot that pushes itself up leaves the floor.
pub const CLIMB: &str = "a bot that pushes itself up leaves the floor in another way";

/// Reason for a bot with a jetpack that only differs because those of the games do.
const PLAIN_JETPACK: &str = "a jetpack of Aimbeast has endless fuel, starts without a jump and cuts \
                             off faster pushes, which have no pause";

/// Reason for a map without anything, where a player of Aimbeast would fall.
const NEW_FLOOR: &str = "a map without blocks gets a floor";

/// Lists everything that a player notices in a conversion.
pub fn judge(before: &World, after: &World) -> Vec<Finding> {
    let mut found = Vec::new();
    if before.unknown_shapes.is_empty() && after.unknown_shapes.is_empty() {
        for start in &after.starts {
            found.extend(judge_start(before, after, start));
        }
        if after.starts.is_empty() && !before.starts.is_empty() {
            found.push(Finding::wrong("the player has no start", String::new()));
        }
    }
    found.extend(judge_targets(before, after));
    if before.unknown_points.is_empty() && after.unknown_points.is_empty() {
        found.extend(judge_points(before, after));
    }
    found.extend(judge_bullets(before, after));
    found.extend(judge_projectile(before, after));
    found
}

/// Compares a start with the nearest one of the source, and what is seen from it.
fn judge_start(before: &World, after: &World, start: &Person) -> Vec<Finding> {
    let gap = |one: &Person| {
        let [x, y, _] = sub(one.middle, start.middle);
        x.hypotenuse(y)
    };
    let mut starts: Vec<_> = before.starts.iter().collect();
    starts.sort_by(|one, other| gap(one).total_cmp(&gap(other)));
    let Some(source) = starts.first() else {
        return Vec::new();
    };
    let mut found = Vec::new();
    if gap(source) > SAME_PLACE {
        let detail = format!("{:.0} cm away", gap(source));
        found.push(Finding::wrong(STARTS, detail));
    }
    let turn = (source.yaw - start.yaw + 540.0).rem_euclid(360.0) - 180.0;
    if turn.abs() > SAME_ANGLE {
        let detail = format!("by {turn:.0} degrees");
        found.push(Finding::wrong("the player looks elsewhere", detail));
    }
    let rests = [before.rest(source), after.rest(start)];
    let falls = rests.map(|rest| rest.fall.max(0.0));
    if falls[1] > falls[0] + FALL {
        let detail = format!("{:.0} cm instead of {:.0}", falls[1], falls[0]);
        found.push(Finding::wrong(FALLS, detail));
    }
    found.extend(judge_eyes(before, after, source, rests));
    found.extend(judge_view(before, after, rests[1].eyes));
    found.extend(judge_lines(before, after, rests[1].eyes));
    found
}

/// Returns the length of the way to each place of the targets after the conversion, its direction,
/// and whether a shot gets there in the source.
fn lines<'a>(
    before: &'a World,
    after: &'a World,
    eyes: Vector,
) -> impl Iterator<Item = (f64, Vector, bool)> + 'a {
    let targets = after.targets.iter().filter(|it| !it.is_helper);
    let ways = targets.flat_map(move |it| it.places.iter().map(move |it| sub(it.middle, eyes)));
    ways.map(move |way| {
        let far = length(way);
        let direction = times(way, 1.0 / far.max(SAME_PLACE));
        let hit = before.first(eyes, direction, |solid| solid.stops_shots);
        let is_free = hit.is_none_or(|(way, _)| way >= far - SAME_PLACE);
        (far, direction, is_free)
    })
}

/// Finds a target that shots reach in the source, but not after the conversion.
fn judge_lines(before: &World, after: &World, eyes: Vector) -> Option<Finding> {
    let mut lines = lines(before, after, eyes).filter(|(_, _, is_free)| *is_free);
    lines.find_map(|(far, direction, _)| {
        let (way, solid) = after.first(eyes, direction, |solid| solid.stops_shots)?;
        let detail = format!("{} at {way:.0} of {far:.0} cm", solid.name);
        (way < far - SAME_PLACE).then(|| Finding::wrong(LINES, detail))
    })
}

/// Compares the height of the eyes once the player no longer falls.
fn judge_eyes(before: &World, after: &World, source: &Person, rests: [Rest; 2]) -> Option<Finding> {
    let [old, new] = rests;
    let higher = new.eyes[2] - old.eyes[2];
    (higher.abs() > SAME_PLACE).then(|| Finding {
        name: EYES,
        reason: eye_reason([before, after], source, rests, higher),
        detail: format!("{higher:.0} cm higher"),
    })
}

/// Returns why the eyes have to be at another height. Every player of Aimbeast has the same body,
/// which is the only reason. So if the player does not walk, the difference is never larger than
/// this body.
fn eye_reason(
    [before, after]: [&World; 2],
    source: &Person,
    [old, new]: [Rest; 2],
    higher: f64,
) -> Option<&'static str> {
    let is_aimbeast = (new.eyes[2] - new.feet - aimbeast::HALF - aimbeast::EYES).abs() < 1.0;
    let same = |one: f64, other: f64| (one - other).abs() <= SAME_PLACE;
    if !is_aimbeast {
        return None;
    }
    if source.moves && !source.floats && old.feet.is_finite() {
        return same(old.feet, new.feet).then_some("who can walk keeps the feet on the ground");
    }
    if higher.abs() > 2.0 * aimbeast::HALF {
        return None;
    }
    if before.solids.is_empty() {
        return Some(NEW_FLOOR);
    }
    if !old.feet.is_finite() {
        return Some("who falls for ever stands at the start in Aimbeast");
    }
    let grounds = [old.eyes, source.middle].map(|point| before.ground(point));
    if higher > 0.0
        && grounds
            .iter()
            .flatten()
            .any(|ground| same(*ground, new.feet))
    {
        return Some("the body of 170 cm already stands on the ground");
    }
    let top = new.feet + 2.0 * aimbeast::HALF;
    let is_below = after
        .ceiling(new.eyes)
        .is_some_and(|ceiling| same(ceiling, top));
    (higher < 0.0 && is_below).then_some("the body of 170 cm already touches the ceiling")
}

/// Tells whether a block is only there to be seen.
fn is_decoration(solid: &Solid) -> bool {
    solid.is_seen && !solid.stops_bodies && !solid.stops_shots
}

/// Finds the blocks that are only there to be seen, and that would stop shots at a target of the
/// conversion if they were solid. Every block that is seen in Aimbeast is solid. If shots reach no
/// target at the start, the targets come into sight later, so any line counts then.
fn blocks_in_the_way(before: &World, after: &World, eyes: Vector) -> BTreeSet<usize> {
    let mut lines: Vec<_> = lines(before, after, eyes).collect();
    if lines.iter().any(|(_, _, is_free)| *is_free) {
        lines.retain(|(_, _, is_free)| *is_free);
    }
    let is_crossed = |solid: &&Solid| {
        lines.iter().any(|(far, direction, _)| {
            let way = solid.body.enter(eyes, *direction);
            way.is_some_and(|way| way < far + TARGET)
        })
    };
    let solids = before.solids.iter().filter(|solid| is_decoration(solid));
    solids.filter(is_crossed).map(|solid| solid.block).collect()
}

/// Compares what is seen from the same eyes.
fn judge_view(before: &World, after: &World, eyes: Vector) -> Option<Finding> {
    let (share, detail) = compare_views(before, after, eyes, |solid| solid.is_seen);
    if share <= SAME_VIEW {
        return None;
    }
    let in_the_way = blocks_in_the_way(before, after, eyes);
    let (rest, _) = compare_views(before, after, eyes, |solid| {
        solid.is_seen && !(is_decoration(solid) && in_the_way.contains(&solid.block))
    });
    let is_fine = rest <= SAME_VIEW;
    let reason = "they would stop shots at the targets";
    Some(Finding {
        name: if is_fine { DECORATION } else { VIEW },
        reason: if is_fine {
            Some(reason)
        } else {
            before.solids.is_empty().then_some(NEW_FLOOR)
        },
        detail,
    })
}

/// Returns the share of the directions in which something else is seen, and what that is.
fn compare_views(
    before: &World,
    after: &World,
    eyes: Vector,
    is_seen: impl Fn(&Solid) -> bool,
) -> (f64, String) {
    let views = directions(RAYS).into_iter().map(|direction| {
        let [old, new] = [before, after].map(|world| world.first(eyes, direction, &is_seen));
        match (old, new) {
            (None, None) => None,
            (Some((far, solid)), None) => Some(format!("no {} at {far:.0} cm", solid.name)),
            (None, Some((far, solid))) => Some(format!("a new {} at {far:.0} cm", solid.name)),
            (Some((far, solid)), Some((other, _))) => {
                let differs = (far - other).abs() > NEAR.max(NEAR_SHARE * far);
                differs.then(|| format!("{} at {far:.0} cm is at {other:.0} cm", solid.name))
            }
        }
    });
    let mut others: Vec<_> = views.flatten().collect();
    let share = others.len() as f64 / RAYS as f64;
    let middle = others.len() / 2;
    let example = others.drain(..).nth(middle).unwrap_or_default();
    (
        share,
        format!("{:.0} % of the view, {example}", share * 100.0),
    )
}

/// Returns the letters and digits of a name in lower case.
fn plain(name: &str) -> String {
    let letters = name.chars().filter(|letter| letter.is_alphanumeric());
    letters.flat_map(char::to_lowercase).collect()
}

/// Returns the name of a bot without a group of places or a slope at its end.
fn short(name: &str) -> &str {
    let ends = [" (group ", " (slope "].map(|end| name.find(end));
    let end = ends.into_iter().flatten().min();
    &name[..end.unwrap_or(name.len())]
}

/// Tells whether a bot came from one of the source. Its name may start with that of the scenario,
/// and end with a group of places or a slope.
fn is_from(found: &Target, source: &Target) -> bool {
    let names = [&found.name, short(&found.name)].map(plain);
    names
        .iter()
        .any(|name| name.ends_with(&plain(&source.name)))
}

/// Finds the bots that came from one of the source. If some names end with exactly its name, the
/// others are different bots, and so are those with longer names.
pub(super) fn find<'a>(world: &'a World, source: &Target) -> Vec<&'a Target> {
    let targets = world.targets.iter().filter(|it| is_from(it, source));
    let distance = |it: &Target| (!it.name.contains(&source.name), short(&it.name).len());
    let least = targets.clone().map(distance).min();
    targets.filter(|it| Some(distance(it)) == least).collect()
}

/// Compares who the targets are, how many there are, where they appear and what they survive.
fn judge_targets(before: &World, after: &World) -> Vec<Finding> {
    let led = after.targets.iter().find(|it| it.led.is_some());
    let mut found: Vec<_> = led
        .iter()
        .flat_map(|led| judge_led(before, after, led))
        .collect();
    for target in before.targets.iter().filter(|it| !it.is_helper) {
        let others = led.map_or_else(|| find(after, target), |led| vec![led]);
        if others.iter().all(|other| other.is_helper) {
            found.push(Finding::wrong(TARGETS, target.name.clone()));
        }
        for other in others {
            found.extend(judge_target(target, other));
            found.extend(judge_dashes(target, other, before));
            found.extend(judge_climb(target, other, before));
        }
    }
    let known: Vec<_> = before.targets.iter().filter(|it| !it.is_helper).collect();
    for other in after.targets.iter().filter(|it| !it.is_helper) {
        if !known.iter().any(|it| is_from(other, it)) {
            found.push(Finding::wrong("a bot is no target", other.name.clone()));
        }
    }
    if !is_same(before.count, after.count) {
        let detail = format!("{} instead of {}", after.count, before.count);
        found.push(Finding::wrong(TARGET_COUNT, detail));
    }
    found
}

/// Returns how far a place is away from the nearest of some others.
fn least_gap(places: &[Place], place: &Place) -> f64 {
    let gaps = || places.iter().map(|it| it.gap(place.middle));
    let near = gaps().find(|gap| *gap <= SAME_PLACE);
    near.unwrap_or_else(|| gaps().fold(f64::INFINITY, f64::min))
}

/// Compares the places of a ball that teleporters lead there. It stands for all balls of the source. One of another size has to be as much closer to the eyes of the player as it is smaller, so
/// that both look the same.
fn judge_led(before: &World, after: &World, led: &Target) -> Vec<Finding> {
    let (Some(old), Some(new)) = (before.starts.first(), after.starts.first()) else {
        return Vec::new();
    };
    let eyes = [before.rest(old).eyes, after.rest(new).eyes];
    let radius = led.led.as_ref().map_or(1.0, |it| it.radius);
    let gap = |target: &Target, place: &Place| {
        let way = times(sub(place.middle, eyes[1]), target.half / radius);
        let seen = add(eyes[0], way);
        let gaps = target.places.iter();
        let gaps = gaps.map(|own| own.gap(seen).hypotenuse(own.rise(seen)));
        gaps.fold(f64::INFINITY, f64::min)
    };
    let targets: Vec<_> = before.targets.iter().filter(|it| !it.is_helper).collect();
    let has_none = |target: &&&Target| !led.places.iter().any(|it| gap(target, it) <= SAME_PLACE);
    let gone = targets.iter().filter(has_none);
    let mut found: Vec<_> = gone
        .map(|target| Finding::wrong(TARGETS, target.name.clone()))
        .collect();
    let gaps = led.places.iter().map(|place| {
        let gaps = targets.iter().map(|target| gap(target, place));
        gaps.fold(f64::INFINITY, f64::min)
    });
    let farthest = gaps.fold(0.0, f64::max);
    if farthest > SAME_PLACE {
        let detail = format!("{} {farthest:.0} cm away", led.name);
        found.push(Finding::wrong(PLACES, detail));
    }
    found
}

/// Returns the places of a target to which those of another one have to be equal. In both games, the first movement of a bot puts it out of the walls in which it begins, but in Aimbeast
/// only if that movement is level (docs/porting-followup.md, C-063).
fn real_places<'a>(target: &'a Target, other: &Target) -> &'a [Place] {
    if other.walks || target.freed.is_empty() {
        &target.places
    } else {
        &target.freed
    }
}

/// Compares where a target appears and the hits that it survives.
fn judge_target(target: &Target, other: &Target) -> Vec<Finding> {
    let mut found = Vec::new();
    let places = real_places(target, other);
    let gaps = other.places.iter().map(|it| least_gap(places, it));
    let gap = gaps.fold(0.0, f64::max);
    if gap > SAME_PLACE && other.led.is_none() {
        let detail = format!("{} {gap:.0} cm away", target.name);
        found.push(Finding::wrong(PLACES, detail));
    }
    let same_hits = |hits: f64| {
        hits == target.hits || (target.hits - hits).abs() <= 1.0 + SAME_NUMBER * target.hits
    };
    if !same_hits(other.hits) {
        found.push(Finding {
            name: "another number of hits kills",
            reason: (same_hits(other.head_hits) && other.hits > target.hits)
                .then_some("hits on the body count for every bot of Aimbeast or for none"),
            detail: format!("{}: {} instead of {}", target.name, other.hits, target.hits),
        });
    }
    found
}

/// Compares the dashes of a bot. Those of KovaaKs can have several, and the fastest one over time
/// counts. If some lead ahead and others back, the distance to the player decides between them, so
/// none counts. One that Aimbeast draws a direction for leads along the movement. One that leads to the
/// player until the bot dies there may come from launch pads, or become a growth instead.
fn judge_dashes(target: &Target, other: &Target, before: &World) -> Option<Finding> {
    let leads = |heading| target.dashes.iter().any(|it| it.heading == heading);
    let is_both = leads(Heading::Ahead) && leads(Heading::Back);
    let pace = |dash: &&Dash| dash.way / dash.pause;
    let dashes = target.dashes.iter();
    let best = dashes.max_by(|one, other| pace(one).total_cmp(&pace(other)));
    let new = other.dashes.first();
    let reason = match (best, new) {
        (None, None) => return None,
        (Some(_), None) if is_both => Some("an Aimbeast bot cannot choose by the distance"),
        (Some(old), None) if old.heading == Heading::Ahead => {
            let distance = mean_distance(target, before);
            let thrown = other.thrown.zip(distance);
            if thrown.is_some_and(|(it, distance)| it.is_like(old, [distance, target.contact])) {
                return None;
            }
            let growth = other.growth.zip(distance);
            let is_same = growth.is_some_and(|(growth, distance)| {
                growth.looks_like(old, [distance, target.contact])
            });
            is_same.then_some(GROWS)
        }
        (Some(old), Some(new)) if !is_both && is_same_dash(old, new) => match target.dashes[..] {
            [_] => return None,
            _ => Some("an Aimbeast bot only has one way to dash"),
        },
        (Some(old), Some(new)) if old.heading == Heading::Other => {
            let heading = Heading::Moving;
            let is_same = is_same_dash(&Dash { heading, ..*old }, new);
            is_same.then_some("a KovaaKs bot cannot draw the direction of a dash")
        }
        _ => None,
    };
    Some(Finding {
        name: DASH,
        reason,
        detail: format!("{}: {new:?} instead of {:?}", target.name, target.dashes),
    })
}

/// Returns the middle between the shortest and the longest distance from the player to where a target
/// appears.
fn mean_distance(target: &Target, world: &World) -> Option<f64> {
    let starts = world.starts.iter();
    let places = |start: &Person| {
        target
            .places
            .iter()
            .map(|it| length(sub(it.middle, start.middle)))
            .collect::<Vec<_>>()
    };
    let mut distances: Vec<_> = starts.flat_map(places).collect();
    distances.sort_by(f64::total_cmp);
    Some((distances.first()? + distances.last()?) / 2.0)
}

/// Compares how a bot leaves the floor, if it pushes itself up in KovaaKs. One that others push, too,
/// is compared in another way (see [`super::play_pushed`]).
fn judge_climb(target: &Target, other: &Target, before: &World) -> Option<Finding> {
    let climber = target.climber.as_ref().filter(|it| it.pushes_itself)?;
    if before.stage(target).is_some() {
        return None;
    }
    let room = before.room(target);
    let old = climber.play(room);
    let new = other.climber.as_ref()?.play(room);
    let plain = climber.with_plain_jetpack().map(|it| it.play(room));
    let ways = [climber.way, other.climber.as_ref()?.way];
    let goes_there = is_same_way(ways);
    (!goes_there || !is_same_flight(old, new)).then(|| Finding {
        name: CLIMB,
        reason: plain
            .is_some_and(|plain| goes_there && is_as_near([plain, new], old))
            .then_some(PLAIN_JETPACK),
        detail: format!(
            "{}: {new} instead of {old}{}, along {:?}",
            target.name,
            plain.map_or(String::new(), |it| format!(", with a plain jetpack {it}")),
            ways
        ),
    })
}

/// Tells whether the pushes of two bots lead to the same side and equally fast, or only up.
fn is_same_way(ways: [Option<Way>; 2]) -> bool {
    match ways {
        [None, None] => true,
        [Some(old), Some(new)] => old.heading == new.heading && is_near(old.speed, new.speed),
        _ => false,
    }
}

/// Tells whether two numbers that depend on chance are about the same.
fn is_near(one: f64, other: f64) -> bool {
    (one - other).abs() <= SAME_JUMPS * one.max(other)
}

/// Tells whether two bots leave the floor in the same way.
fn is_same_flight(old: Flight, new: Flight) -> bool {
    is_near(old.starts, new.starts)
        && is_near(old.speed, new.speed)
        && (old.on_floor - new.on_floor).abs() <= SAME_SHARE
}

/// Tells whether a bot leaves the floor as with a plain jetpack, or more like the original one.
fn is_as_near([plain, new]: [Flight; 2], old: Flight) -> bool {
    let gaps = |it: Flight| {
        [
            it.starts - old.starts,
            it.speed - old.speed,
            it.height - old.height,
        ]
    };
    let is_closer = |(new, plain): (f64, f64)| new.abs() <= plain.abs();
    is_same_flight(plain, new) || gaps(new).into_iter().zip(gaps(plain)).all(is_closer)
}

/// Tells whether two dashes look the same.
fn is_same_dash(old: &Dash, new: &Dash) -> bool {
    let gap = (old.pause - new.pause).abs();
    old.heading == new.heading
        && is_same(old.way, new.way)
        && is_same(old.time, new.time)
        && gap <= SAME_PAUSE * old.pause.max(new.pause)
}

/// Tells whether two numbers mean the same.
fn is_same(one: f64, other: f64) -> bool {
    one == other || (one - other).abs() <= SAME_NUMBER * one.abs().max(other.abs())
}

/// Returns the points for a target, until it dies or for one hit.
fn points(target: &Target) -> f64 {
    if target.hits.is_finite() {
        target.hits * target.hit_points + target.kill_points
    } else {
        target.hit_points
    }
}

/// Compares the points. Both games may count in other units, but the targets must be worth the
/// same compared to each other.
fn judge_points(before: &World, after: &World) -> Vec<Finding> {
    let mut found = Vec::new();
    let mut unit = None;
    for target in before.targets.iter().filter(|it| !it.is_helper) {
        for other in find(after, target) {
            let [old, new] = [points(target), points(other)];
            let detail = format!("{}: {new} instead of {old}", target.name);
            if (old == 0.0) != (new == 0.0) {
                found.push(Finding::wrong(POINTS, detail));
            } else if old != 0.0 && !is_same(new / old, *unit.get_or_insert(new / old)) {
                found.push(Finding::wrong("a target is worth something else", detail));
            }
        }
    }
    if before.accuracy != after.accuracy {
        let detail = format!("power {} instead of {}", after.accuracy, before.accuracy);
        found.push(Finding::wrong("misses count in another way", detail));
    }
    found
}

/// Compares the bullets in a magazine, and those that come back.
fn judge_bullets(before: &World, after: &World) -> Vec<Finding> {
    let (Some(old), Some(new)) = (before.weapon, after.weapon) else {
        return Vec::new();
    };
    let mut found = Vec::new();
    if !is_same(old.shots, new.shots) {
        let detail = format!("{} instead of {}", new.shots, old.shots);
        found.push(Finding::wrong("another magazine", detail));
    }
    if old.shots.is_infinite() {
        return found;
    }
    let dies_at_once = before
        .targets
        .iter()
        .all(|it| it.is_helper || it.hits <= 1.0);
    let back = [old, new].map(|it| (it.back_after_hit + it.back_after_kill).min(it.shots));
    let detail = format!("{} instead of {} after a kill", back[1], back[0]);
    if !is_same(back[0], back[1]) {
        let is_rounded = back[1] == back[0].round();
        found.push(Finding {
            name: if back[1] < back[0] { BULLETS } else { MORE },
            reason: is_rounded.then_some("Aimbeast only puts back whole bullets"),
            detail,
        });
    }
    if !dies_at_once && !is_same(old.back_after_hit, new.back_after_hit) {
        let detail = format!(
            "{} instead of {} after a hit",
            new.back_after_hit, old.back_after_hit
        );
        found.push(Finding::wrong(BULLETS, detail));
    }
    found
}

/// Compares how projectiles fly, what their explosions do, and how hard they push.
fn judge_projectile(before: &World, after: &World) -> Vec<Finding> {
    let (Some(old), Some(new)) = (before.weapon, after.weapon) else {
        return Vec::new();
    };
    let [old, new] = [old, new].map(|weapon| weapon.projectile);
    let (Some(old), Some(new)) = (old, new) else {
        let is_same = old.is_none() && new.is_none();
        let detail = format!("{} instead of {}", describe(new), describe(old));
        return Vec::from_iter((!is_same).then(|| Finding::wrong(FLIGHT, detail)));
    };
    let flight = [
        ("radius", old.radius, new.radius),
        ("speed", old.speed, new.speed),
        ("gravity", old.gravity, new.gravity),
    ];
    let flight = flight.into_iter().filter(|it| !is_same(it.1, it.2));
    let flight = flight
        .map(|(what, old, new)| Finding::wrong(FLIGHT, format!("{what} {new} instead of {old}")));
    let mut found: Vec<_> = flight.collect();
    found.extend(judge_blast(old, new));
    found.extend(judge_pushes(before, after));
    found
}

/// Describes whether shots are projectiles.
fn describe(projectile: Option<Projectile>) -> &'static str {
    projectile.map_or("rays", |_| "projectiles")
}

/// Compares what the explosions of two projectiles do. In Aimbeast, a projectile that explodes at
/// walls also does when it hits a bot, so one without an explosion there has none at all.
fn judge_blast(old: Projectile, new: Projectile) -> Vec<Finding> {
    let detail = format!("within {} cm instead of {}", new.blast, old.blast);
    if !is_same(old.blast, new.blast) {
        return vec![Finding::wrong(BLAST, detail)];
    }
    let damage = old.blast_damage.iter().zip(new.blast_damage);
    let is_other = old.blast > 0.0 && damage.into_iter().any(|(old, new)| !is_same(*old, new));
    let is_whole = new.blast_damage == [1.0; 2];
    let differences = [
        (
            is_other,
            is_whole.then_some("Aimbeast does the whole damage at any distance"),
            "another damage",
        ),
        (
            old.only_at_walls != new.only_at_walls,
            old.only_at_walls
                .then_some("Aimbeast cannot have explosions only at walls"),
            "explosions at walls",
        ),
        (
            old.hurts_player != new.hurts_player,
            old.hurts_player
                .then_some("the explosions of an Aimbeast player only hurt bots"),
            "damage to the player",
        ),
    ];
    let differences = differences.into_iter().filter(|(differs, ..)| *differs);
    let differences = differences.map(|(_, reason, detail)| Finding {
        name: BLAST,
        reason,
        detail: detail.to_owned(),
    });
    differences.collect()
}

/// Compares how hard a hit of a projectile pushes each bot that survives it. In Aimbeast, the push
/// of the last hit also moves the next bot, which does not stop if it floats and cannot move by itself.
/// So no hit may push if there is such a bot.
fn judge_pushes(before: &World, after: &World) -> Vec<Finding> {
    let mut found = Vec::new();
    let any_hovers = before.targets.iter().any(|it| !it.is_helper && it.hovers);
    for target in before.targets.iter().filter(|it| !it.is_helper) {
        for other in find(after, target) {
            let pushes = target.push.iter().zip(other.push);
            let Some((old, new)) = pushes.into_iter().find(|(old, new)| !is_same(**old, *new))
            else {
                continue;
            };
            found.push(Finding {
                name: PUSH,
                reason: (any_hovers && other.push == [0.0; 2])
                    .then_some("Aimbeast would also push the next bot, which floats"),
                detail: format!("{}: {new} cm/s instead of {old}", target.name),
            });
        }
    }
    found
}
