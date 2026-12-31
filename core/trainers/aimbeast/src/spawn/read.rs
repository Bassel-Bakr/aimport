//! Reads when bots appear, and which spawn points are blocked for them.

use crate::AIMBEAST;
use crate::common::places;
use crate::file::files::{Profile, Purpose};
use crate::file::format::Value;
use crate::spawn::write::mark;
use contracts::scenario::map::Spawn;
use contracts::scenario::profiles::Range;
use geometry::mesh::Placement;
use geometry::space::{Point, Rotation};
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

/// Reason for bots that do not block the spawn points where they are.
const INSIDE: &str = "Aimbeast lets a bot appear where another one is";

/// How an Aimbeast scenario blocks the spawn points near its bots.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Blocking {
    /// No point is blocked, not even one with a bot on it.
    Nothing,
    /// Only a point with a bot on it is not used.
    Occupied,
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
        Blocking::Nothing
    } else if kind.eq_ignore_ascii_case("BOT LIFETIME") {
        Blocking::Lifetime
    } else if settings.flag(BLOCKING[6]) {
        Blocking::Near
    } else if time.is_some_and(|time| time > AIMBEAST.spawn_read.frame) {
        Blocking::Timed
    } else {
        Blocking::Occupied
    }
}

/// Returns for how many seconds a spawn point stays closed after the death of its bot, if it is closed as long as that lives.
pub(crate) fn closed_for(settings: &Settings) -> Option<f64> {
    let time = settings.number("SpawnOverlapProtectionTime");
    (blocking(settings) == Blocking::Lifetime).then(|| time.unwrap_or_default())
}

/// The area around each bot in which a spawn point is not used (docs/porting-followup.md, C-027).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct Room {
    /// Its radius, or nothing if no point is blocked. That of a box reaches to its nearest side.
    radius: Option<f64>,
    /// How far its sides are from the bot, if it is a box.
    sides: Option<[f64; 3]>,
}

impl Room {
    /// Reads the area, which has this size if it is a box.
    pub(crate) fn read(settings: &Settings, size: Option<&Value>) -> Self {
        let is_box = blocks_a_box(settings);
        let radius = settings.number("SpawnOverlapProtectionRadius");
        match blocking(settings) {
            Blocking::Nothing => Self::default(),
            Blocking::Occupied => Self {
                radius: Some(0.0),
                sides: None,
            },
            _ => Self {
                radius: Some(if is_box {
                    narrowest_side(size)
                } else {
                    radius.unwrap_or_default()
                }),
                sides: is_box.then(|| sides(size)),
            },
        }
    }

    /// Returns how far a spawn point must be from a bot whose body has a radius.
    pub(crate) fn radius(self, body: f64) -> f64 {
        self.radius.map_or(0.0, |radius| radius.max(body) + mark())
    }

    /// Returns how far a spawn point must be from a player whose body has a radius. The player blocks no points, but none is
    /// used that the body touches.
    pub(crate) fn player(self, body: f64) -> f64 {
        self.radius.map_or(0.0, |_| body + mark())
    }

    /// Returns how far a spawn point must be from a bot whose body has a radius in one of the three directions, if
    /// the area is a box.
    pub(crate) fn sides(self, body: f64) -> Option<[f64; 3]> {
        let sides = self.sides?;
        Some(sides.map(|side| side.max(body) + mark()))
    }
}

/// Tells whether the blocked area around a bot is a box.
pub(crate) fn blocks_a_box(settings: &Settings) -> bool {
    settings.number("SpawnOverlapProtectionShape") == Some(1.0)
}

/// Returns the distance from the middle of a blocked box of this size to its nearest side.
fn narrowest_side(size: Option<&Value>) -> f64 {
    sides(size).into_iter().fold(f64::INFINITY, f64::min)
}

/// Returns the distances from the middle of a blocked box of this size to its sides.
pub(crate) fn sides(size: Option<&Value>) -> [f64; 3] {
    let Some(Value::Vector(sides)) = size else {
        return [0.0; 3];
    };
    let sides = sides.map(f64::from);
    sides.map(|side| if side.is_finite() { side.abs() } else { 0.0 })
}

/// Says how the blocked spawn points differ from those that are near a bot at
/// the moment. The bots may move, and there may be several.
pub(crate) fn block_caveats(settings: &Settings, moves: bool, meet: bool) -> Vec<&'static str> {
    let blocking = blocking(settings);
    let has_area = !matches!(blocking, Blocking::Occupied | Blocking::Nothing);
    let mut reasons = Vec::new();
    if has_area && blocks_a_box(settings) {
        reasons.push(NARROW);
    }
    match blocking {
        Blocking::Timed => reasons.push(TIMED),
        Blocking::Lifetime if moves => reasons.push(LEFT),
        Blocking::Nothing if meet => reasons.push(INSIDE),
        _ => {}
    }
    reasons
}

/// Reads the time before each spawn. A longest one below the shortest one counts as that (`AI_Spawner_Manager` 4469 to 4515).
pub(crate) fn spawn_delay(settings: &Settings) -> Range {
    if !settings.flag("CustomSpawnDelay?") || spawns_at_once(settings) {
        return Range::default();
    }
    let [least, most] = ["CustomSpawnDelay", "CustomSpawnDelayMax"].map(|key| settings.signed(key));
    Range::new(least, least.max(most))
}

/// Tells whether bots appear without any delay.
pub(crate) fn spawns_at_once(settings: &Settings) -> bool {
    let system = settings.text("SpawningSystem");
    system.eq_ignore_ascii_case("INSTANT")
}

/// Tells whether the game knows how bots appear. For any other text it leaves out all that the scenario says about its bots, so there are none
/// (`LoadScenarioVariables` 591 to 738 of `AI_Spawner_Manager`).
pub(crate) fn knows_system(settings: &Settings) -> bool {
    let system = settings.text("SpawningSystem");
    ["NORMAL", "INSTANT"]
        .iter()
        .any(|it| system.eq_ignore_ascii_case(it))
}

/// Returns how many bots are left at most when new ones appear, if they wait for that. Then all that are missing appear
/// (docs/porting-followup.md, C-062).
pub(crate) fn threshold(settings: &Settings) -> Option<f64> {
    let [switch, most] = THRESHOLD;
    let waits = settings.flag(switch);
    waits.then(|| settings.number(most).unwrap_or_default())
}

/// Reads where bots can appear in a map, with the number of those that do. Points after the end of the list of numbers have the
/// number 0 (`Main_GI` 49802), and so have all without a list, because the class `Map` has none by default.
pub(crate) fn points(profile: &Profile) -> Vec<(Spawn, i32)> {
    let groups = match profile.value("AISpawnPointsGroups") {
        Some(Value::Ints(groups)) => groups.as_slice(),
        _ => &[],
    };
    let points = places::blocks(profile, "AISpawnPoints").map(|(_, place)| spawn(&place));
    let groups = groups.iter().copied().chain(std::iter::repeat(0));
    points.zip(groups).collect()
}

/// Reads where the player can appear in a map. In a scenario that is played, a spawn point can also lean the player to a side, as in the game (`AB_C_Trainer` 66194 to
/// 66240).
pub(crate) fn player_spawns(profile: &Profile, purpose: Purpose) -> Vec<Spawn> {
    let places = places::blocks(profile, "PSpawnPoints").map(|(_, place)| place);
    let leans = |place: &Placement| Spawn {
        position: place.position,
        rotation: place.rotation,
    };
    let mut spawns: Vec<_> = places
        .map(|place| {
            if purpose.runs() {
                leans(&place)
            } else {
                spawn(&place)
            }
        })
        .collect();
    if spawns.is_empty() && purpose == Purpose::Play {
        spawns.push(start());
    }
    spawns
}

/// Returns where the player starts in a map without a spawn point (`Main_GI` 66161 to 66677).
fn start() -> Spawn {
    Spawn {
        position: Point::new(0.0, 0.0, AIMBEAST.spawn_read.start),
        rotation: Rotation::default(),
    }
}

/// Returns where a spawn point is, and where it looks.
fn spawn(place: &Placement) -> Spawn {
    Spawn {
        position: place.position,
        rotation: place.rotation.upright(),
    }
}
