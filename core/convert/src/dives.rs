//! Lets a player walk through a cave who dives through it in the source (docs/porting-followup.md, C-121).
//!
//! The diver flies where they look and bites whom they touch. Somebody who cannot fly gets an invisible floor through the middle of the cave.

#[cfg(test)]
mod tests;

mod grid;
mod line;

use crate::numbers::CONVERT;
use crate::touches;
use contracts::choices::{Choice, Choices};
use contracts::report::Report;
use contracts::scenario::map::{Area, SpawnGroup};
use contracts::scenario::profiles::{Bot, Half, Player, Range, Recording, Step, Touch};
use contracts::scenario::{Order, Scenario};
use contracts::trainer::Figure;
use geometry::maths::Maths;
use geometry::solid::{Shape, Solid, Surface};
use geometry::space::{Point, Rotation};
use line::{Cave, climb};
use physics::obstacles::Obstacles;

/// Reason for a player who walks instead of flying.
const WALKS: &str = "nobody can fly in the new game, so the player walks on invisible plates through the middle of the cave, and does not steer up and down";

/// Reason for a speed that is only right for the whole way.
const EVEN: &str = "a slope makes the player faster, so the whole way takes as long as before, but level parts take longer and steep ones less";

/// Reason for bots that wait beside the way.
const WAITS: &str =
    "it waits at the height of the player, who does not get up and down by themselves";

/// Reason for a player who holds a key that a recording holds in the source.
const OWN_KEY: &str =
    "the player holds the key for ahead, as chosen, while a recording does that in the source";

/// Changes a scenario whose player dives past bots and bites them. Nothing changes if somebody with the new body cannot walk past all of them. Returns why the player needs another key, if somebody wants that.
pub(crate) fn settle(
    scenario: &mut Scenario,
    body: Option<Figure>,
    choices: Choices,
    report: &mut Report,
) -> Option<&'static str> {
    let mut new = walked(scenario, body?, report)?;
    let player = new.player.as_mut()?;
    let is_led = player.value.possession.is_some();
    let is_carried = choices.has(Choice::Carried);
    if is_led {
        report.offer(Choice::Carried);
    }
    if !is_carried {
        player.value.possession = None;
    }
    *scenario = new;
    (is_led && !is_carried).then_some(OWN_KEY)
}

/// Tells whether the player flies where they look, and whether a bite kills each bot, which are all slow and come once.
fn dives(scenario: &Scenario, player: &Player) -> bool {
    let movement = &player.character.movement;
    let flies = movement
        .flight
        .as_ref()
        .is_some_and(|flight| flight.whole.is_some());
    let slow = movement.speed * CONVERT.touches.slow;
    let is_prey =
        |bot: &Bot| bot.character.movement.speed <= slow && bot.character.health <= player.bite;
    let mut bots = scenario.bots.value.kinds.iter();
    let lives = &scenario.bot_lives.value;
    let possession = player.possession.as_ref();
    flies
        && possession.is_none_or(|it| leads_ahead(&it.value.recording))
        && movement.speed > 0.0
        && !lives.is_empty()
        && lives.iter().all(|lives| *lives == 1.0)
        && bots.all(|kind| kind.profile.as_ref().is_some_and(|bot| is_prey(&bot.value)))
}

/// Returns the scenario with a floor through the cave, and with a player who walks on it.
fn walked(scenario: &Scenario, body: Figure, report: &mut Report) -> Option<Scenario> {
    let player = scenario.player.as_ref()?;
    if !dives(scenario, &player.value) {
        return None;
    }
    let mut new = scenario.clone();
    let map = &mut new.geometry.as_mut()?.value;
    let start = map.player_spawns.first()?.position;
    let mut cave = Cave::new(map, body)?;
    let [only] = scenario.bots.value.kinds.as_slice() else {
        return None;
    };
    let areas = map.areas(&only.name).to_vec();
    let bots: Vec<_> = areas.iter().map(|area| area.position).collect();
    let line = cave.line(start, &bots)?;
    map.solids.extend(plates(&line, body));
    let obstacles = Obstacles::of(map);
    let radius = only.profile.as_ref()?.value.character.hitbox.radius;
    let mut places: Vec<Area> = Vec::new();
    for area in &areas {
        let taken: Vec<_> = places.iter().map(|other| other.position).collect();
        let is_apart = |place: &Point| {
            let mut far = taken.iter().map(|other| (*other - *place).length());
            far.all(|far| far > 2.0 * radius + CONVERT.dives.gap)
        };
        let bodies = Bodies { body, radius };
        let mut spots = spots(&line, area.position)?.into_iter();
        let position = spots.find_map(|spot| {
            let mut places = waiting(&obstacles, &spot, bodies);
            places.find(|(place, lift)| is_apart(place) && is_met(&line, &spot, *lift, bodies))
        });
        let (position, _) = position?;
        places.push(Area {
            position,
            size: Point::default(),
            ..*area
        });
    }
    map.spawn_groups = vec![SpawnGroup {
        bots: vec![only.name.clone()],
        areas: places,
        path: None,
    }];
    let level: f64 = line.windows(2).map(|ends| level(ends[1] - ends[0])).sum();
    let share = level / length(&line);
    let new_player = new.player.as_mut()?;
    new_player.caveats.extend([WALKS, EVEN]);
    if let Some(recording) = &mut new_player.value.possession {
        recording.value.recording = ahead();
    }
    walk(&mut new_player.value, share);
    let touch = Touch {
        points: scenario.points.per_kill.value,
        ends: false,
    };
    let bots = &mut new.bots.value;
    let mut kind = touches::waiting(only.clone(), touch, report);
    if let Some(bot) = &mut kind.profile {
        bot.caveats.push(WAITS);
    }
    bots.kinds = vec![kind; bots.count.max(1) as usize];
    bots.order = Order::Rounds;
    Some(new)
}

/// Tells whether a recording only leads ahead, but for a moment in which its key was not down yet.
fn leads_ahead(recording: &Recording) -> bool {
    let (ahead, others): (Vec<&Step>, Vec<&Step>) = recording
        .steps
        .iter()
        .partition(|step| step.forward == Some(Half::There) && step.sideways.is_none());
    let is_pause = |step: &&Step| step.forward.is_none() && step.sideways.is_none();
    let pauses: f64 = others.iter().map(|step| step.time).sum();
    !ahead.is_empty() && others.iter().all(is_pause) && pauses <= CONVERT.dives.pause
}

/// Returns a recording that leads ahead in a short step again and again. Beside a wall, the new game leads the player away from it until the next step begins (C-094), so a long one would go on to the other wall.
fn ahead() -> Recording {
    Recording {
        steps: vec![Step {
            forward: Some(Half::There),
            sideways: None,
            time: CONVERT.dives.stride,
        }],
        run: 1,
    }
}

/// Lets a player walk who flew before, at a share of the speed.
fn walk(player: &mut Player, share: f64) {
    let numbers = &CONVERT.dives;
    let movement = &mut player.character.movement;
    movement.flight = None;
    movement.gravity = numbers.gravity;
    movement.can_jump = false;
    movement.jump_speed = Range::new(0.0, 0.0);
    movement.speed *= share;
    movement.crouch_speed *= share;
    movement.steepest_slope = numbers.walkable;
    movement.step_height = numbers.step;
}

/// The sizes of those who meet: the player and a round bot.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Bodies {
    /// The body of the player.
    body: Figure,
    /// The radius of the bot.
    radius: f64,
}

impl Bodies {
    /// Returns how much farther the body of the player is above a plate that leads somewhere, because it stands on its round end.
    fn rise(self, ahead: Point) -> f64 {
        self.body.radius * (1.0 / level(ahead) - 1.0)
    }
}

/// A place beside a way: the nearest one on it, how far it is to the side, and the direction of the way there.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Beside {
    /// The part of the way, by its number.
    part: usize,
    /// The place on the way.
    place: Point,
    /// How far the other one is to the right.
    aside: f64,
    /// Where the way leads, with a length of 1.
    ahead: Point,
}

/// Returns where a bot can wait beside a way if it is near: at the nearest place, and then at the ends of its parts, the nearer ones first.
fn spots(line: &[Point], place: Point) -> Option<Vec<Beside>> {
    let parts: Vec<_> = line.windows(2).map(|ends| [ends[0], ends[1]]).collect();
    let nearest = |[from, to]: &[Point; 2]| {
        let way = *to - *from;
        let share = (place - *from).dot(way) / way.dot(way);
        *from + way * share.clamp(0.0, 1.0)
    };
    let far = |part: &[Point; 2]| (nearest(part) - place).length();
    let numbers = parts.iter().enumerate();
    let (own, part) = numbers.min_by(|one, other| far(one.1).total_cmp(&far(other.1)))?;
    let near = nearest(part);
    if (near - place).length() > CONVERT.dives.near {
        return None;
    }
    let aside = (place - near).dot(side(part[1] - part[0]));
    let between = |part: usize| length(&line[own.min(part)..=own.max(part)]);
    let mut ends: Vec<_> = (0..parts.len()).collect();
    ends.sort_by(|one, other| between(*one).total_cmp(&between(*other)));
    let ends = ends.into_iter().map(|part| (part, parts[part][1]));
    let spots = [(own, near)].into_iter().chain(ends).map(|(part, place)| {
        let way = parts[part][1] - parts[part][0];
        Beside {
            part,
            place,
            aside,
            ahead: way * (1.0 / way.length()),
        }
    });
    Some(spots.collect())
}

/// Tells whether the player touches a bot from the side who comes along the way to where it waits, so much higher than the way. The game takes a contact from below for a floor (`AB_M_BOT` 98702).
fn is_met(line: &[Point], beside: &Beside, lift: f64, bodies: Bodies) -> bool {
    let Bodies { body, radius } = bodies;
    let numbers = &CONVERT.dives;
    let bot = beside.place + Point::new(0.0, 0.0, lift);
    let straight = body.height / 2.0 - body.radius;
    let places = (0..=beside.part).flat_map(|part| {
        let end = if part == beside.part {
            beside.place
        } else {
            line[part + 1]
        };
        let way = end - line[part];
        let count = (way.length() / numbers.gap).ceil().max(1.0);
        let rise = bodies
            .rise((line[part + 1] - line[part]) * (1.0 / (line[part + 1] - line[part]).length()));
        (0..=count as usize)
            .map(move |step| line[part] + way * (step as f64 / count) + Point::new(0.0, 0.0, rise))
    });
    let sides = places.map(|middle| {
        let up = (bot.z - middle.z).clamp(-straight, straight);
        bot - middle - Point::new(0.0, 0.0, up)
    });
    let mut touches = sides.filter(|side| side.length() <= body.radius + radius);
    touches
        .next()
        .is_some_and(|side| side.z <= numbers.under * side.length())
}

/// Returns the direction to the right of a way, on the level and with a length of 1.
fn side(way: Point) -> Point {
    Point::new(-way.y, way.x, 0.0) * (1.0 / level(way))
}

/// Returns where a bot has room to wait beside a place of the way, with how much higher than that each is: at the height of the player or higher, and as far to the side as in the source or nearer.
fn waiting<'a>(
    obstacles: &'a Obstacles,
    beside: &Beside,
    bodies: Bodies,
) -> impl Iterator<Item = (Point, f64)> + use<'a> {
    let numbers = &CONVERT.dives;
    let Beside { place, aside, .. } = *beside;
    let side = side(beside.ahead);
    let radius = bodies.radius;
    let highest = bodies.body.height / 2.0 + bodies.rise(beside.ahead) + radius;
    let most = (highest / numbers.gap) as usize;
    let places = numbers.shares.iter().flat_map(move |share| {
        (0..most).map(move |step| {
            let lift = step as f64 * numbers.gap;
            let level = place + side * (aside * share);
            (level + Point::new(0.0, 0.0, lift), lift)
        })
    });
    places.filter(move |(place, _)| !obstacles.touch(*place, radius + numbers.gap))
}

/// Builds the plates below a way. Each goes on a bit at both ends. Where the way turns on a slope, a fan of plates lies between two of them.
fn plates(line: &[Point], body: Figure) -> Vec<Solid> {
    let long = line.windows(2).map(|ends| {
        let way = ends[1] - ends[0];
        let length = way.length() + 2.0 * CONVERT.dives.overlap;
        plate(
            (ends[0] + ends[1]) * 0.5,
            [climb(way), course(way)],
            length,
            body,
        )
    });
    let fans = line.windows(3).flat_map(|places| {
        let ways = [places[1] - places[0], places[2] - places[1]];
        fan(places[1], ways, body)
    });
    long.chain(fans).collect()
}

/// Builds the plates at a place where a way turns. The outer side of a plate that turns on a slope is higher than the one before it, by its half width times the slope and the sine of the turn. Each of them only turns so far that this is a step for the player.
fn fan(place: Point, ways: [Point; 2], body: Figure) -> Vec<Solid> {
    let numbers = &CONVERT.dives;
    let climbs = ways.map(climb);
    let courses = ways.map(course);
    let turn = (courses[1] - courses[0] + 180.0).rem_euclid(360.0) - 180.0;
    let steep = climbs[0].abs().max(climbs[1].abs()).to_radians().tangent();
    let half = numbers.plate[0] / 2.0;
    let most = (numbers.step / (half * steep).max(numbers.step)).arcsine();
    let count = (turn.abs().to_radians() / most).ceil();
    let apart = half * (turn.abs().to_radians() / count.max(1.0)).sine();
    let plates = (1..count as usize).map(|number| {
        let share = number as f64 / count;
        let up = climbs[0] + (climbs[1] - climbs[0]) * share;
        let length = 2.0 * (numbers.overlap + apart / up.to_radians().cosine());
        plate(place, [up, courses[0] + turn * share], length, body)
    });
    plates.collect()
}

/// Builds a plate below a place of the way, from how steep it goes up and from where it leads, both as angles in degrees.
fn plate(place: Point, [up, turn]: [f64; 2], length: f64, body: Figure) -> Solid {
    let [wide, thick] = CONVERT.dives.plate;
    let rotation = Rotation::from_degrees(0.0, up, turn);
    let [_, _, above] = rotation.axes();
    let feet = Point::new(0.0, 0.0, body.height / 2.0);
    Solid {
        shape: Shape::Box,
        position: place - feet - above * (thick / 2.0),
        rotation,
        size: Point::new(length, wide, thick),
        surface: Surface::CharacterClip,
    }
}

/// Returns where a way leads on the level, as an angle in degrees.
fn course(way: Point) -> f64 {
    way.y.arctangent_over(way.x).to_degrees()
}

/// Returns how long a way is on the level.
fn level(way: Point) -> f64 {
    way.x.hypotenuse(way.y)
}

/// Returns the length of a whole way.
fn length(line: &[Point]) -> f64 {
    let parts = line.windows(2).map(|ends| (ends[1] - ends[0]).length());
    parts.sum()
}
