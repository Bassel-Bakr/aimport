//! Compares the leaps and blinks of bots with recordings of the game. What goes in and what is expected are in
//! `core/tests/recorded/aimbeast/bursts.json`, which is read once.

use super::*;
use crate::file::files::Purpose;
use crate::file::format::Value;
use crate::file::parts::{NamedValue, number, text};
use crate::file::presets::BOT_RECORDS;
use crate::file::schema::BOT;
use crate::recorded::{NAME, file, record, with_files, with_files_for};
use geometry::space::Point;
use physics::heights::dice::Dice;
use serde::Deserialize;
use simulation::zones::bursts::{Moment, Sense};
use std::collections::BTreeMap;
use std::sync::LazyLock;
use support::recorded::cases;

/// All recorded bots.
#[derive(Debug, Deserialize)]
struct Recorded {
    /// How many steps a second has.
    steps: usize,
    /// For how many seconds each of them goes on.
    seconds: usize,
    /// The bots.
    cases: Vec<Case>,
}

/// The value of a record.
#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum Cell {
    /// A text.
    Text(String),
    /// A number, or 1 for a switch that is on.
    Number(f64),
}

/// A recorded bot, which stands still.
#[derive(Debug, Deserialize)]
struct Case {
    /// Its settings.
    bot: BTreeMap<String, Cell>,
    /// With what its random numbers begin.
    seed: u64,
    /// What it knows from which time on.
    senses: Vec<Known>,
    /// When something hits it.
    hits: Vec<f64>,
    /// What it does.
    expected: Vec<Thing>,
}

/// What a bot knows from some time on.
#[derive(Debug, Deserialize)]
struct Known {
    /// When that begins.
    time: f64,
    /// Whether it goes to the right, or to the left below 0.
    sides: f64,
    /// Whether it goes ahead, or back below 0.
    ends: f64,
    /// What is close to it.
    close: Vec<String>,
}

/// Something that a bot does.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(untagged)]
enum Thing {
    /// It leaps with a speed or blinks along a way: when, which of both, and how much to the right, ahead and up.
    Goes(f64, String, f64, f64, f64),
    /// Its blink ends: when, and that word.
    Ends(f64, String),
}

/// The bots in the file.
static RECORDED: LazyLock<Recorded> = LazyLock::new(|| cases("aimbeast/bursts"));

/// How much a speed or a way may differ from the file, which has whole numbers for speeds.
const ROUNDED: f64 = 0.51;

/// How much earlier a time is over here. A step of the file ends a delay and a timer whose time is up, but in 32 bits, 192 steps can leave a rest of a delay of 0.2 s, and
/// a timer can be a bit longer.
const EARLY: f64 = 1e-7;

impl Known {
    /// Tells whether something is close to the bot.
    fn has(&self, name: &str) -> bool {
        self.close.iter().any(|it| it == name)
    }

    /// Returns it for the rules.
    fn sense(&self) -> Sense {
        Sense {
            ways: [self.sides, self.ends],
            close: ["left", "right", "ahead", "back"].map(|name| self.has(name)),
        }
    }
}

impl Case {
    /// Returns the ends of the range that its blinks don't need, because they last a time or have a speed. The game draws a number for both (`AB_M_BOT` 84776 and
    /// 85014), but the file only for the one that they need. With equal ends, the other one uses up no number here.
    fn unused(&self) -> [&'static str; 2] {
        match self.bot.get("BlinkDurationType") {
            Some(Cell::Text(kind)) if kind == "SPEED" => ["BlinkDuration", "BlinkDurationMax"],
            _ => ["BlinkSpeedMin", "BlinkSpeedMax"],
        }
    }

    /// Tells whether it knows about floors and ceilings, which its flight lets it look for (`AB_M_BOT` 52103 and 53296).
    fn looks(&self) -> bool {
        matches!(self.bot.get("Fly System"), Some(Cell::Text(system)) if ["V1", "V2 (LMP)"].contains(&system.as_str()))
    }

    /// Returns how it leaps and blinks.
    fn bursts(&self) -> Bursts {
        let [least, most] = self.unused();
        let cells = self
            .bot
            .iter()
            .map(|(name, cell)| (name, if name == most { &self.bot[least] } else { cell }));
        let records = cells.map(|(name, cell)| match cell {
            Cell::Text(text) => record(&BOT, name.clone().leak(), text),
            Cell::Number(number) => record(&BOT, name.clone().leak(), &number.to_string()),
        });
        let files = [file(&BOT, records.collect::<Vec<NamedValue>>())];
        with_files(&files, |files| {
            let bot = files.load(&BOT, &BOT_RECORDS, NAME);
            bursts(&bot).expect("it leaps or blinks")
        })
    }

    /// Lets it live, and returns what it does.
    fn play(&self, steps: usize, seconds: usize) -> Vec<Thing> {
        let (mut bursts, mut dice) = (self.bursts(), Dice(self.seed));
        bursts.keep_time(1.0 / steps as f64);
        let looks = self.looks();
        let mut found = Vec::new();
        let mut act = |bursts: &mut Bursts, moment: Moment, known: &Known, now: f64| {
            let burst = bursts.step(moment, known.sense(), now, &mut dice);
            if burst.arrives {
                found.push(Thing::Ends(now, "ends".into()));
            }
            if let Some([right, ahead, up]) = burst.leap {
                found.push(Thing::Goes(now, "leaps".into(), right, ahead, up));
            }
            let Some(aim) = burst.aim else {
                return;
            };
            let [right, ahead] = aim.level;
            let mut way = aim.turned(Point::new(ahead, right, 0.0));
            let close = ["floor", "ceiling"].map(|name| looks && known.has(name));
            way.z = bursts.turn(way.z, close, &mut dice);
            let way = way.unit() * bursts.blink(1.0, way.length(), now, &mut dice);
            found.push(Thing::Goes(now, "blinks".into(), way.y, way.x, way.z));
        };
        act(&mut bursts, Moment::Spawn, &self.senses[0], 0.0);
        for step in 1..=steps * seconds {
            let [before, now] = [step - 1, step].map(|step| step as f64 / steps as f64);
            let mut known = self.senses.iter().rev();
            let known = known.find(|it| it.time < now).unwrap_or(&self.senses[0]);
            let is_now = |time: &&f64| (*time * steps as f64).round() as usize == step - 1;
            for _ in self.hits.iter().filter(is_now) {
                act(&mut bursts, Moment::Hit, known, before);
            }
            let (delays, _) = bursts.count_down(1.0 / steps as f64 + EARLY);
            for (number, _) in delays.into_iter().enumerate().filter(|it| it.1) {
                act(&mut bursts, Moment::Delay(number), known, now);
            }
            for _ in bursts.ends() {
                let ends = bursts.ends().into_iter().enumerate();
                let first = ends.min_by(|one, other| one.1.total_cmp(&other.1));
                if let Some((number, _)) = first.filter(|it| now + EARLY >= it.1) {
                    act(&mut bursts, Moment::Timer(number), known, now);
                }
            }
        }
        found
    }
}

impl Thing {
    /// Tells whether it is the same as in the file, whose times have four digits.
    fn is_like(&self, other: &Self, step: f64) -> bool {
        match (self, other) {
            (Self::Ends(time, _), Self::Ends(expected, _)) => (time - expected).abs() < step,
            (
                Self::Goes(time, name, right, ahead, up),
                Self::Goes(expected, what, aside, along, high),
            ) => {
                let gaps = [right - aside, ahead - along, up - high];
                let is_same = gaps.iter().all(|gap| gap.abs() < ROUNDED);
                (time - expected).abs() < step && name == what && is_same
            }
            _ => false,
        }
    }
}

/// With the same random numbers, each bot leaps and blinks at the same times as in the game, with the same speeds and ways,
/// whether a timer or a hit starts that, whatever its version is and wherever walls, floors and ceilings are close.
#[test]
fn bots_leap_and_blink_like_in_the_game() {
    let step = 1.1 / RECORDED.steps as f64;
    let mut wrong = Vec::new();
    for (number, case) in RECORDED.cases.iter().enumerate() {
        let found = case.play(RECORDED.steps, RECORDED.seconds);
        let same = found.iter().zip(&case.expected);
        let same = same.take_while(|(found, expected)| found.is_like(expected, step));
        let same = same.count();
        if same < found.len().max(case.expected.len()) {
            let [found, expected] = [&found, &case.expected].map(|things| things.get(same));
            wrong.push(format!(
                "case {number}: {expected:?} is expected, but not {found:?}"
            ));
        }
    }
    let count = RECORDED.cases.len();
    assert!(
        wrong.is_empty(),
        "{} of {count} differ:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
}

/// Returns a bot that blinks at a hit with these weights, as a run reads its file.
fn blinker(weights: &[f64; 8], others: Vec<NamedValue>) -> Bursts {
    let mut records = vec![
        ("MovementProfilesType", text("LEGACY")),
        ("GameVersion", number(2.0)),
        ("EnableBlink?", Value::Bool(true)),
        ("BlinkOnHit?", Value::Bool(true)),
        ("BlinkChance", number(1.0)),
        ("BlinkDistanceMin", number(100.0)),
        ("BlinkDistanceMax", number(100.0)),
        ("BlinkDuration", number(1.0)),
        ("BlinkDurationMax", number(1.0)),
    ];
    let names = WAYS.map(|(_, name)| &*format!("Blink{name}Weight").leak());
    records.extend(names.into_iter().zip(weights.map(number)));
    records.extend(others);
    with_files_for(Purpose::Play, &[file(&BOT, records)], |files| {
        let bot = files.load(&BOT, &BOT_RECORDS, NAME);
        bursts(&bot).expect("it blinks")
    })
}

/// A bot that neither leaps nor blinks waits for its first leap and its first blink all the same, once in each life (`InitializeBot` 72840 to 72941 and 73000 to 73101 in `AB_M_BOT`). Nothing comes after
/// that, because only then it looks whether they are on (86628 and 86930). A conversion does not need to know about these.
#[test]
fn bots_without_leaps_and_blinks_wait_for_them() {
    let records = || {
        vec![
            ("MovementProfilesType", text("LEGACY")),
            ("GameVersion", number(2.0)),
            ("EnableBlink?", Value::Bool(false)),
            ("EnableLeap?", Value::Bool(false)),
            ("BlinkInterval", number(1.0)),
            ("BlinkChance", number(1.0)),
            ("LeapInterval", number(2.0)),
            ("LeapChance", number(1.0)),
        ]
    };
    let read = |purpose: Purpose| {
        with_files_for(purpose, &[file(&BOT, records())], |files| {
            bursts(&files.load(&BOT, &BOT_RECORDS, NAME))
        })
    };
    assert!(read(Purpose::Conversion).is_none());
    assert!(read(Purpose::Trial).is_none());
    let mut bursts = read(Purpose::Play).expect("it waits for both");
    let (sense, mut dice) = (
        Sense {
            ways: [0.0; 2],
            close: [false; 4],
        },
        Dice(1),
    );
    bursts.step(Moment::Spawn, sense, 0.0, &mut dice);
    let mut ended = Vec::new();
    for half in 1..=10 {
        let (over, _) = bursts.count_down(0.5);
        for number in (0..over.len()).filter(|number| over[*number]) {
            ended.push((half, number));
            let burst = bursts.step(Moment::Delay(number), sense, 0.0, &mut dice);
            assert!(!burst.jumps && burst.aim.is_none());
        }
    }
    assert_eq!(ended, [(2, 0), (4, 1)]);
    assert_eq!(bursts.ends(), [f64::INFINITY; 2]);
}

/// The game compares the whole name of how evenly a blink goes with its letters (`EqualEqual_StrStr`, 84043 to 84085 in `AB_M_BOT`), so one that only begins like `EASE IN`, or that has small letters, is an
/// even blink.
#[test]
fn blinks_know_the_whole_names_of_the_game() {
    let blink = |name: &'static str| {
        let others = vec![("BlinkInterpolationType", text(name))];
        format!("{:?}", blinker(&[1.0; 8], others))
    };
    assert_eq!(blink("EASE INWARDS"), blink("LINEAR"));
    assert_eq!(blink("ease in"), blink("LINEAR"));
    assert_ne!(blink("EASE IN"), blink("LINEAR"));
}
