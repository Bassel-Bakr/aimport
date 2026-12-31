//! Lets bots ride along their paths on invisible blocks (docs/porting-followup.md, C-051).
//!
//! Whoever stands on a block that moves goes along with it, and the timer of such a block keeps the time at every frame rate. So a bot without any movement of its own is where
//! that of the source is in a played run.

#[cfg(test)]
mod tests;

use crate::AIMBEAST;
use crate::common::blocks::{Block, INVISIBLE};
use crate::common::engine::pull;
use crate::common::rides::Ride;
use crate::path::ways::even_points;
use contracts::report::Report;
use contracts::scenario::Scenario;
use contracts::scenario::map::{Area, Map, Path, SpawnGroup, Trip};
use contracts::scenario::profiles::Bot;
use geometry::space::{Point, Rotation};
use physics::PHYSICS;
use physics::ground::Walker;
use physics::obstacles::{Capsule, Obstacles, Solids};

/// Reason for a block that goes round.
const ROUNDS: &str = "nothing leads a bot along a path in Aimbeast, so it stands on an invisible block that goes round and round";

/// Reason for corners, which the block takes at full speed.
const CORNERS: &str = "it keeps its speed in corners";

/// Reason for a bot that can die.
const KILLS: &str = "after a kill, the next bot waits at the start until the block comes by again";

/// Reason for a round that begins elsewhere.
const LOWEST: &str =
    "it begins at the lowest place of its path, where nothing is in its way when it comes back";

/// Reason for a path of a bot that is not alone.
const ALONE: &str = "AimPort can only lead a bot along a path in Aimbeast if it is the only bot";

/// Reason for a path on which nothing can carry a bot.
const BLOCKED: &str = "walls are in the way of what could lead the bot along its path";

/// Reason for the block.
const RIDES: &str = "nothing leads a bot along a path in Aimbeast, so it stands on an invisible block that moves as in one run of the source";

/// Builds the one that carries a bot along a trip among some walls, if it can. The game goes so many times as fast as the clock of the player.
fn along(trip: &Trip, bot: &Bot, walls: &Obstacles, scale: f64) -> Option<Ride> {
    let count = (trip.time() / trip.look).ceil() as usize;
    let steps = [0].into_iter().chain(2..=count);
    let places = steps.map(|step| trip.at(moment(trip, step)));
    let places = carried(places.collect::<Option<_>>()?, bot, walls)?;
    ride(&places, bot, [trip.look, scale])
}

/// Builds the one that carries a bot round and round along a closed path among the solids of a map, if it can. If the bot can die, the next one waits at the start until the block comes by.
fn around(
    points: &[Point],
    speed: f64,
    bot: &Bot,
    (map, can_die, scale): (&Map, bool, f64),
) -> Option<Ride> {
    let step = AIMBEAST.path_rides.step;
    let places = even_points(points, speed * step);
    let start = above(*places.first()?, bot, &Obstacles::of(map));
    let waits = can_die.then(|| below(start, bot));
    let mut map = map.clone();
    map.solids
        .extend(waits.as_ref().map(|it| INVISIBLE.solid(it)));
    let places = carried(places, bot, &Obstacles::of(&map))?;
    let ride = ride(&places, bot, [step, scale])?;
    Some(Ride {
        goes_round: true,
        waits,
        ..ride
    })
}

/// Returns the points of a closed path from its lowest one on. A bot always gets there from above and leaves upwards, so nothing that is below it there is in its way.
fn from_lowest(points: &[Point]) -> Vec<Point> {
    let heights = points.iter().map(|point| point.z).enumerate();
    let lowest = heights.min_by(|(_, one), (_, other)| one.total_cmp(other));
    let mut points = points.to_vec();
    points.rotate_left(lowest.map_or(0, |(index, _)| index));
    points
}

/// Returns the block on which a bot waits whose middle is at the start. It is so far down that the moving one comes first below the bot, and as wide as that, so that only the middle of the bot is above it.
fn below(start: Point, bot: &Bot) -> Block {
    let hitbox = &bot.character.hitbox;
    let [_, _, most] = PHYSICS.ground.heights;
    let down = hitbox.height / 2.0 + most + most / 2.0;
    let middle = start - Point::new(0.0, 0.0, down);
    INVISIBLE.fill(middle, Rotation::default(), Point::new(most, most, most))
}

/// Builds the one that is below a bot at some places, one after each step of a game that goes so many times as fast as the clock of the player.
fn ride(places: &[Point], bot: &Bot, [step, scale]: [f64; 2]) -> Option<Ride> {
    let mut blocks = places.iter().map(|place| under(*place, bot));
    Some(Ride {
        start: *places.first()?,
        first: blocks.next()?,
        places: blocks.collect(),
        begins: step,
        beat: step / 2.0,
        step,
        way: step - scale / AIMBEAST.path_rides.slowest,
        power: 1.0,
        goes_round: false,
        waits: None,
    })
}

/// Returns the places at which a bot is on its block that should be at some others, if no wall is in the way and none has to move by more than the radius of the bot for that. The game itself moves a bot that
/// appears in a wall out of that first, however far that is.
fn carried(wanted: Vec<Point>, bot: &Bot, walls: &Obstacles) -> Option<Vec<Point>> {
    let places = wanted.iter().map(|place| above(*place, bot, walls));
    let mut places: Vec<_> = places.collect();
    let start = places.first_mut()?;
    *start = *start + walls.free_step(&body(*start, bot), (&[], &[]), false)?;
    let old = places.clone();
    clear(&mut places, bot, walls);
    part(&mut places, bot, walls);
    let mut moved = old.iter().zip(&places).map(|(old, new)| *new - *old);
    let is_near = moved.all(|way| way.length() < bot.character.hitbox.radius);
    (is_near && is_carried(&places, bot, walls)).then_some(places)
}

/// Returns how many seconds after it has appeared the bot of a trip is where its block gets with a step. The steps count from the begin of the run.
fn moment(trip: &Trip, step: usize) -> f64 {
    (step as f64 * trip.look - trip.begin).max(0.0)
}

/// Returns where the middle of a bot is that would be somewhere: farther up if a floor is closer below it than a walker can float, because it would stand on that instead of its block.
fn above(middle: Point, bot: &Bot, walls: &Obstacles) -> Point {
    let [_, most] = PHYSICS.walking.above_floor;
    let stop = walls.first_stop(&body(middle, bot), Point::new(0.0, 0.0, -most));
    let gap = stop.map_or(1.0, |(part, _)| part);
    middle + Point::new(0.0, 0.0, most * (1.0 - gap))
}

/// Returns the body of a bot with its middle somewhere.
pub(super) fn body(middle: Point, bot: &Bot) -> Capsule {
    let hitbox = &bot.character.hitbox;
    Capsule::upright(middle, [hitbox.radius, hitbox.height / 2.0])
}

/// Moves the places between which a straight way cuts into something out of that, by as much as it cuts. The bot of the source slides around corners, but nothing slides on a block. The body reaches as
/// far down as a walker can float, because it would stand on a floor that is closer than its block.
fn clear(places: &mut [Point], bot: &Bot, walls: &Obstacles) {
    let [_, most] = PHYSICS.walking.above_floor;
    let [apart, _] = PHYSICS.ground.back;
    for index in 1..places.len() {
        for down in [0.0, most] {
            let [from, to] = [places[index - 1], places[index]];
            let low = body(from - Point::new(0.0, 0.0, down), bot);
            if let Some((part, out)) = walls.first_stop(&low, to - from) {
                let cut = (from - to).dot(out) * (1.0 - part);
                let step = out * (cut.max(0.0) + apart);
                places[index - 1] = from + step;
                places[index] = to + step;
            }
        }
    }
}

/// Moves places that are closer beside something than the engine keeps from everything out of that distance. Rounding would decide there in which frame a bot touches it, and each touch leaves it up to 1 cm behind its block for good.
fn part(places: &mut [Point], bot: &Bot, walls: &Obstacles) {
    let [apart, _] = PHYSICS.ground.back;
    for place in places {
        let own = body(*place, bot);
        let wider = Capsule {
            radius: own.radius + apart,
            ..own
        };
        let ways = walls.exits(wider);
        *place = ways.fold(*place, |place, way| place + way);
    }
}

/// Tells whether a bot still stands on its block at each place, and never on something else that is closer than a walker usually floats.
pub(super) fn is_carried(places: &[Point], bot: &Bot, walls: &Obstacles) -> bool {
    let [_, floats, _] = PHYSICS.ground.heights;
    let mut downs = [0.0, floats].into_iter();
    downs.all(|down| {
        let first = places[0] - Point::new(0.0, 0.0, down);
        keeps_up(body(first, bot), places, walls)
    })
}

/// Tells whether a body keeps up with what carries it along some places. It goes along as in the game, so it stays behind by what a wall takes from its way, and it falls once its middle is beside what
/// it stands on, which is as wide as the body.
fn keeps_up(body: Capsule, places: &[Point], walls: &Obstacles) -> bool {
    let start = body.middle;
    let mut walker = Walker::new(body);
    let (mut bumps, mut met, mut ways) = (Vec::new(), Vec::new(), Vec::new());
    places.windows(2).all(|ends| {
        let mut solids = Solids {
            obstacles: walls,
            others: &[],
            trunks: &[],
            is_solid: true,
            is_loose: false,
            bumps: &mut bumps,
            met: &mut met,
            ways: &mut ways,
            without: None,
        };
        walker.ride(&mut solids, ends[1] - ends[0]);
        let behind = ends[1] - places[0] - (walker.capsule.middle - start);
        behind.x.abs().max(behind.y.abs()) < walker.capsule.radius
    })
}

/// Returns the block below the feet of a bot whose middle is somewhere: a cube as wide as its body.
pub(super) fn under(middle: Point, bot: &Bot) -> Block {
    let hitbox = &bot.character.hitbox;
    let wide = 2.0 * hitbox.radius;
    let [_, floats, _] = PHYSICS.ground.heights;
    let down = hitbox.height / 2.0 + floats + hitbox.radius;
    let size = Point::new(wide, wide, wide);
    INVISIBLE.fill(
        middle - Point::new(0.0, 0.0, down),
        Rotation::default(),
        size,
    )
}

/// Returns the scenario in which every bot that follows a path rides along it, with the blocks for that, if all of them can. A block does not wait for a bot that can die in a run. Reports each path then.
pub(crate) fn lay(
    scenario: &Scenario,
    can_die: impl Fn(&Bot) -> bool,
    report: &mut Report,
) -> Option<(Scenario, Vec<Ride>)> {
    let map = &scenario.geometry.as_ref()?.value;
    let paths = map.spawn_groups.iter().enumerate();
    let paths = paths.filter_map(|(index, group)| Some((index, group.path.as_ref()?)));
    let mut new = scenario.clone();
    let walls = Obstacles::of(map);
    let rides = paths.map(|(index, path)| board(&mut new, index, (&path.value, &can_die), &walls));
    let rides: Vec<_> = rides.collect::<Option<_>>()?;
    if rides.is_empty() {
        return None;
    }
    for path in map.spawn_groups.iter().filter_map(|it| it.path.as_ref()) {
        let mut path = path.clone();
        path.caveats.clear();
        let count = path.value.trip.as_ref().map_or(0, |trip| trip.places.len());
        let target = format!("invisible block that moves along {count} places of a run");
        report.add_value(&path, Some(target), &[RIDES]);
    }
    Some((new, rides))
}

/// Returns the scenario in which its only bot rides round and round along its path, with the block for that, if it can, and reports the path.
pub(crate) fn go_round(
    scenario: &Scenario,
    can_die: impl Fn(&Bot) -> bool,
    report: &mut Report,
) -> Option<(Scenario, Vec<Ride>)> {
    let map = &scenario.geometry.as_ref()?.value;
    let groups = map.spawn_groups.iter().enumerate();
    let mut paths = groups.filter_map(|(index, group)| Some((index, group.path.as_ref()?)));
    let (index, path) = paths.next()?;
    let is_only = paths.next().is_none();
    let bots = &scenario.bots.value;
    let is_alone = is_only && bots.count == 1 && bots.kinds.len() == 1;
    let bot = bots.kinds.first()?.profile.as_ref()?;
    let can_die = can_die(&bot.value);
    let leads = path.value.speed > 0.0 && path.value.points.len() > 1;
    let place = (map, can_die, scenario.time_scale.value);
    let ride = |points: &[Point]| around(points, path.value.speed, &bot.value, place);
    let points = &path.value.points;
    let own = (is_alone && leads).then(|| ride(points)).flatten();
    let is_moved = own.is_none();
    let lowest = || {
        let has_way = is_alone && leads && can_die;
        has_way.then(|| ride(&from_lowest(points))).flatten()
    };
    let Some(ride) = own.or_else(lowest) else {
        let reason = if is_alone { BLOCKED } else { ALONE };
        for path in map.spawn_groups.iter().filter_map(|it| it.path.as_ref()) {
            report.add_value(path, None, &[reason]);
        }
        return None;
    };
    let target = format!(
        "invisible block that goes round along {} places",
        ride.places.len()
    );
    let reasons = [
        Some(ROUNDS),
        path.value.trip.is_none().then_some(CORNERS),
        can_die.then_some(KILLS),
        is_moved.then_some(LOWEST),
    ];
    let reasons: Vec<_> = reasons.into_iter().flatten().collect();
    report.add_value(path, Some(target), &reasons);
    let mut new = scenario.clone();
    let group = &mut new.geometry.as_mut()?.value.spawn_groups[index];
    let kind = new.bots.value.kinds.first_mut()?;
    seat(group, &mut kind.profile.as_mut()?.value, &ride);
    Some((new, vec![ride]))
}

/// Puts the bot of a spawn group on its block, if nobody can kill it.
fn board(
    scenario: &mut Scenario,
    index: usize,
    (path, can_die): (&Path, &impl Fn(&Bot) -> bool),
    walls: &Obstacles,
) -> Option<Ride> {
    let trip = path.trip.as_ref()?;
    let scale = scenario.time_scale.value;
    let group = &mut scenario.geometry.as_mut()?.value.spawn_groups[index];
    let names = group.bots.clone();
    let kinds = scenario.bots.value.kinds.iter_mut();
    let mut own = kinds.filter(|kind| names.contains(&kind.name));
    let (Some(kind), None) = (own.next(), own.next()) else {
        return None;
    };
    let bot = &mut kind.profile.as_mut()?.value;
    if can_die(bot) {
        return None;
    }
    let ride = along(trip, bot, walls, scale)?;
    seat(group, bot, &ride);
    Some(ride)
}

/// Lets the bot of a spawn group appear above its block, and stand there without any movement of its own.
pub(super) fn seat(group: &mut SpawnGroup, bot: &mut Bot, ride: &Ride) {
    let first = group.areas.first().copied().unwrap_or_default();
    group.areas = vec![Area {
        position: ride.start,
        size: Point::default(),
        spread: Point::default(),
        ..first
    }];
    group.path = None;
    bot.patterns.clear();
    let movement = &mut bot.character.movement;
    (movement.speed, movement.crouch_speed, movement.acceleration) = (0.0, 0.0, 0.0);
    (movement.flight, movement.gravity) = (None, pull());
}
