//! Compares the bodies of bots, their health and their falls with recordings of the game.

use crate::body::read::{build, hitbox};
use crate::common::bodies::mover;
use crate::file::format::Value;
use crate::file::parts::{NamedValue, number, text};
use crate::file::presets::BOT_RECORDS;
use crate::file::schema::BOT;
use crate::recorded::{NAME, Records, check_report, file, read_bot, read_bots, record, with_files};
use contracts::scenario::profiles::Shape;
use support::recorded::{Finding, Table, compare, compare_equal, compare_within, drawn, shown};

/// Half the width of every part of a body with the scale 1.
const HALF_PART: f64 = 50.0;

/// Half the length of the straight part that a ball has in the game, because it is a capsule.
const BALL_REST: f64 = 1.0;

/// Last second of the table about health.
const END: f64 = 4.0;

/// Step of the time in that table.
const STEP: f64 = 0.02;

/// Returns the records in a cell such as `Health=1;LifeTime=2`.
fn listed(cell: &str) -> Vec<NamedValue> {
    let pairs = cell.split(';').filter_map(|pair| pair.split_once('='));
    let records = pairs.map(|(name, value)| {
        let mut known = BOT_RECORDS.iter().map(|(known, _)| *known);
        let name = known.find(|known| *known == name);
        record(&BOT, name.expect("the setting is known"), value)
    });
    records.collect()
}

/// Chance decides how large the head of a capsule is between its own two ends, if the switch for that is on and somebody sees the head (`LoadBotModel` 2488 and 8884 in `AB_M_BOT`).
#[test]
fn random_capsules_have_random_heads() {
    let heads = |is_random: bool, is_hidden: bool| {
        let records = vec![
            ("BotType", text("CAPSULE")),
            ("CapsuleRandomDimensions?", Value::Bool(is_random)),
            ("CapsuleHideHead?", Value::Bool(is_hidden)),
            ("CapsuleHeadRadiusMin", number(0.5)),
            ("CapsuleHeadRadiusMax", number(1.5)),
        ];
        with_files(&[file(&BOT, records)], |files| {
            let bot = files.load(&BOT, &BOT_RECORDS, NAME);
            let hitbox = hitbox(&bot, &mut Vec::new());
            build(&bot, &hitbox).head
        })
    };
    let head = heads(true, false).expect("it is random");
    assert!((head.min - 0.5).abs() < 1e-9 && (head.max - 1.5).abs() < 1e-9);
    assert_eq!([heads(false, false), heads(true, true)], [None; 2]);
}

/// Only a human moves with a capsule that has another size than its body (`LoadBotModel` 3507 to 3591 in `AB_M_BOT`).
#[test]
fn humans_move_with_their_own_capsule() {
    let capsule = |kind: &'static str| {
        let records = vec![("BotType", text(kind)), ("HumanBodyScaleMin", number(1.5))];
        with_files(&[file(&BOT, records)], |files| {
            let bot = files.load(&BOT, &BOT_RECORDS, NAME);
            let hitbox = hitbox(&bot, &mut Vec::new());
            build(&bot, &hitbox).capsule
        })
    };
    let [radius, half] = capsule("Human").expect("it has its own");
    assert!((radius - 67.5).abs() < 1e-9 && (half - 135.0).abs() < 1e-9);
    assert_eq!(["SPHERE", "CAPSULE", "BOX"].map(capsule), [None; 3]);
}

/// A body has the same size, and so does its head. Its target is as high above the point where it
/// appears. AimPort takes the mean of random sizes.
#[test]
fn bodies_have_the_same_size() {
    Table::read("aimbeast/body").check(&[], 8, |row| {
        let kind = row.text("BotType");
        let part = row.text("part between the ends").parse();
        let cell = row.text("other settings");
        let is_random = cell.contains("Dimensions?=1") || cell.contains("Radius?=1");
        if is_random && part != Ok(0.5) {
            return Finding::NoRule;
        }
        let mut records = row.records(&BOT, &["BotType"]);
        records.extend(listed(cell));
        let found = read_bots(records, Vec::new());
        let hitbox = &found.kinds[0]
            .profile
            .as_ref()
            .expect("it is there")
            .value
            .character
            .hitbox;
        let is_ball = kind == "CAPSULE" && hitbox.shape == Shape::Sphere;
        let rest = if is_ball { BALL_REST } else { 0.0 };
        let above = drawn(found.needs[0].1.height.above, part.unwrap_or(0.5));
        let middle = if kind == "HUMAN" {
            hitbox.height / 2.0
        } else {
            0.0
        };
        let [moving_radius, moving_half] = mover(kind == "HUMAN", hitbox);
        let mut sizes = vec![moving_radius, moving_half + rest, above - middle];
        let [width, length, height] = row.point("scale of the ball").axes();
        let radius = match kind {
            "BOX" => f64::midpoint(width, length) * HALF_PART,
            _ => row.number("radius of the moving capsule"),
        };
        let half = match kind {
            "BOX" => height * HALF_PART,
            _ => row.number("half of its height"),
        };
        let mut expected = vec![radius, half, row.numbers("its place above the middle")[2]];
        if kind == "HUMAN" {
            return compare_within(1e-3, &sizes, &expected);
        }
        if let Some(head) = hitbox.head {
            sizes.extend([head.radius, head.offset - head.radius - rest]);
            let [ends, place] = ["scale of the capsule's two ends", "place of the head"];
            let gap = row.numbers(place)[2] * row.numbers(ends)[2];
            expected.extend([row.numbers("scale of the head")[0] * HALF_PART, gap]);
        }
        if hitbox.head.is_some() != row.is_on("head is there") {
            return Finding::Different("only one of them has a head".to_owned());
        }
        compare_within(1e-3, &sizes, &expected)
    });
}

/// Hits take the same health away, and it comes back equally fast in the steps of the setting, but
/// not in the pause after a hit. A gain below 0 takes health away after a hit, which is reported.
#[test]
fn health_changes_the_same_way() {
    Table::read("aimbeast/health").check(&[], 0, |row| {
        let mut records = row.records(&BOT, &["Health", "Invincible?"]);
        let gain = row.numbers("HealthRegenAmount");
        if let [amount, interval] = gain[..] {
            records.push(("EnableHealthRegen?", Value::Bool(true)));
            records.push(("HealthRegenAmount", number(amount)));
            records.push(("HealthRegenInterval", number(interval)));
        }
        let bot = read_bot(records, Vec::new());
        if gain.first().is_some_and(|gain| *gain < 0.0) {
            return check_report(&bot.caveats, "loses more and more health");
        }
        let bot = bot.value.character;
        let interval = gain.get(1).copied().unwrap_or(END);
        let hits = row.numbers("times of the hits");
        let damage = if bot.invincible {
            0.0
        } else {
            row.number("damage of a hit")
        };
        let [mut health, mut last_hit] = [bot.health, f64::NEG_INFINITY];
        let mut found = Vec::new();
        for step in 1..=(END / STEP).round() as u32 {
            let time = f64::from(step) * STEP;
            let happens = |other: f64| (time - other).abs() < STEP / 2.0;
            let gained = (health + bot.regeneration * interval).min(bot.health);
            if happens((time / interval).round() * interval)
                && (gained - health).abs() > 1e-6
                && time > last_hit + bot.hit_pause
            {
                health = gained;
                found.push(format!("{time:.2}:{}", shown(health)));
            }
            if hits.iter().copied().any(happens) {
                health -= damage;
                last_hit = time;
                found.push(format!("{time:.2}:{} (hit)", shown(health)));
            }
            if health <= 0.0 {
                break;
            }
        }
        compare_equal(
            (found.join(" ").as_str(), health <= 0.0),
            (row.text("changes of the health"), row.is_on("is gone")),
        )
    });
}

/// A bot with a life time is gone after the same time. In the neutral scenario it loses its health until
/// then, so that a hit makes it go away earlier, which a row does not say.
#[test]
fn life_times_are_the_same() {
    Table::read("aimbeast/lifetimes").check(&[], 4, |row| {
        let bot = read_bot(row.records(&BOT, &["LifeTime?", "LifeTime"]), Vec::new()).value;
        if row.is_on("LifeTime?") && row.is_on("is hit once") {
            return Finding::NoRule;
        }
        let loss = -bot.character.regeneration;
        let found = if loss > 0.0 {
            bot.character.health / loss
        } else {
            0.0
        };
        compare(&[found], &[row.number("second in which it is gone")])
    });
}

/// A bot falls at most as fast. AimPort reports that a drag only slows it down gradually.
#[test]
fn bots_fall_as_fast() {
    let settings = [
        "LimitTerminalVelocity?",
        "TerminalVelocity",
        "TerminalVelocityDrag",
    ];
    Table::read("aimbeast/falls").check(&[], 12, |row| {
        let bot = read_bot(row.records(&BOT, &settings), Vec::new()).value;
        let before = row.number("speed up before");
        let limit = bot.character.movement.fall_speed;
        let found = limit.map_or(before, |limit| before.max(-limit));
        let is_braked = row.number("TerminalVelocityDrag") > 0.0 && limit.is_some();
        if is_braked && -before > row.number("TerminalVelocity") {
            return Finding::NoRule;
        }
        compare(&[300.0, -20.0, found], &row.numbers("speed after"))
    });
}
