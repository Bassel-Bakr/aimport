//! Compares the ways of bots that walk by their movement profiles with recordings of the game. What goes in and what is
//! expected are in `core/tests/recorded/aimbeast/walks.json`, which is read once.

use super::*;
use crate::file::parts::NamedValue;
use crate::file::presets::{BOT_RECORDS, MOVEMENT_RECORDS};
use crate::file::schema::{BOT, Class, MOVEMENT};
use crate::recorded::{NAME, file, record, with_files};
use contracts::scenario::profiles::{Half, Shape};
use geometry::maths::Maths;
use geometry::solid::{Shape as Form, Solid, Surface};
use geometry::space::{Point, Rotation};
use physics::heights::dice::Dice;
use physics::obstacles::Obstacles;
use serde::Deserialize;
use simulation::zones::acts::Axis;
use simulation::zones::legs::{Part, Stand};
use std::collections::BTreeMap;
use std::sync::LazyLock;
use support::recorded::cases;

/// All recorded walks.
#[derive(Debug, Deserialize)]
struct Walks {
    /// How many steps a second has.
    steps: usize,
    /// For how many seconds each of them goes on.
    seconds: usize,
    /// The walks.
    cases: Vec<Walk>,
}

/// Records of a file as they are in JSON.
type Settings = BTreeMap<String, Cell>;

/// The value of a record.
#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum Cell {
    /// A text.
    Text(String),
    /// A number, or 1 for a switch that is on.
    Number(f64),
}

/// A recorded walk.
#[derive(Debug, Deserialize)]
struct Walk {
    /// The settings of the bot.
    bot: Settings,
    /// Those of its movement profiles.
    profiles: Vec<Settings>,
    /// How large it is.
    radius: f64,
    /// How fast it goes.
    speed: f64,
    /// How far ahead of the place where it begins the player is.
    player: f64,
    /// Where the walls are around that place.
    room: Room,
    /// With what its random numbers begin.
    seed: u64,
    /// When its next movement profile comes.
    changes: Vec<f64>,
    /// When an event turns it around, and between which directions.
    turns: Vec<(f64, Pair)>,
    /// Where it goes from which time on.
    expected: Vec<(f64, String)>,
}

/// Two opposite directions.
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Pair {
    /// To the left and to the right.
    Sides,
    /// Ahead and back.
    Ends,
}

/// Where the walls of a room are.
#[derive(Debug, Deserialize)]
struct Room {
    /// The one to the left.
    left: f64,
    /// The one to the right.
    right: f64,
    /// The one behind the bot.
    back: f64,
    /// The one before it.
    ahead: f64,
}

/// The walks in the file.
static WALKS: LazyLock<Walks> = LazyLock::new(|| cases("aimbeast/walks"));

/// How far a bot stays away from a wall.
const GAP: f64 = 1.0;

/// How thick the walls are.
const THICK: f64 = 1000.0;

/// How many steps a turn may come earlier or later than in the file, which has times with four digits.
const LATE: f64 = 1.1;

impl Room {
    /// Returns the walls as obstacles.
    fn obstacles(&self) -> Obstacles {
        let far = THICK / 2.0;
        let places = [
            [0.0, self.left - far],
            [0.0, self.right + far],
            [self.back - far, 0.0],
            [self.ahead + far, 0.0],
        ];
        let solids = places.map(|[x, y]| Solid {
            shape: Form::Box,
            position: Point::new(x, y, 0.0),
            rotation: Rotation::default(),
            size: Point::new(
                if x == 0.0 { 10.0 * THICK } else { THICK },
                if x == 0.0 { THICK } else { 10.0 * THICK },
                THICK,
            ),
            surface: Surface::Wall,
        });
        Obstacles::new(&solids)
    }

    /// Returns the place that is closest to another one, for a bot of this size.
    fn within(&self, [x, y]: [f64; 2], radius: f64) -> [f64; 2] {
        let gap = radius + GAP;
        [
            x.clamp(self.back + gap, self.ahead - gap),
            y.clamp(self.left + gap, self.right - gap),
        ]
    }
}

/// Returns the records of a file.
fn records(class: &Class, settings: &Settings) -> Vec<NamedValue> {
    let records = settings.iter().map(|(name, cell)| match cell {
        Cell::Text(text) => record(class, name.clone().leak(), text),
        Cell::Number(number) => record(class, name.clone().leak(), &number.to_string()),
    });
    records.collect()
}

impl Walk {
    /// Returns how it walks with each of its movement profiles.
    fn legs(&self) -> Vec<Legs> {
        let Some(Cell::Text(kind)) = self.bot.get("BotType") else {
            panic!("a bot has no shape");
        };
        let hitbox = Hitbox {
            shape: match kind.as_str() {
                "SPHERE" => Shape::Sphere,
                "BOX" => Shape::Box,
                _ => Shape::Cylinder,
            },
            radius: self.radius,
            height: 2.0 * self.radius,
            head: None,
            only_headshots: false,
        };
        let one = |profile: &Settings| {
            let files = [
                file(&BOT, records(&BOT, &self.bot)),
                file(&MOVEMENT, records(&MOVEMENT, profile)),
            ];
            with_files(&files, |files| {
                let bot = files.load(&BOT, &BOT_RECORDS, NAME);
                let profile = files.load(&MOVEMENT, &MOVEMENT_RECORDS, NAME);
                legs(&profile, &bot, &hitbox).expect("it moves")
            })
        };
        self.profiles.iter().map(one).collect()
    }

    /// Lets it walk, and returns where it goes from which step on.
    fn play(&self, steps: usize, seconds: usize) -> Vec<(usize, String)> {
        let all = self.legs();
        let mut legs = all[0].clone();
        let (obstacles, mut dice) = (self.room.obstacles(), Dice(self.seed));
        let is_time = |step: usize, time: f64| step == (time * steps as f64).round() as usize;
        let (mut place, mut number) = ([0.0; 2], 0);
        let mut found: Vec<(usize, String)> = Vec::new();
        for step in 0..=steps * seconds {
            let now = step as f64 / steps as f64;
            let way = self.speed / steps as f64;
            let [x, y] = place;
            let [ahead, aside] = ways(&legs);
            place = self
                .room
                .within([x + ahead * way, y + aside * way], self.radius);
            let player = (self.player - place[0]).hypotenuse(place[1]);
            let stand = Stand::upright(Point::new(place[0], place[1], 0.0), player);
            let frame = if step == 0 { 0.0 } else { 1.0 / steps as f64 };
            step_once(&mut legs, &obstacles, stand, [now, frame], &mut dice);
            for _ in self.changes.iter().filter(|time| is_time(step, **time)) {
                number = (number + 1) % all.len();
                legs.change(&all[number]);
                run(&mut legs, Part::Change, now, &mut dice);
                run(&mut legs, Part::Look, now, &mut dice);
            }
            for (_, pair) in self.turns.iter().filter(|(time, _)| is_time(step, *time)) {
                let axis = match pair {
                    Pair::Sides => Axis::Aside,
                    Pair::Ends => Axis::Along,
                };
                legs.switch(axis, now, &mut dice);
                legs.settle(now, &mut dice);
            }
            let name = name(&legs);
            if found.last().is_none_or(|(_, last)| *last != name) {
                found.push((step, name));
            }
        }
        found
    }
}

/// Lets a bot do something step by step, whose directions do not delay each other.
fn run(legs: &mut Legs, part: Part, now: f64, dice: &mut Dice) {
    for rule in legs.steps(part) {
        legs.run(*rule, now, dice);
        legs.settle(now, dice);
    }
}

/// How much earlier a time is over here. A step of the file ends a delay and a timer whose time is up, but in 32 bits, 48 steps can leave a rest of a delay of 0.05 s,
/// and 0.15 s are a bit longer.
const ROUNDED: f64 = 1e-7;

/// Lets a bot look around in a step that ends at a moment and has a length, and then does what its delays and its timers are for that are over, the
/// earliest timer first.
fn step_once(
    legs: &mut Legs,
    obstacles: &Obstacles,
    stand: Stand,
    [now, frame]: [f64; 2],
    dice: &mut Dice,
) {
    legs.look(stand, obstacles);
    let begins = legs.begins();
    if begins {
        run(legs, Part::Begin, now, dice);
    }
    run(legs, Part::Look, now, dice);
    if begins {
        run(legs, Part::Live, now, dice);
    }
    let delays = legs.count_down(frame + ROUNDED).into_iter().enumerate();
    for (number, _) in delays.filter(|it| it.1) {
        legs.go_on(number, now, dice);
        legs.settle(now, dice);
    }
    for _ in legs.ends() {
        let ends = legs.ends().into_iter().enumerate();
        let first = ends.min_by(|one, other| one.1.total_cmp(&other.1));
        if let Some((number, _)) = first.filter(|it| now + ROUNDED >= it.1) {
            legs.end_timer(number, now, dice);
            legs.end_time(number);
        }
    }
}

/// Returns how much a bot goes ahead and to the right.
fn ways(legs: &Legs) -> [f64; 2] {
    let [sides, ends] = legs.halves();
    let part = |half: Option<Half>| match half {
        None => 0.0,
        Some(Half::There) => 1.0,
        Some(Half::Back) => -1.0,
    };
    [part(ends), -part(sides)]
}

/// Returns where a bot goes, as the file says it.
fn name(legs: &Legs) -> String {
    let [ahead, aside] = ways(legs);
    match (aside as i32, ahead as i32) {
        (0, 0) => "none",
        (-1, 0) => "left",
        (1, 0) => "right",
        (0, 1) => "ahead",
        (0, -1) => "back",
        (-1, 1) => "left ahead",
        (-1, -1) => "left back",
        (1, 1) => "right ahead",
        _ => "right back",
    }
    .to_owned()
}

/// With the same random numbers, each bot takes the same directions as in the game at the same times, however it chooses,
/// keeps its distance, pauses, turns around at walls and by events, and changes its movement profile.
#[test]
fn bots_walk_like_in_the_game() {
    let mut wrong = Vec::new();
    for (number, walk) in WALKS.cases.iter().enumerate() {
        let found = walk.play(WALKS.steps, WALKS.seconds);
        let is_same = |((step, name), (time, expected)): (&(usize, String), &(f64, String))| {
            name == expected && (*step as f64 - time * WALKS.steps as f64).abs() < LATE
        };
        let same = found
            .iter()
            .zip(&walk.expected)
            .take_while(|it| is_same(*it));
        let same = same.count();
        if same < found.len().max(walk.expected.len()) {
            let found = found.get(same);
            let found = found.map(|(step, name)| (*step as f64 / WALKS.steps as f64, name));
            wrong.push(format!(
                "case {number}: {:?} is expected, but not {found:?}",
                walk.expected.get(same)
            ));
        }
    }
    let count = WALKS.cases.len();
    assert!(
        wrong.is_empty(),
        "{} of {count} differ:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
}
