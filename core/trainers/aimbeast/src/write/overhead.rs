//! Lets a player float above the map who sees themselves from there in the source (docs/porting-followup.md, C-118).
//!
//! Where the camera is, is a setting of the person who plays in Aimbeast, and no scenario can change it. So the player is where the camera was, between copies of the walls that nobody sees. A start that looks down leans the whole body (0x1429f7220), so a teleporter turns it upright again (`Things::look_down`). The weapon hits what is right below, which is where the player was.

#[cfg(test)]
mod tests;

use crate::AIMBEAST;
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
    let [above, _] = player.above?;
    let map = &scenario.geometry.as_ref()?.value;
    let start = map.player_spawns.first()?.position;
    let body = Body::new(&player.character, start, map);
    let bodies = &AIMBEAST.common_bodies;
    let middle = body.eyes + above - bodies.eye_height;
    let rise = middle - bodies.half_player - body.feet;
    let mut new = scenario.clone();
    let new_map = &mut new.geometry.as_mut()?.value;
    show_walls(&mut new_map.solids);
    body.lay_plates(&mut new_map.solids);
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
    let player = scenario.player.as_ref();
    let is_above = player.is_some_and(|player| player.value.above.is_some());
    scenario.ends_at_a_hit() || is_above && scenario.ends_at_a_bite(bot)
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
            head: feet + character.hitbox.whole(),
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

/// Makes one wall out of each that everybody sees but that stops nothing, and another one at the same place that nobody sees but that stops the player. Shots go straight down here, if at all, so it does not matter that the new one stops them.
fn show_walls(solids: &mut Vec<Solid>) {
    let is_twin = |one: &Solid, other: &Solid| {
        let [one, other] = [one, other].map(|solid| solid.bodies().concat());
        one == other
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

/// Tells somebody who goes on with the new scenario why the player is up there.
fn note(above: f64) -> Note {
    Note {
        key: "from-above",
        chapter: Chapter::Player,
        title: "The player floats above the map and looks down".to_owned(),
        summary: "Turn on \"Auto Fire\" in Aimbeast, or hold the button for shooting all the time. Do not move the mouse.".to_owned(),
        before: vec![format!(
            "The camera is {above:.0} cm above the player and always looks straight down. The weapon always shoots by itself, down on the player, so it hits whoever touches them."
        )],
        after: vec![
            "Only the person who plays can choose the camera in Aimbeast. So the player is where the camera was, and invisible copies of the floor and the walls are up there.".to_owned(),
            "You look straight down from the start, because a hidden teleporter turns you like that. So the crosshair is where the player was in the original. What it is on is touched. If you have moved the mouse, pull it all the way down again: the view cannot go lower than that.".to_owned(),
        ],
        differences: vec![
            "\"Auto Fire\" is a setting of Aimbeast for the person who plays, with a key of its own. A scenario cannot turn it on. If you play here, it is a switch under \"Playing\".".to_owned(),
            "Letting go of the button while you cross an enemy saves you here, and so does looking elsewhere. In the original, the scenario shoots for you, so every touch counts. No scenario of Aimbeast can do that. For a fair score, keep shooting.".to_owned(),
            "You do not see a body where you are, only the crosshair.".to_owned(),
        ],
        changes: vec!["If you move a wall, move its invisible copy as well. If you move the start, move the way out of the teleporter above the map, and leave the spawn point in there.".to_owned()],
    }
}
