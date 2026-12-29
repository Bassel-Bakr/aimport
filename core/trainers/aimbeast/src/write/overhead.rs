//! Lets a player float above the map who sees themselves from there in the source (docs/porting-followup.md, C-118).
//!
//! Where the camera is, is a setting of the person who plays in Aimbeast, and no scenario can change it. So the player is where the camera was, between copies of the walls that nobody sees. A start that looks down would lean the whole body (0x1429f7220), so the person who plays has to look straight down. The weapon hits what is right below, which is where the player was.

#[cfg(test)]
mod tests;

use crate::AIMBEAST;
use crate::common::weapons::first_weapon;
use contracts::report::{Chapter, Note, Report};
use contracts::scenario::Scenario;
use contracts::scenario::map::Map;
use contracts::scenario::profiles::{Bot, Character};
use geometry::solid::{Shape, Solid, Surface};
use geometry::space::Point;
use physics::obstacles::Obstacles;

/// Returns the scenario with the player above the map, if the camera of the source is there.
pub(crate) fn lift(scenario: &Scenario, report: &mut Report) -> Option<Scenario> {
    let player = &scenario.player.as_ref()?.value;
    let above = player.above?;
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
