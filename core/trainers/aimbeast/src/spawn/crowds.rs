//! Decides at which points the bots of a new map appear.

#[cfg(test)]
mod tests;

use crate::AIMBEAST;
use crate::common::bodies::half_body;
use crate::common::room::Room;
use crate::spawn::points::Points;
use contracts::scenario::BotKind;
use contracts::scenario::map::{Area, Map, Spawn};
use contracts::scenario::profiles::Bot;
use geometry::space::Point;
use physics::obstacles::{Capsule, Obstacles};

/// Reason for places whose weights are too different for the number of points.
const UNFAIR: &str =
    "a place where bots hardly ever appear is left out, or places are a bit more or less likely";

/// Bots that share spawn points.
struct Crowd<'a> {
    /// Where they appear.
    areas: &'a [Area],
    /// Whether nothing pulls them down.
    floats: bool,
    /// Half the height of the tallest body that moves.
    half: f64,
    /// How far the middle with the head is above the middle of such a body at most.
    lift: f64,
    /// Radius of the widest body, if all of them only fly up and down.
    radius: Option<f64>,
    /// Whether one of these flies so far with each way that others have room at its point again.
    flies_away: bool,
}

impl Crowd<'_> {
    /// Returns how many points the areas need, with those that repeat because of different weights.
    fn need(&self) -> usize {
        let most = AIMBEAST.spawn_crowds.most_points;
        let grids = self.areas.iter().map(|area| grid(area, self.floats, most));
        let counts: Vec<usize> = grids.map(|grid| grid.iter().product()).collect();
        let points = counts.iter().sum();
        let weights: Vec<_> = self.areas.iter().map(|area| area.weight).collect();
        if weights.windows(2).all(|pair| pair[0] == pair[1]) {
            return points;
        }
        let repeated: usize = repeated(&counts, &weights, most).iter().sum();
        repeated.max(points)
    }
}

/// Divides the bots by what their spawn points must be like, and returns the
/// number of each kind's crowd. Bots for the same areas only share points if all
/// or none of them float.
fn crowds<'a>(kinds: &[&BotKind], default: &'a [Area], map: &'a Map) -> (Vec<Crowd<'a>>, Vec<i32>) {
    let mut keys: Vec<(usize, bool)> = Vec::new();
    let mut crowds: Vec<Crowd> = Vec::new();
    let mut numbers = Vec::new();
    for kind in kinds {
        let mut groups = map.spawn_groups.iter();
        let group = groups.position(|group| group.bots.contains(&kind.name));
        let group = group.unwrap_or_default();
        let character = kind.profile.as_ref().map(|bot| &bot.value.character);
        let floats = character.is_none_or(|character| character.movement.floats());
        let [half, lift] = character.map_or([0.0; 2], |character| {
            [half_body(&character.hitbox), character.hitbox.lift()]
        });
        let bot = kind.profile.as_ref().map(|bot| &bot.value);
        let radius = bot
            .filter(|bot| only_flies(bot))
            .map(|bot| bot.character.hitbox.radius);
        let flies_away = bot.is_some_and(flies_away);
        let known = keys.iter().position(|key| *key == (group, floats));
        let index = known.unwrap_or_else(|| {
            keys.push((group, floats));
            let areas = map.spawn_groups.get(group);
            crowds.push(Crowd {
                areas: areas.map_or(default, |group| group.areas.as_slice()),
                floats,
                half,
                lift,
                radius,
                flies_away,
            });
            crowds.len() - 1
        });
        crowds[index].half = crowds[index].half.max(half);
        crowds[index].lift = crowds[index].lift.max(lift);
        crowds[index].radius = crowds[index]
            .radius
            .zip(radius)
            .map(|(one, other)| one.max(other));
        crowds[index].flies_away |= flies_away;
        numbers.push(index as i32 + 1);
    }
    (crowds, numbers)
}

/// Tells whether a bot flies up and down, and moves in no other way.
fn only_flies(bot: &Bot) -> bool {
    let movement = &bot.character.movement;
    let mut patterns = bot.patterns.iter();
    movement.flight.is_some()
        && movement.speed == 0.0
        && patterns.any(|pattern| pattern.value.upward.is_some())
}

/// Tells whether each way up or down of a bot is longer than the radius that it keeps free around a point.
fn flies_away(bot: &Bot) -> bool {
    let Some(flight) = &bot.character.movement.flight else {
        return false;
    };
    let ways = bot.patterns.iter().filter_map(|it| it.value.upward);
    let mut lengths = ways.flat_map(|way| {
        [
            flight.up_speed * way.there.min,
            flight.down_speed * way.back.min,
        ]
    });
    lengths.all(|length| length > bot.free_radius)
}

/// Builds the spawn points of the bots, and returns the number of those that
/// each kind uses. Not everything in the new map stops them in the source.
pub(crate) fn place_bots(
    [map, source]: [&Map; 2],
    kinds: &[&BotKind],
    obstacles: &Obstacles,
    player: Spawn,
    reasons: &mut Vec<&'static str>,
) -> (Points, Vec<i32>) {
    if map.spawn_groups.is_empty() {
        reasons.push("the map has no spawn point for bots, so they appear in front of the player");
    }
    let default = [default_area(player)];
    let (crowds, numbers) = crowds(kinds, &default, map);
    let shares = shares(&crowds, most_points(map));
    let mut points = Points::default();
    let has_flyers = crowds.iter().any(|crowd| crowd.radius.is_some());
    let walls = has_flyers.then(|| Obstacles::of(source));
    for (number, (crowd, share)) in (1..).zip(crowds.iter().zip(shares)) {
        let mut found = spread(crowd.areas, crowd.floats, share, reasons);
        let step = crowd
            .areas
            .first()
            .map_or_else(Point::default, |area| area.step);
        points
            .places
            .extend(found.iter().map(|spawn| spawn.position - step));
        if !crowd.floats {
            for spawn in &mut found {
                raise(spawn, crowd, obstacles, reasons);
            }
        }
        if let Some((radius, walls)) = crowd.radius.zip(walls.as_ref()) {
            let size = [radius, crowd.half];
            found.iter_mut().for_each(|spawn| free(spawn, size, walls));
        }
        points.groups.extend(vec![number; found.len()]);
        points.halves.extend(vec![crowd.half; found.len()]);
        let stays = crowd.radius.filter(|_| crowd.flies_away);
        points.stays.extend(vec![stays; found.len()]);
        points.all.extend(found);
    }
    (points, numbers)
}

/// Returns a place in front of the player.
fn default_area(player: Spawn) -> Area {
    let [front, ..] = player.rotation.axes();
    Area {
        position: player.position + front * AIMBEAST.spawn_crowds.in_front,
        rotation: player.rotation,
        ..Area::default()
    }
}

/// Returns how many points each crowd may have if there are so many for all. Each of its areas has some at
/// least, unless that makes too many.
fn shares(crowds: &[Crowd], most: usize) -> Vec<usize> {
    let needs: Vec<_> = crowds.iter().map(Crowd::need).collect();
    let shares = share(&needs, most);
    let least = needs.iter().zip(crowds);
    let least =
        least.map(|(need, crowd)| (crowd.areas.len() * AIMBEAST.spawn_crowds.fewest).min(*need));
    let raised = shares
        .iter()
        .zip(least)
        .map(|(share, least)| least.max(*share));
    let raised: Vec<_> = raised.collect();
    if raised.iter().sum::<usize>() <= AIMBEAST.spawn_crowds.most_single {
        raised
    } else {
        shares
    }
}

/// Divides a number of points by what each group needs, so that small groups get
/// all of theirs.
fn share(needs: &[usize], most: usize) -> Vec<usize> {
    let mut order: Vec<_> = (0..needs.len()).collect();
    order.sort_by_key(|index| needs[*index]);
    let mut shares = vec![0; needs.len()];
    let mut left = most;
    for (done, index) in order.into_iter().enumerate() {
        let even = left / (needs.len() - done);
        shares[index] = needs[index].min(even.max(1));
        left = left.saturating_sub(shares[index]);
    }
    shares
}

/// Returns how many points stand for an area in each direction. Bots that do not
/// float only need one layer.
fn grid(area: &Area, floats: bool, most: usize) -> [usize; 3] {
    let mut size = area.size;
    if !floats {
        size.z = 0.0;
    }
    let mut distance = AIMBEAST.spawn_crowds.closest;
    loop {
        let counts = size
            .axes()
            .map(|length| (length / distance).ceil().max(1.0));
        if counts.iter().product::<f64>() <= most.max(1) as f64 {
            return counts.map(|count| count as usize);
        }
        distance *= AIMBEAST.spawn_crowds.wider;
    }
}

/// Returns how many spawn points for bots a map may have: more if all its places are single points, or if
/// they are so many that some would get none.
fn most_points(map: &Map) -> usize {
    let mut areas = map.spawn_groups.iter().flat_map(|group| &group.areas);
    let places = areas.clone().count();
    if areas.all(|area| area.size == Point::default()) {
        AIMBEAST.spawn_crowds.most_single
    } else {
        places.clamp(
            AIMBEAST.spawn_crowds.most_points,
            AIMBEAST.spawn_crowds.most_single,
        )
    }
}

/// Returns how many of at most `most` points each area gets if its own points repeat, so that bots appear in it as often as
/// its weight says. These are the fewest that do so exactly and repeat all points of an area equally often, or else come
/// closest to that.
fn repeated(counts: &[usize], weights: &[f64], most: usize) -> Vec<usize> {
    let least = counts.iter().copied().max().unwrap_or_default();
    let heaviest = weights.iter().copied().fold(0.0, f64::max);
    let parts = weights.iter().map(|weight| weight / heaviest);
    let parts: Vec<_> = parts
        .map(|part| if part.is_finite() { part } else { 1.0 })
        .collect();
    let shares = |total: usize| {
        let wanted = parts.iter().map(move |part| part * total as f64);
        wanted.map(|wanted| (wanted.round() as usize, wanted))
    };
    let uneven = |total: usize| {
        let areas = shares(total).zip(counts);
        let gaps = areas.map(|((own, wanted), count)| {
            let off = (own as f64 / wanted - 1.0).abs();
            let rest = (!own.is_multiple_of(*count)).then(|| *count as f64 / own as f64);
            off.max(rest.unwrap_or_default())
        });
        gaps.fold(0.0, f64::max)
    };
    let sum = |total: usize| shares(total).map(|(own, _)| own).sum::<usize>();
    let totals =
        (least..=most.max(least)).take_while(|total| *total == least || sum(*total) <= most);
    let total = totals.min_by(|one, other| uneven(*one).total_cmp(&uneven(*other)));
    let own = shares(total.unwrap_or(least)).map(|(own, _)| own);
    own.collect()
}

/// Tells whether areas with some numbers of points are as likely as their weights say, in the precision of the game.
fn is_fair(shares: &[usize], weights: &[f64]) -> bool {
    let points = shares.iter().sum::<usize>() as f64;
    let total: f64 = weights.iter().sum();
    let mut areas = shares.iter().zip(weights);
    total == 0.0
        || areas.all(|(own, weight)| (*own as f64 / points) as f32 == (weight / total) as f32)
}

/// Builds at most `most` points in some areas. Each area has as many of them as its weight says, because each point is equally
/// likely (docs/porting-followup.md, C-018).
pub(crate) fn spread(
    areas: &[Area],
    floats: bool,
    most: usize,
    reasons: &mut Vec<&'static str>,
) -> Vec<Spawn> {
    if areas.iter().any(|area| area.size != Point::default()) {
        let reason = "bots appear at the points of a grid, not anywhere in an area";
        add_once(reasons, reason);
    }
    let share = most / areas.len();
    let own = areas
        .iter()
        .map(|area| fill(area, grid(area, floats, share)));
    let own: Vec<_> = own.collect();
    let counts: Vec<_> = own.iter().map(Vec::len).collect();
    let weights: Vec<_> = areas.iter().map(|area| area.weight).collect();
    let shares = repeated(&counts, &weights, most);
    if !is_fair(&shares, &weights) {
        add_once(reasons, UNFAIR);
    }
    let points = own
        .iter()
        .zip(shares)
        .flat_map(|(own, share)| (0..share).map(move |index| own[index * own.len() / share]));
    let points: Vec<_> = points.collect();
    if points.len() <= most {
        return points;
    }
    let reason = "there are too many spawn points for bots, so some are left out";
    add_once(reasons, reason);
    let kept = (0..most).map(|index| points[index * points.len() / most]);
    kept.collect()
}

/// Divides an area into equal boxes, and returns the middle of each that bots get to. If there is
/// none, it is the middle of the area.
fn fill(area: &Area, counts: [usize; 3]) -> Vec<Spawn> {
    let steps = (0..counts.iter().product()).map(|index| {
        let steps = [
            index % counts[0],
            index / counts[0] % counts[1],
            index / counts[0] / counts[1],
        ];
        let share = |axis: usize| (steps[axis] as f64 + 0.5) / counts[axis] as f64 - 0.5;
        let step = area.size.scaled(Point::from([0, 1, 2].map(share)));
        area.turn.apply(step)
    });
    let reach = area.reach();
    let mut steps: Vec<_> = steps.filter(|step| reach.contains(*step)).collect();
    if steps.is_empty() {
        steps.push(Point::default());
    }
    let points = steps.into_iter().map(|step| Spawn {
        position: area.position + step,
        rotation: area.rotation,
    });
    points.collect()
}

/// Adds a reason that may be there already.
fn add_once(reasons: &mut Vec<&'static str>, reason: &'static str) {
    if !reasons.contains(&reason) {
        reasons.push(reason);
    }
}

/// Moves a spawn point of some bots out of the ground. The head only decides in which room they
/// are.
fn raise(spawn: &mut Spawn, crowd: &Crowd, obstacles: &Obstacles, reasons: &mut Vec<&'static str>) {
    let Point { x, y, z } = spawn.position;
    let Crowd { half, lift, .. } = *crowd;
    let room = Room::find(&obstacles.column(x, y), z + lift, half + lift);
    let reason = match room {
        None => "some spawn points of bots are deep in a wall",
        Some(Room { ground: None, .. }) => "there is no ground below some spawn points of bots",
        Some(room) => {
            spawn.position.z = room.fit(z, half).0;
            return;
        }
    };
    add_once(reasons, reason);
}

/// Moves a spawn point of bots that only fly up and down, whose bodies have a radius and half a height, out of the walls of the source. The engine puts all others there with their
/// first movement, but the body of these never moves (docs/porting-followup.md, C-063).
fn free(spawn: &mut Spawn, size: [f64; 2], walls: &Obstacles) {
    let body = Capsule::upright(spawn.position, size);
    let step = walls.free_step(&body, (&[], &[]), true);
    spawn.position = spawn.position + step.unwrap_or_default();
}

/// Returns where the bots that move appear, and where the others do.
pub(crate) fn places(
    map: &Map,
    kinds: &[&BotKind],
    obstacles: &Obstacles,
    player: Spawn,
) -> [Vec<Point>; 2] {
    let (points, numbers) = place_bots([map; 2], kinds, obstacles, player, &mut Vec::new());
    let movers = kinds.iter().zip(numbers).filter(|(kind, _)| leaves(kind));
    let movers: Vec<_> = movers.map(|(_, number)| number).collect();
    let mut found = [Vec::new(), Vec::new()];
    for (spawn, group) in points.all.iter().zip(points.groups) {
        found[usize::from(!movers.contains(&group))].push(spawn.position);
    }
    found
}

/// Tells whether a bot leaves the place where it appears.
fn leaves(kind: &BotKind) -> bool {
    let bot = kind
        .profile
        .as_ref()
        .map(|bot| &bot.value.character.movement);
    bot.is_none_or(|movement| movement.speed > 0.0 || !movement.floats())
}
