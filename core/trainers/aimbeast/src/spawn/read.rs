//! Reads when bots appear, and which spawn points are blocked for them.

use crate::common::places;
use crate::file::files::Profile;
use crate::file::format::Value;
use crate::spawn::write::MARKER;
use contracts::scenario::map::Spawn;
use contracts::scenario::profiles::Range;
use geometry::mesh::Placement;
use support::settings::Settings;

/// Records about the spawn points that are blocked.
pub(crate) const BLOCKING: [&str; 7] = [
    "DisableSpawnOverlapProtection?",
    "SpawnOverlapProtectionDurationType",
    "SpawnOverlapProtectionTime",
    "SpawnOverlapProtectionShape",
    "SpawnOverlapProtectionRadius",
    "SpawnOverlapProtectionBoxScale",
    "SpawnOverlapProtectionRefreshBeforeSpawning?",
];

/// Record that says what happens to a bot that would appear inside a block.
pub(crate) const BLOCKED: &str = "SpawnCollisionHandling";

/// Time in seconds that nobody notices. A spawn point that is blocked for no
/// longer is always free.
const FRAME: f64 = 0.02;

/// Records that keep new bots away until few are left.
pub(crate) const THRESHOLD: [&str; 2] = ["Enable Spawn Bots Threshold?", "Spawn Bots Threshold"];

/// Reason for a blocked area that is not round.
const NARROW: &str = "only the narrowest part of the blocked box around a bot is kept";

/// Reason for spawn points that stay blocked as long as a bot lives.
const LEFT: &str =
    "Aimbeast blocks the spawn points near the one of a bot, even if it has moved away";

/// Reason for spawn points that are blocked for a time.
const TIMED: &str = "Aimbeast blocks the spawn points where a bot appeared or died for a time, \
                     not those near a bot";

/// How an Aimbeast scenario blocks the spawn points near its bots.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Blocking {
    /// Only a point with a bot on it is not used.
    Occupied,
    /// No point is blocked.
    Nothing,
    /// For a time after a bot appeared or died nearby.
    Timed,
    /// As long as the bot lives that appeared nearby.
    Lifetime,
    /// As long as a bot is near.
    Near,
}

/// Returns how the scenario blocks spawn points.
fn blocking(settings: &Settings) -> Blocking {
    let kind = settings.text("SpawnOverlapProtectionDurationType");
    let time = settings.number("SpawnOverlapProtectionTime");
    if settings.flag("DisableSpawnOverlapProtection?") {
        Blocking::Occupied
    } else if kind.eq_ignore_ascii_case("BOT LIFETIME") {
        Blocking::Lifetime
    } else if settings.flag(BLOCKING[6]) {
        Blocking::Near
    } else if time.is_some_and(|time| time > FRAME) {
        Blocking::Timed
    } else {
        Blocking::Nothing
    }
}

/// Returns how far a spawn point must be from every bot to be used. The blocked area may be a box, which
/// has this size then.
pub(crate) fn free_radius(settings: &Settings, size: Option<&Value>) -> f64 {
    let radius = settings.number("SpawnOverlapProtectionRadius");
    match blocking(settings) {
        Blocking::Nothing => 0.0,
        Blocking::Occupied => MARKER,
        _ if blocks_a_box(settings) => narrowest_side(size) + MARKER,
        _ => radius.unwrap_or_default() + MARKER,
    }
}

/// Returns how far a spawn point must be from every bot in one of the three directions to be used, if the
/// blocked area is a box of this size.
pub(crate) fn free_box(settings: &Settings, size: Option<&Value>) -> Option<[f64; 3]> {
    let is_box = blocks_a_box(settings)
        && !matches!(blocking(settings), Blocking::Occupied | Blocking::Nothing);
    is_box.then(|| sides(size).map(|side| side + MARKER))
}

/// Tells whether the blocked area around a bot is a box.
fn blocks_a_box(settings: &Settings) -> bool {
    settings.number("SpawnOverlapProtectionShape") == Some(1.0)
}

/// Returns the distance from the middle of a blocked box of this size to its nearest side.
fn narrowest_side(size: Option<&Value>) -> f64 {
    sides(size).into_iter().fold(f64::INFINITY, f64::min)
}

/// Returns the distances from the middle of a blocked box of this size to its sides.
fn sides(size: Option<&Value>) -> [f64; 3] {
    let Some(Value::Vector(sides)) = size else {
        return [0.0; 3];
    };
    let sides = sides.map(f64::from);
    sides.map(|side| if side.is_finite() { side.abs() } else { 0.0 })
}

/// Says how the blocked spawn points differ from those that are near a bot at
/// the moment. The bots may move.
pub(crate) fn block_caveats(settings: &Settings, moves: bool) -> Vec<&'static str> {
    let blocking = blocking(settings);
    let has_area = !matches!(blocking, Blocking::Occupied | Blocking::Nothing);
    let mut reasons = Vec::new();
    if has_area && blocks_a_box(settings) {
        reasons.push(NARROW);
    }
    match blocking {
        Blocking::Timed => reasons.push(TIMED),
        Blocking::Lifetime if moves => reasons.push(LEFT),
        _ => {}
    }
    reasons
}

/// Reads the time before each spawn.
pub(crate) fn spawn_delay(settings: &Settings) -> Range {
    if !settings.flag("CustomSpawnDelay?") || spawns_at_once(settings) {
        return Range::default();
    }
    settings.range("CustomSpawnDelay", "CustomSpawnDelayMax")
}

/// Tells whether bots appear without any delay.
pub(crate) fn spawns_at_once(settings: &Settings) -> bool {
    let system = settings.text("SpawningSystem");
    system.eq_ignore_ascii_case("INSTANT")
}

/// Returns how many bots there are at the same time at most, if a new one only appears while few are
/// left.
pub(crate) fn threshold(settings: &Settings) -> Option<f64> {
    let [switch, most] = THRESHOLD;
    let waits = settings.flag(switch) && !spawns_at_once(settings);
    let most = waits.then(|| settings.number(most).unwrap_or_default());
    most.map(|most| most.floor() + 1.0)
}

/// Reads where bots can appear in a map, with the number of those that do.
pub(crate) fn points(profile: &Profile) -> Vec<(Spawn, i32)> {
    let groups = match profile.value("AISpawnPointsGroups") {
        Some(Value::Ints(groups)) => groups.as_slice(),
        _ => &[],
    };
    let points = places::blocks(profile, "AISpawnPoints").map(|(_, place)| spawn(&place));
    let groups = groups.iter().copied().chain(std::iter::repeat(1));
    points.zip(groups).collect()
}

/// Reads where the player can appear in a map.
pub(crate) fn player_spawns(profile: &Profile) -> Vec<Spawn> {
    let places = places::blocks(profile, "PSpawnPoints");
    places.map(|(_, place)| spawn(&place)).collect()
}

/// Returns where a spawn point is, and where it looks.
fn spawn(place: &Placement) -> Spawn {
    Spawn {
        position: place.position,
        rotation: place.rotation.upright(),
    }
}
