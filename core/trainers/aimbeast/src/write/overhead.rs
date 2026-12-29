//! Lets a player float above the map who sees themselves from there in the source (docs/porting-followup.md, C-118).
//!
//! Where the camera is, is a setting of the person who plays in Aimbeast, and no scenario can change it. So the player is where the camera was, between copies of the walls that nobody sees. A start that looks down would lean the whole body (0x1429f7220), so the person who plays has to look straight down. The weapon hits what is right below, which is where the player was.

#[cfg(test)]
mod tests;

use crate::AIMBEAST;
use crate::common::weapons::first_weapon;
use crate::zone::movers;
use contracts::report::{Chapter, Note, Report};
use contracts::scenario::map::Map;
use contracts::scenario::profiles::{Bot, Character, Range};
use contracts::scenario::{BotKind, Scenario};
use geometry::maths::Maths;
use geometry::solid::{Shape, Solid, Surface};
use geometry::space::Point;
use physics::obstacles::Obstacles;

/// Returns the scenario with the player above the map, if the camera of the source is there.
pub(crate) fn lift(scenario: &Scenario, report: &mut Report) -> Option<Scenario> {
    let player = &scenario.player.as_ref()?.value;
    let above = player.above?;
    if player.touches {
        return Some(narrow(scenario, above, report));
    }
    let map = &scenario.geometry.as_ref()?.value;
    let start = map.player_spawns.first()?.position;
    let body = Body::new(&player.character, start, map);
    let bodies = &AIMBEAST.common_bodies;
    let middle = body.eyes + above - bodies.eye_height;
    let rise = middle - bodies.half_player - body.feet;
    let mut new = scenario.clone();
    let new_map = &mut new.geometry.as_mut()?.value;
    let wider = body.radius - bodies.player_radius;
    let walls = map.solids.iter().filter(|solid| body.meets(solid));
    let copies = walls.map(|solid| raised(solid, rise, wider));
    new_map.solids.extend(copies);
    for zone in &mut new_map.zones {
        zone.position.z += rise;
    }
    for spawn in &mut new_map.player_spawns {
        spawn.position.z = middle;
        spawn.rotation = spawn.rotation.upright();
    }
    let player = &mut new.player.as_mut()?.value;
    player.above = None;
    let character = &mut player.character;
    let hitbox = &mut character.hitbox;
    (hitbox.radius, hitbox.height) = (bodies.player_radius, 2.0 * bodies.half_player);
    character.eye_height = bodies.eye_height;
    for weapon in &mut player.weapons {
        weapon.value.projectile = None;
    }
    report.note(note(above));
    Some(new)
}

/// Returns the scenario of a player who touches bots, with invisible copies of all walls that stand farther into the room if the new body is thinner. What everybody sees as the floor becomes one.
fn narrow(scenario: &Scenario, above: f64, report: &mut Report) -> Scenario {
    let mut new = scenario.clone();
    if let (Some(player), Some(map)) = (&mut new.player, &mut new.geometry) {
        show_walls(&mut map.value.solids);
        let character = &player.value.character;
        let wider = character.hitbox.radius - AIMBEAST.common_bodies.player_radius;
        let start = map.value.player_spawns.first().map(|spawn| spawn.position);
        let body = start.map(|start| Body::new(character, start, &map.value));
        if let Some(body) = &body {
            body.lay_plates(&mut map.value.solids);
            let share = share(body, above);
            body.lower(&mut map.value.solids, share);
            let field = &mut new.field_of_view.value;
            *field =
                field.map(|range| Range::new(widened(range.min, share), widened(range.max, share)));
            body.part(&mut map.value, &mut new.bots.value.kinds);
        }
        if let Some(body) = body.filter(|_| wider > AIMBEAST.write_overhead.thinnest) {
            let walls = map.value.solids.iter();
            let walls = walls.filter(|solid| body.meets(solid) && body.stands_before(solid));
            let copies: Vec<_> = walls.map(|solid| raised(solid, 0.0, wider)).collect();
            map.value.solids.extend(copies);
        }
        player.value.above = None;
    }
    report.note(touching(above));
    new
}

/// Tells whether a hit of the player on a bot ends the run: because no damage may be done at all, or because in the source the bot kills the only life of a player who is that near.
pub(crate) fn ends_run(scenario: &Scenario, bot: &Bot) -> bool {
    let Some(player) = &scenario.player else {
        return false;
    };
    let is_above = player.value.above.is_some();
    let damage = first_weapon(scenario).map_or(0.0, |weapon| weapon.damage.body);
    let limit = scenario.damage_limit.value;
    let is_over = limit.is_some_and(|limit| damage > 0.0 && damage >= limit);
    let is_last = scenario
        .player_lives
        .value
        .is_some_and(|lives| lives <= 1.0);
    is_over
        || is_above && is_last && bot.bite >= player.value.character.health.max(f64::MIN_POSITIVE)
}

/// The body of the player in the source while the player stands or floats at the start.
struct Body {
    /// The height of the feet.
    feet: f64,
    /// The height of the head.
    head: f64,
    /// The height of the eyes.
    eyes: f64,
    /// The radius.
    radius: f64,
    /// How high a step the player walks up.
    step: f64,
}

impl Body {
    /// Returns the body of a character who starts at a place.
    fn new(character: &Character, start: Point, map: &Map) -> Self {
        let half = character.hitbox.height / 2.0;
        let column = Obstacles::of(map).column(start.x, start.y);
        let floors = column.iter().map(|solid| solid.max);
        let floor = floors.filter(|top| *top <= start.z).reduce(f64::max);
        let floor = floor.filter(|_| character.movement.gravity > 0.0);
        let feet = floor.unwrap_or(start.z - half);
        Self {
            feet,
            head: feet + 2.0 * half,
            eyes: feet + half + character.eye_height,
            radius: character.hitbox.radius,
            step: character.movement.step_height,
        }
    }

    /// Tells whether something stops the player, or carries them.
    fn meets(&self, solid: &Solid) -> bool {
        let bodies = solid.bodies();
        let heights = || bodies.iter().flatten().map(|corner| corner.z);
        let low = heights().fold(f64::INFINITY, f64::min);
        let high = heights().fold(f64::NEG_INFINITY, f64::max);
        solid.surface.stops_characters() && low < self.head && high > self.feet - self.step.max(1.0)
    }
}

impl Body {
    /// Puts what ends the run on the floor, and the bots that wait for a touch right above it, because it would also end the run when it touches one of them. The body of the player is high enough for both.
    fn part(&self, map: &mut Map, kinds: &mut [BotKind]) {
        for place in map.movers.iter_mut().flat_map(|mover| &mut mover.ends) {
            place.z = self.feet;
        }
        for kind in kinds {
            let bot = kind.profile.as_mut().map(|bot| &mut bot.value);
            let Some(bot) = bot.filter(|bot| bot.touch.is_some()) else {
                continue;
            };
            let character = &mut bot.character;
            character.movement.gravity = 0.0;
            let hitbox = &mut character.hitbox;
            hitbox.radius = hitbox.radius.max(AIMBEAST.zone_movers.smallest);
            hitbox.height = 2.0 * hitbox.radius;
            let groups = map.spawn_groups.iter_mut();
            for group in groups.filter(|group| group.bots.contains(&kind.name)) {
                for area in &mut group.areas {
                    area.position.z = self.feet + movers::above(hitbox.radius);
                }
            }
        }
    }

    /// Lowers everything that stands on the floor by a factor.
    fn lower(&self, solids: &mut [Solid], factor: f64) {
        for solid in solids {
            let [.., up] = solid.rotation.axes();
            let half = solid.size.z / 2.0;
            let [low, high] = [solid.position.z - half, solid.position.z + half];
            let is_upright =
                solid.shape == Shape::Box && up.z.abs() > AIMBEAST.write_overhead.upright;
            if is_upright && high > self.feet {
                let ends = [low, high].map(|end| {
                    let above = end - self.feet;
                    self.feet + above * if above > 0.0 { factor } else { 1.0 }
                });
                solid.position.z = f64::midpoint(ends[0], ends[1]);
                solid.size.z = ends[1] - ends[0];
            }
        }
    }

    /// Lays things that everybody sees and that stop nothing onto the floor, if the player walks through them and they are flatter than the body is wide. From above, they are the floor.
    fn lay_plates(&self, solids: &mut [Solid]) {
        let plates = solids.iter_mut();
        for plate in plates.filter(|solid| solid.surface == Surface::Scenery) {
            let bodies = plate.bodies();
            let heights = || bodies.iter().flatten().map(|corner| corner.z);
            let low = heights().fold(f64::INFINITY, f64::min);
            let high = heights().fold(f64::NEG_INFINITY, f64::max);
            let is_flat = high - low < AIMBEAST.common_bodies.player_radius;
            if is_flat && low < self.head && high > self.feet {
                plate.surface = Surface::Wall;
                plate.position.z += self.feet - high;
            }
        }
    }

    /// Tells whether something is higher than a step, so that nobody gets onto it.
    fn stands_before(&self, solid: &Solid) -> bool {
        let bodies = solid.bodies();
        let heights = bodies.iter().flatten().map(|corner| corner.z);
        heights.fold(f64::NEG_INFINITY, f64::max) > self.feet + self.step
    }
}

/// Returns a copy of something solid that nobody sees, higher up. What stands upright is wider to all sides, for a body that is thinner by that.
fn raised(solid: &Solid, rise: f64, wider: f64) -> Solid {
    let mut copy = solid.clone();
    copy.position.z += rise;
    copy.surface = Surface::CharacterClip;
    let [.., up] = solid.rotation.axes();
    if solid.shape == Shape::Box && up.z.abs() > AIMBEAST.write_overhead.upright {
        let least = AIMBEAST.write_overhead.thinnest;
        copy.size.x = (copy.size.x + 2.0 * wider).max(least);
        copy.size.y = (copy.size.y + 2.0 * wider).max(least);
    }
    copy
}

/// Returns how high the camera of the game can be above the floor, as a part of how high it is in the source, but at most 1.
fn share(body: &Body, above: f64) -> f64 {
    let bodies = &AIMBEAST.common_bodies;
    let [back, up] = AIMBEAST.play.camera.map(f64::from);
    let highest = bodies.half_player + bodies.eye_height + back + up;
    (highest / (body.eyes + above - body.feet)).min(1.0)
}

/// Returns the field of view that shows as much of the floor from a camera that is lower by a factor, in degrees, as far as the settings of the game go.
fn widened(field: f64, share: f64) -> f64 {
    let half = (field / 2.0).to_radians();
    let (sin, cos) = half.sine_cosine();
    let new = 2.0 * sin.arctangent_over(cos * share).to_degrees();
    new.min(AIMBEAST.write_overhead.widest)
}

/// Makes one wall out of each that everybody sees but that stops nothing, and another one at the same place that nobody sees but that stops the player. Nobody shoots here, so it does not matter that the new one stops shots.
fn show_walls(solids: &mut Vec<Solid>) {
    let near = AIMBEAST.write_overhead.same;
    let is_twin = |one: &Solid, other: &Solid| {
        let [one, other] = [one, other].map(|solid| solid.bodies().concat());
        let mut pairs = one.iter().zip(&other);
        one.len() == other.len() && pairs.all(|(one, other)| (*one - *other).length() <= near)
    };
    let is_unseen = |solid: &Solid| solid.surface == Surface::CharacterClip;
    let mut unseen: Vec<_> = solids.extract_if(.., |solid| is_unseen(solid)).collect();
    for solid in solids
        .iter_mut()
        .filter(|solid| solid.surface == Surface::Scenery)
    {
        let count = unseen.len();
        unseen.retain(|other| !is_twin(solid, other));
        if unseen.len() < count {
            solid.surface = Surface::Wall;
        }
    }
    solids.append(&mut unseen);
}

/// Tells somebody who plays the new scenario what to do.
fn touching(above: f64) -> Note {
    let [back, up] = AIMBEAST.play.camera;
    Note {
        key: "by-touch",
        chapter: Chapter::Player,
        title: "Walk into bots instead of shooting at them".to_owned(),
        summary: "A touch collects a bot or ends the run, as in the original. The weapon does nothing.".to_owned(),
        before: vec![format!(
            "The camera is {above:.0} cm above the player and always looks straight down. The weapon always shoots by itself where the player is, so whoever they touch is hit."
        )],
        after: vec![
            "Deadly bots are red blocks that go back and forth, because only blocks can tell in Aimbeast that it was the player who touched them.".to_owned(),
            "All other bots give their points at a touch and are gone.".to_owned(),
format!("Only the person who plays can choose the camera. To see the map from above, set the first number of Camera Offset to {back:.0} and the last one of Camera Pivot Offset to {up:.0} in the settings of the game, which is as far as it goes. In the run, press the key for the third person, which is C at first, and move the mouse all the way down."),
        ],
        differences: vec!["The mouse turns the view.".to_owned(), "The deadly blocks are cubes.".to_owned()],
        changes: vec!["The blocks are the containers of the map.".to_owned()],
    }
}

/// Tells somebody who goes on with the new scenario why the player is up there.
fn note(above: f64) -> Note {
    Note {
        key: "from-above",
        chapter: Chapter::Player,
        title: "The player floats above the map and looks down".to_owned(),
        summary: "Move the mouse all the way down, and hold the button for shooting all the time.".to_owned(),
        before: vec![format!(
            "The camera is {above:.0} cm above the player and always looks straight down. The weapon always shoots by itself, down on the player, so it hits whoever touches them."
        )],
        after: vec![
            "Only the person who plays can choose the camera in Aimbeast. So the player is where the camera was, and invisible copies of the floor and the walls are up there.".to_owned(),
            "The view cannot go lower than straight down. So with the mouse all the way down, the crosshair is where the player was in the original. What it is on is touched.".to_owned(),
        ],
        differences: vec![
            "Nothing stops you from looking elsewhere or from not shooting.".to_owned(),
            "You do not see a body where you are, only the crosshair.".to_owned(),
        ],
        changes: vec!["If you move a wall, move its invisible copy as well.".to_owned()],
    }
}
