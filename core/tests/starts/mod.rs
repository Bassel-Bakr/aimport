//! Compares where the player starts in a scenario and in its conversion.

use contracts::scenario::Scenario;
use contracts::scenario::map::{Effect, Map, Spawn};
use contracts::scenario::profiles::{self, Character, Head, Hitbox, Movement, Range};
use geometry::maths::Maths;
use geometry::solid::{self, Solid, Surface};
use geometry::space::{Point, Rotation};
use physics::obstacles::{Capsule, Obstacles};
use simulation::zones;

/// Largest difference in centimetres between equal heights. A player may be 2 cm above the
/// ground.
const NEAR: f64 = 2.5;

/// Largest distance in centimetres that the eyes of a player who cannot walk may be lower on the
/// ground than in the source.
const LOWEST: f64 = 10.0;

/// Largest distance in centimetres above the ground of the source at which the player may stand on
/// a visible block that stops nothing there.
const THICKEST: f64 = 10.0;

/// Longest way in centimetres between the ground and a body that gets into a zone, if the ground is
/// what keeps the body from being lower.
const CLOSE: f64 = 20.0;

/// Longest way in centimetres down to a zone.
const DEEPEST: f64 = 5000.0;

/// How deep in centimetres a body may be in a block because numbers are rounded.
pub const TOUCH: f64 = 1.0;

/// Where a character is at the start.
pub struct Start {
    /// Height of the feet.
    feet: f64,
    /// Height of the eyes once the body floats, or stands on the highest block that is below the
    /// middle of the capsule and does not reach its top. A body that is deep in something stands on
    /// the next block below.
    pub eyes: f64,
    /// How far the feet are above what is below, or 0 for feet that are in it. The game pushes
    /// such a body out.
    pub fall: Option<f64>,
    /// How far the top of the body is below what is above, or less than 0 if it is in it.
    gap: Option<f64>,
    /// Whether a part of the body is in a block.
    pub is_in_block: bool,
}

impl Start {
    /// Finds out where a character is whose body appears with its middle somewhere between some
    /// obstacles. The body and its head fill one capsule (docs/porting-followup.md, C-018), so the
    /// top and the middle of both count.
    pub fn new(body: Point, character: &Character, obstacles: &Obstacles) -> Self {
        let lift = character.hitbox.lift();
        let half = character.hitbox.height / 2.0 + lift;
        let middle = Point::new(body.x, body.y, body.z + lift);
        let [feet, top] = [middle.z - half, middle.z + half];
        let column = obstacles.column(middle.x, middle.y);
        let floor = floor_of(middle, character, obstacles);
        let is_hit = |solid: &Range| solid.min < top - TOUCH && solid.max > feet + TOUCH;
        let (below, above): (Vec<&Range>, Vec<&Range>) =
            column.iter().partition(|solid| solid.min <= feet + TOUCH);
        let ground = below.last().map(|solid| solid.max);
        let ground = higher(ground, floor.filter(|floor| *floor <= feet + TOUCH));
        let floats = character.movement.floats();
        let carries = |solid: &&Range| !floats && solid.min <= middle.z && solid.max < top;
        let is_deep = |solid: &Range| solid.min <= middle.z && solid.max >= top;
        let support = if !floats && column.iter().any(is_deep) {
            let way = obstacles.way(middle, Point::new(0.0, 0.0, -1.0));
            way.map(|way| middle.z - way)
        } else {
            let highest = column.iter().rfind(carries).map(|solid| solid.max);
            higher(highest, floor.filter(|_| !floats))
        };
        let drop = support.map_or(0.0, |support| feet - support);
        Self {
            feet,
            eyes: body.z + character.eye_height - drop,
            fall: ground.map(|ground| (feet - ground).max(0.0)),
            gap: above.first().map(|solid| solid.min - top),
            is_in_block: column.iter().any(is_hit),
        }
    }

    /// Tells whether there is too little room here for a body of some height.
    fn is_too_low(&self, height: f64, body: f64) -> bool {
        let [Some(fall), Some(gap)] = [self.fall, self.gap] else {
            return false;
        };
        fall + body + gap < height + 2.0 * NEAR
    }
}

/// Returns the higher one of two floors, if there is any.
fn higher(one: Option<f64>, other: Option<f64>) -> Option<f64> {
    one.into_iter().chain(other).reduce(f64::max)
}

/// Returns the height of the floor that carries the whole body of a character, as the simulation finds it. It also stands on
/// two blocks that touch right under its middle, although neither of them is below that point.
fn floor_of(middle: Point, character: &Character, obstacles: &Obstacles) -> Option<f64> {
    let body = Capsule {
        half: character.hitbox.height / 2.0 + character.hitbox.lift(),
        ..zones::capsule(character, middle)
    };
    let floor = obstacles.floor(&body, zones::footing(character));
    floor.map(|(below, _)| middle.z - below)
}

/// Tells whether only the view of a player matters, who floats or cannot walk.
pub fn only_looks(player: &Character) -> bool {
    player.movement.floats() || player.movement.speed == 0.0
}

/// Returns the spawn point of a map that is nearest to a place, seen from above.
fn nearest<'a>(map: &'a Map, place: &Spawn) -> Option<&'a Spawn> {
    let distance = |spawn: &&Spawn| {
        let step = spawn.position - place.position;
        (step.x.hypotenuse(step.y), step.z.abs())
    };
    let spawns = map.player_spawns.iter();
    spawns.min_by(|one, other| {
        let [one, other] = [one, other].map(distance);
        one.0.total_cmp(&other.0).then(one.1.total_cmp(&other.1))
    })
}

/// A player, with the map and the place in it.
struct Placed<'a> {
    /// The map.
    map: &'a Map,
    /// The player.
    player: &'a Character,
    /// Where the player appears.
    spawn: &'a Spawn,
}

impl Placed<'_> {
    /// Finds out where the player is.
    fn start(&self) -> Start {
        Start::new(self.spawn.position, self.player, &Obstacles::of(self.map))
    }

    /// Returns how far the player falls until a zone of the map throws or moves the body, if one does
    /// before it lands.
    fn caught(&self) -> Option<f64> {
        let zones = self.map.zones.iter();
        let zones = zones.filter(|zone| !matches!(zone.effect, Effect::Hurt(_)));
        let zones: Vec<_> = zones.collect();
        let Character {
            hitbox, movement, ..
        } = self.player;
        let fall = self.start().fall.unwrap_or(DEEPEST).min(DEEPEST);
        let fall = if movement.floats() { 0.0 } else { fall };
        let ways = (0..=fall as usize).map(|way| way as f64);
        let mut ways = ways.filter(|way| {
            let middle = self.spawn.position - Point::new(0.0, 0.0, *way);
            let half = hitbox.height / 2.0;
            let mut sides = zones.iter().map(|it| it.side(middle, hitbox.radius, half));
            sides.any(|side| side.is_some())
        });
        ways.next()
    }

    /// Returns where the eyes are when the player appears. The game pushes a body out of the ground at
    /// once.
    fn first_eyes(&self) -> Point {
        let eyes = self.spawn.position + Point::new(0.0, 0.0, self.player.eye_height);
        Point {
            z: eyes.z.max(self.start().eyes),
            ..eyes
        }
    }

    /// Returns where the eyes are once the player no longer falls.
    fn eyes(&self) -> Point {
        let Point { x, y, .. } = self.spawn.position;
        Point::new(x, y, self.start().eyes)
    }
}

/// Returns the player in a scenario and in its conversion, if both have a place. The one in the
/// source is at the place that the conversion kept.
fn place<'a>(before: &'a Scenario, after: &'a Scenario) -> Option<[Placed<'a>; 2]> {
    let map = |scenario: &'a Scenario| Some(&scenario.geometry.as_ref()?.value);
    let player = |scenario: &'a Scenario| Some(&scenario.player.as_ref()?.value.character);
    let spawn = map(after)?.player_spawns.first()?;
    let last = Placed {
        map: map(after)?,
        player: player(after)?,
        spawn,
    };
    let first = Placed {
        map: map(before)?,
        player: player(before)?,
        spawn: nearest(map(before)?, spawn)?,
    };
    Some([first, last])
}

/// Returns where the eyes of the player are in a scenario and in its conversion once the player no
/// longer falls, or at the start if a zone throws or moves the player in both, if both have a place.
pub fn eyes(before: &Scenario, after: &Scenario) -> Option<[Point; 2]> {
    let places = place(before, after)?;
    let are_caught = places.iter().all(|placed| placed.caught().is_some());
    let eyes = if are_caught {
        Placed::first_eyes
    } else {
        Placed::eyes
    };
    Some(places.map(|placed| eyes(&placed)))
}

/// Returns what is the same for a player that a zone catches before the ground does: how far the body
/// falls until then, and where the eyes are at the start. They are higher if the new body would come
/// to the ground below them.
fn caught(places: &[Placed; 2]) -> Option<&'static str> {
    let [first, last] = places.each_ref().map(Placed::caught);
    let [old, new] = places.each_ref().map(|placed| placed.first_eyes().z);
    let left = places[1]
        .start()
        .fall
        .map(|fall| fall - last.unwrap_or_default());
    if (first? - last?).abs() > NEAR {
        None
    } else if (old - new).abs() <= NEAR {
        Some("has the eyes at the same height and gets into a zone as early")
    } else if new > old && left.is_some_and(|left| left <= CLOSE) {
        Some("is higher to get into a zone as early without touching the ground")
    } else {
        None
    }
}

/// Tells whether the player of a conversion, who would fall like this in the source, stands on a
/// thin block there that everybody sees and that stops nothing. All visible blocks are solid in
/// Aimbeast.
fn on_scenery([first, last]: &[Placed; 2], on_old_map: &Start) -> bool {
    let solids = first.map.solids.iter();
    let solids =
        solids.filter(|it| it.surface.stops_characters() || it.surface == Surface::Scenery);
    let start = Start::new(last.spawn.position, last.player, &Obstacles::new(solids));
    let is_fine = |fall: Option<f64>, most| fall.is_some_and(|fall| fall <= most);
    is_fine(on_old_map.fall, THICKEST) && is_fine(start.fall, NEAR)
}

/// Compares the start of the player in a conversion to the source, if both have a place: the
/// height of the feet above the ground, or the height of the eyes of a player who floats or cannot
/// walk. Only the size of the new body may change that, because it has to be on the ground of the
/// source and below a ceiling, or a block that the body is in at first. Returns what it found, or
/// what is wrong.
pub fn compare(before: &Scenario, after: &Scenario) -> Option<Result<&'static str, String>> {
    let places = place(before, after)?;
    let [first, last] = places.each_ref().map(Placed::start);
    let [old, new] = places.each_ref().map(|placed| placed.player);
    let only_looks = only_looks(old);
    let on_old_map = Start::new(places[1].spawn.position, new, &Obstacles::of(places[0].map));
    let most = if only_looks { LOWEST } else { NEAR };
    let falls_little = last.fall.is_some_and(|fall| fall <= most);
    let stands = falls_little && on_old_map.fall.is_none_or(|fall| fall <= NEAR);
    let step = match (only_looks, first.fall, last.fall) {
        (true, ..) => last.eyes - first.eyes,
        (false, Some(first), Some(last)) => last - first,
        (false, ..) => last.feet - first.feet,
    };
    let is_near = |distance: Option<f64>| distance.is_some_and(|it| it <= NEAR);
    let is_too_low = first.is_too_low(new.hitbox.height, old.hitbox.height);
    let caught = caught(&places);
    let found = if caught.is_some() {
        caught
    } else if last.is_in_block && first.is_in_block {
        Some("is in a block, as in the source")
    } else if last.is_in_block {
        is_too_low.then_some("does not fit between the ground and the ceiling")
    } else if step.abs() <= NEAR && only_looks {
        Some("has the eyes at the same height")
    } else if step.abs() <= NEAR {
        Some("has the feet at the same height above the ground")
    } else if first.is_in_block && (stands || is_near(last.gap)) {
        Some("is moved out of a block")
    } else if step > 0.0 && stands {
        Some("is higher to stand on the ground")
    } else if step > 0.0 && falls_little && on_scenery(&places, &on_old_map) {
        Some("is higher to stand on a thin block that stops nothing in the source")
    } else if only_looks && !new.movement.floats() && (-LOWEST..0.0).contains(&step) {
        Some("has the eyes a little lower to stand on the ground")
    } else if step < 0.0 && is_near(last.gap) {
        Some("is lower to fit below a ceiling")
    } else {
        None
    };
    let Start { feet, eyes, .. } = first;
    Some(found.ok_or_else(|| {
        format!(
            "the player starts {step:+.1} cm higher, with the feet at {} instead of {feet} and \
             the eyes at {} instead of {eyes}",
            last.feet, last.eyes
        )
    }))
}

/// Returns a floor with its top at this height.
fn floor(top: f64) -> Solid {
    Solid {
        shape: solid::Shape::Box,
        position: Point::new(0.0, 0.0, top - 50.0),
        rotation: Rotation::default(),
        size: Point::new(500.0, 500.0, 100.0),
        surface: Surface::Wall,
    }
}

/// Returns a body that falls, whose head with this radius sits this far above its middle.
fn body_with_head(radius: f64, offset: f64) -> Character {
    Character {
        name: "Ball".to_owned(),
        hitbox: Hitbox {
            shape: profiles::Shape::Sphere,
            radius: 0.5,
            height: 1.0,
            head: Some(Head { radius, offset }),
            only_headshots: false,
        },
        eye_height: 390.5,
        health: 100.0,
        regeneration: 0.0,
        hit_pause: 0.0,
        invincible: false,
        knockback: 1.0,
        movement: Movement {
            gravity: 980.0,
            ..Movement::default()
        },
    }
}

/// A body under a floor whose head is above that floor is in it. The middle of its capsule is above
/// the floor, so it comes to rest there and does not fall to the ground below.
#[test]
fn heads_belong_to_the_body() {
    let character = body_with_head(100.0, 310.0);
    let obstacles = Obstacles::new(&[0.0, 960.0].map(floor));
    let start = Start::new(Point::new(0.0, 0.0, 756.0), &character, &obstacles);
    assert!(start.is_in_block);
    assert_eq!(start.eyes, 1351.0);
}

/// A body that is deep in a block falls out of it onto the next block below, also if both touch. It
/// does not fall through that one to the ground.
#[test]
fn bodies_do_not_fall_through_touching_blocks() {
    let character = body_with_head(10.0, 0.0);
    let obstacles = Obstacles::new(&[0.0, 900.0, 1000.0].map(floor));
    let start = Start::new(Point::new(0.0, 0.0, 950.0), &character, &obstacles);
    assert!(start.is_in_block);
    assert_eq!(start.eyes, 1291.0);
}
