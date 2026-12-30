//! Judges what a player notices about a conversion, from the source to the new files as the
//! other game reads them.

use geometry::maths::Maths;
use std::collections::BTreeMap;
use std::fmt;

use crate::{common, drift, starts};
use contracts::report::Report;
use contracts::scenario::map::{Area, Map};
use contracts::scenario::profiles::{Bot, Pattern};
use contracts::scenario::{BotKind, Scenario};
use contracts::trainer::FindFile;
use geometry::space::Point;
use physics::walking::weighed;

mod jumps;

/// Largest difference that nobody notices, as a share of the larger number. People tell lengths
/// apart from about 3% on and speeds and times from about 5%, if they compare them side by side.
const SAME: f64 = 0.05;

/// Largest difference in centimetres between the heights of the eyes that nobody notices. It
/// moves a target at a distance of 10 m by about half a degree.
const SAME_HEIGHT: f64 = 10.0;

/// Smallest angle in degrees that a player sees, which is about one dot of a usual screen.
const SMALLEST: f64 = 0.05;

/// Number of the parts along each side of a box whose middles stand for all of it.
const PARTS: u8 = 4;

/// Part of a hit that only is there because numbers are rounded.
const ROUNDING: f64 = 1e-6;

/// Most scenarios that are named for each kind of difference.
const NAMED: usize = 5;

/// Something that a player notices.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Kind {
    /// What it is, with its unit.
    name: &'static str,
    /// Words of which a reason in a report has one if it explains a difference. Without any, no
    /// known reason does.
    words: &'static [&'static str],
}

/// Time until a run ends, which is endless if it does not.
const TIME: Kind = Kind {
    name: "time limit (s)",
    words: &["only counts whole seconds"],
};

/// Targets that are there at the same time.
const COUNT: Kind = Kind {
    name: "targets at once",
    words: &["falls through an invisible trapdoor", "is left out"],
};

/// Height of the eyes once the player no longer falls.
const EYES: Kind = Kind {
    name: "height of the eyes (cm)",
    words: &["eye"],
};

/// Shots in a second while the button is held, or at most.
const RATE: Kind = Kind {
    name: "shots per second",
    words: &["at most 100 times"],
};

/// Shots until the player has to reload, which are endless without a magazine.
const MAGAZINE: Kind = Kind {
    name: "bullets before a reload",
    words: &[],
};

/// Width or height of a target.
const BODY: Kind = Kind {
    name: "body of a target (cm)",
    words: &[],
};

/// Angle that a target fills, seen from the start. The body, the distance from each place and the
/// height of the eyes decide it.
const SIZE: Kind = Kind {
    name: "size of a target (degrees)",
    words: &[
        "eye",
        "points of a grid",
        "spawn points for bots, so some",
        "its path becomes",
        "hops along its path",
        "a path through all of them",
        "starts at the first waypoint",
        "farther from the player",
        "nearer to the player",
    ],
};

/// Distance to a target from the start, for eyes at the same height, which are compared on their
/// own.
const DISTANCE: Kind = Kind {
    name: "distance of a target (cm)",
    words: &[
        "its path becomes",
        "hops along its path",
        "a path through all of them",
        "starts at the first waypoint",
        "farther from the player",
        "nearer to the player",
    ],
};

/// Height of a target while it crouches, with the pattern that makes it lowest.
const CROUCHED: Kind = Kind {
    name: "height of a target while it crouches (cm)",
    words: &["does not crouch", "while it crouches"],
};

/// Highest speed of a target in one of the directions that it takes, also while it crouches.
const SPEED: Kind = Kind {
    name: "highest speed of a target (cm/s)",
    words: &[
        "every direction",
        "how far it moves",
        "up and down more slowly",
        "flight",
        "jetpack",
        "mean of its speeds",
        "speed and the times of its jumps",
        "changes its highest speed",
        "a fixed share in each direction",
        "leap",
    ],
};

/// Mean speed of a target while it moves to a side, ahead or back, with the time in which it
/// crouches.
const MEAN_SPEED: Kind = Kind {
    name: "mean speed of a target (cm/s)",
    words: &[
        "every direction",
        "at most 10",
        "higher speed than its own",
        "changes its highest speed",
    ],
};

/// Jumps of a target in each minute, with the timers that the files have.
const JUMPS: Kind = Kind {
    name: "jumps of a target per minute",
    words: &[
        "at most 10",
        "jumps at the start are left out",
        "how often it jumps",
        "pushes up are random in another way",
    ],
};

/// Hits that a target survives, and the last one. They are endless if nothing kills it.
const HITS: Kind = Kind {
    name: "hits to kill",
    words: &["hits on the body"],
};

/// A number that a player notices.
type Fact = (Kind, f64);

/// Something that a player notices, with the numbers in the source and in the conversion.
#[derive(Debug, Clone, Copy)]
pub struct Difference {
    /// What differs.
    kind: Kind,
    /// Both numbers.
    numbers: [f64; 2],
    /// Whether the report has a reason for it.
    pub is_explained: bool,
}

impl Difference {
    /// Returns how much the numbers differ.
    fn size(&self) -> f64 {
        let [before, after] = self.numbers;
        if before == after {
            0.0
        } else if self.kind == EYES {
            (before - after).abs()
        } else {
            1.0 - before.min(after) / before.max(after)
        }
    }

    /// Tells whether a player notices it.
    fn is_felt(&self) -> bool {
        let same = if self.kind == EYES { SAME_HEIGHT } else { SAME };
        self.size() > same
    }
}

impl fmt::Display for Difference {
    /// Writes what differs and both numbers.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let [before, after] = self.numbers;
        write!(f, "{}: {before:.1} -> {after:.1}", self.kind.name)
    }
}

/// Lists what a player notices about a conversion, with the largest difference of each kind. The
/// one of both scenarios that is for Aimbeast has the files that it needs.
pub fn judge(
    [before, after]: [&Scenario; 2],
    files: [Option<FindFile>; 2],
    report: &Report,
) -> Vec<Difference> {
    let eyes = starts::eyes(before, after).unwrap_or_default();
    let level = Point::new(eyes[1].x, eyes[1].y, eyes[0].z);
    let shared = shared_sources(before);
    let all = [shared.clone(), drift::all_bots(before)].concat();
    let sessions = [session(before, eyes[0]), session(after, eyes[1])];
    let mut found = compare(&sessions, &all, report);
    for kind in targets(before) {
        let Some(bot) = &kind.profile else { continue };
        let patterns = bot.value.patterns.iter();
        let own = patterns.flat_map(|pattern| &pattern.sources);
        let boost = bot.value.boost.iter().flat_map(|boost| &boost.sources);
        let path = path_sources(before, &kind.name);
        let own = own
            .chain(boost)
            .chain(&bot.sources)
            .chain(&shared)
            .chain(&path);
        let own: Vec<_> = own.cloned().collect();
        let ways = drift::ways(&bot.value, false);
        let facts = match find(after, &kind.name) {
            Some((name, other)) => [
                target(before, files[0], [eyes[0]; 2], &kind.name, &bot.value, ways),
                target(after, files[1], [eyes[1], level], name, other, ways),
            ],
            None => [1.0, 0.0].map(|count| vec![(COUNT, count)]),
        };
        found.extend(compare(&facts, &own, report));
    }
    largest(found)
}

/// Returns the sources of the path that a bot follows, if it does.
fn path_sources(scenario: &Scenario, name: &str) -> Vec<String> {
    let maps = scenario.geometry.iter().map(|map| &map.value);
    let mut groups = maps.flat_map(|map| &map.spawn_groups);
    let group = groups.find(|group| group.bots.iter().any(|bot| bot == name));
    let path = group.and_then(|group| group.path.as_ref());
    path.map_or_else(Vec::new, |path| path.sources.clone())
}

/// Returns the sources of everything that does not depend on the bots.
fn shared_sources(scenario: &Scenario) -> Vec<String> {
    let player = scenario.player.as_ref();
    let weapon = player.and_then(|player| player.value.weapons.first());
    [
        scenario.time_limit.sources.clone(),
        drift::sources(player),
        drift::sources(weapon),
        drift::sources(scenario.geometry.as_ref()),
    ]
    .concat()
}

/// Finds a bot in a conversion by its name in the source, with its new name.
fn find<'a>(scenario: &'a Scenario, name: &str) -> Option<(&'a str, &'a Bot)> {
    let mut kinds = scenario.bots.value.kinds.iter();
    let kind = kinds.find(|kind| drift::is_name(&kind.name, name))?;
    Some((&kind.name, &kind.profile.as_ref()?.value))
}

/// Compares the numbers of two lists, and returns what a player notices. A report may have a
/// reason for something with one of these sources.
fn compare(
    [before, after]: &[Vec<Fact>; 2],
    sources: &[String],
    report: &Report,
) -> Vec<Difference> {
    let facts = before.iter().zip(after);
    let found = facts.map(|((kind, before), (_, after))| Difference {
        kind: *kind,
        numbers: [*before, *after],
        is_explained: false,
    });
    let felt = found.filter(Difference::is_felt);
    let explained = felt.map(|it| Difference {
        is_explained: drift::has_reason(report, sources, it.kind.words),
        ..it
    });
    explained.collect()
}

/// Keeps the largest difference of each kind. One without a reason is always kept before others.
fn largest(mut found: Vec<Difference>) -> Vec<Difference> {
    let rank = |it: &Difference| (it.kind, it.is_explained);
    found.sort_by(|one, other| {
        let order = rank(one).cmp(&rank(other));
        order.then(other.size().total_cmp(&one.size()))
    });
    found.dedup_by_key(|it| it.kind);
    found
}

/// Returns the bots that are no helpers, or all if there are none.
fn targets(scenario: &Scenario) -> Vec<&BotKind> {
    let kinds = scenario.bots.value.kinds.iter();
    let is_helper = |kind: &&BotKind| {
        let bot = kind.profile.as_ref();
        bot.is_some_and(|bot| bot.value.is_helper)
    };
    let (helpers, others): (Vec<_>, Vec<_>) = kinds.partition(is_helper);
    if others.is_empty() { helpers } else { others }
}

/// Lists what a player notices besides the targets themselves, in real seconds.
fn session(scenario: &Scenario, eyes: Point) -> Vec<Fact> {
    let bots = &scenario.bots.value;
    let weight = |kinds: Vec<&BotKind>| kinds.iter().map(|kind| kind.weight).sum::<f64>();
    let share = weight(targets(scenario)) / weight(bots.kinds.iter().collect());
    let time = if scenario.infinite_time.value {
        f64::INFINITY
    } else {
        scenario.time_limit.value
    };
    let mut facts = vec![
        (TIME, time),
        (COUNT, f64::from(bots.count) * share),
        (EYES, eyes.z),
    ];
    let player = scenario.player.as_ref().map(|player| &player.value);
    let weapon = player.and_then(|player| player.weapons.first());
    if let Some(weapon) = weapon.map(|weapon| &weapon.value) {
        let shots = weapon.magazine.map(|magazine| magazine.shots.floor());
        facts.extend([
            (RATE, scenario.time_scale.value / weapon.shot_interval),
            (MAGAZINE, shots.unwrap_or(f64::INFINITY)),
        ]);
    }
    facts
}

/// Lists what a player notices about a target, for the directions that it takes in the source.
/// The second place of the eyes is at the same height for the source and the conversion. Only a
/// scenario for Aimbeast has files.
fn target(
    scenario: &Scenario,
    files: Option<FindFile>,
    [eyes, level_eyes]: [Point; 2],
    name: &str,
    bot: &Bot,
    ways: [bool; 5],
) -> Vec<Fact> {
    let bot = &shared(bot);
    let hitbox = &bot.character.hitbox;
    let map = scenario.geometry.as_ref();
    let distances = |eyes| map.map_or_else(Vec::new, |map| distances(&map.value, name, eyes));
    let seen = distances(eyes);
    let angle = |half: f64| {
        let angles = seen
            .iter()
            .map(|distance| 2.0 * half.arctangent_over(*distance));
        mean(angles).to_degrees().max(SMALLEST)
    };
    let mut facts = vec![
        (DISTANCE, mean(distances(level_eyes).into_iter())),
        (BODY, 2.0 * hitbox.radius),
        (BODY, hitbox.height),
        (SIZE, angle(hitbox.radius)),
        (SIZE, angle(hitbox.height / 2.0)),
        (HITS, hits(scenario, bot)),
        (
            JUMPS,
            jumps::per_minute(name, bot, files) * scenario.time_scale.value,
        ),
    ];
    let crouches = bot.patterns.iter().filter_map(|it| it.value.crouching);
    let lowest = crouches.clone().map(|it| it.height).fold(1.0, f64::min);
    facts.push((CROUCHED, hitbox.height * lowest));
    let fastest = crouches.map(|it| it.speed).fold(1.0, f64::max);
    let moves = f64::from(bot.moves_level());
    let level = drift::speeds(&bot.character.movement, ways).into_iter();
    let level = level.map(|(_, speed)| speed * fastest * moves);
    let push = jumps::push_speed(name, bot, files);
    let speeds = level.chain(upright_speeds(bot, push));
    let speeds = speeds.map(|speed| (SPEED, speed));
    let speeds = speeds.chain([(MEAN_SPEED, mean_speed(bot) * moves)]);
    facts.extend(speeds.map(|(kind, speed)| (kind, speed * scenario.time_scale.value)));
    facts
}

/// Returns a bot that flies along its view by one speed for all directions as one with a speed for each of them. Its game adds up all keys that it holds, as it weighs them, and cuts the sum to length 1 (0x14106db20, 0x14106dc80 and
/// 0x14106ce50 in KovaaKs). So it has its whole speed on the level while it holds no key for up or down, and only a part of it otherwise.
fn shared(bot: &Bot) -> Bot {
    let mut bot = bot.clone();
    let uses = |pattern: &Pattern| {
        [pattern.forward, pattern.sideways, pattern.upward].map(|swing| swing.is_some())
    };
    let patterns = bot.patterns.iter().map(|pattern| &pattern.value);
    let fullest = patterns.max_by_key(|it| uses(it).iter().filter(|is_used| **is_used).count());
    let Some((keys, swing)) = fullest.map(|it| (uses(it), it.upward)) else {
        return bot;
    };
    let movement = &mut bot.character.movement;
    let factors = movement.directions;
    let Some(flight) = movement.flight.as_mut().filter(|it| it.whole.is_some()) else {
        return bot;
    };
    let [ahead, right, up] = weighed(&factors, keys.map(|is_used| f64::from(u8::from(is_used))));
    let length = ahead.hypotenuse(right).hypotenuse(up).max(1.0);
    let rest = swing.map_or(1.0, |swing| {
        let rests = 2.0 * swing.pause.mean();
        rests / (swing.there.mean() + swing.back.mean() + rests).max(f64::MIN_POSITIVE)
    });
    let level = ahead.hypotenuse(right) / length;
    (flight.up_speed, flight.down_speed) =
        (movement.speed * up / length, movement.speed * up / length);
    movement.speed *= level + (1.0 - level) * rest;
    bot
}

/// Returns the mean speed of a bot in the directions that its patterns take, by how long it does.
/// Those that only lead back to its distance from the player count if there are no others.
fn mean_speed(bot: &Bot) -> f64 {
    let movement = &bot.character.movement;
    let speeds = bot.patterns.iter().flat_map(|pattern| {
        let pattern = &pattern.value;
        let is_diagonal = pattern.sideways.is_some();
        let [level, ahead, back] = pattern.shares();
        let directions = movement.directions;
        let back_factor = if is_diagonal {
            directions.back_sideways
        } else {
            directions.back
        };
        let ways = [
            (directions.sideways, level.filter(|_| is_diagonal)),
            (1.0, ahead),
            (back_factor, back),
        ];
        let part = movement.speed * pattern.mean_speed();
        let weight = bot.share(pattern);
        let ways = ways.into_iter();
        ways.filter_map(move |(factor, share)| Some((part * factor, share? * weight)))
    });
    let speeds: Vec<_> = speeds.collect();
    let total: f64 = speeds.iter().map(|(_, weight)| weight).sum();
    if total > 0.0 {
        speeds
            .iter()
            .map(|(speed, weight)| speed * weight)
            .sum::<f64>()
            / total
    } else {
        mean(speeds.iter().map(|(speed, _)| *speed))
    }
}

/// Returns the mean of some numbers, or 0 if there are none.
fn mean(numbers: impl ExactSizeIterator<Item = f64>) -> f64 {
    let count = numbers.len().max(1) as f64;
    numbers.sum::<f64>() / count
}

/// Returns the distances from the eyes to some points that stand for the places of a bot.
fn distances(map: &Map, bot: &str, eyes: Point) -> Vec<f64> {
    let areas = map.areas(bot).iter();
    let points = areas.flat_map(points);
    points.map(|point| (point - eyes).length()).collect()
}

/// Returns the middles of equal parts of a box, or its position if it has no size.
fn points(area: &Area) -> Vec<Point> {
    if area.size == Point::default() {
        return vec![area.position];
    }
    let steps = (0..PARTS).map(|part| (f64::from(part) + 0.5) / f64::from(PARTS) - 0.5);
    let steps: Vec<_> = steps.collect();
    let columns = steps
        .iter()
        .flat_map(|x| steps.iter().map(move |y| (*x, *y)));
    let points = columns.flat_map(|(x, y)| steps.iter().map(move |z| Point::new(x, y, *z)));
    let place = |step: Point| area.position + area.turn.apply(step.scaled(area.size));
    points.map(place).collect()
}

/// Returns how fast a bot goes up and down by itself at most, if it pushes itself up with this speed.
fn upright_speeds(bot: &Bot, push: f64) -> [f64; 2] {
    let movement = &bot.character.movement;
    let has = |get: fn(&Pattern) -> bool| bot.patterns.iter().any(|it| get(&it.value));
    let flight = movement.flight.filter(|_| has(|it| it.upward.is_some()));
    let jump = movement
        .jetpack
        .map_or(movement.jump_speed.max, |jetpack| jetpack.speed);
    let jump = if has(|it| it.jumps.is_some()) {
        jump
    } else {
        0.0
    };
    [
        flight.map_or(jump, |flight| flight.up_speed).max(push),
        flight.map_or(0.0, |flight| flight.down_speed),
    ]
}

/// Returns the hits of all bullets of a shot that kill a bot. They are on the head if only those
/// count or do damage.
fn hits(scenario: &Scenario, bot: &Bot) -> f64 {
    let player = scenario.player.as_ref();
    let weapon = player.and_then(|player| player.value.weapons.first());
    let damage = weapon.map_or(0.0, |weapon| {
        let damage = weapon.value.damage;
        let on_head = bot.character.hitbox.only_headshots || common::hurts_only_heads(scenario);
        weapon.value.bullets * if on_head { damage.head } else { damage.body }
    });
    if bot.character.invincible || damage <= 0.0 {
        f64::INFINITY
    } else {
        (bot.character.health / damage - ROUNDING).ceil().max(1.0)
    }
}

/// Summarises what a player notices in the conversions of some scenarios, with the ones that
/// differ most for each kind.
pub fn summarize(found: &[(String, Vec<Difference>)]) -> String {
    let same = found
        .iter()
        .filter(|(_, differences)| differences.is_empty());
    let mut text = format!(
        "  {} of {} scenarios are the same to a player\n",
        same.count(),
        found.len()
    );
    let mut kinds = BTreeMap::<Kind, Vec<(&str, Difference)>>::new();
    for (name, differences) in found {
        for difference in differences {
            let others = kinds.entry(difference.kind).or_default();
            others.push((name, *difference));
        }
    }
    for (kind, mut all) in kinds {
        let count = all.len();
        all.sort_by(|one, other| {
            let order = other.1.size().total_cmp(&one.1.size());
            order.then(one.0.cmp(other.0))
        });
        all.dedup_by_key(|(name, _)| *name);
        text.push_str(&format!("  {count} differ in the {}:\n", kind.name));
        for (name, Difference { numbers, .. }) in all.iter().take(NAMED) {
            text.push_str(&format!(
                "    {name}: {:.1} -> {:.1}\n",
                numbers[0], numbers[1]
            ));
        }
    }
    text
}
