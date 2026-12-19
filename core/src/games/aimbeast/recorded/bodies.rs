//! Compares the bodies of bots, their health, and how they fall and crouch.

use super::*;
use crate::games::recorded::shown;
use crate::model::profiles::{AirJumps, Crouching, Held, Jumps, Shape, Slowdown};

/// Half the width of every part of a body with the scale 1.
const HALF_PART: f64 = 50.0;

/// Half the length of the straight part that a ball has in the game, because it is a capsule.
const BALL_REST: f64 = 1.0;

/// Highest damage of a hit that the table about lives has.
const DAMAGE: f64 = 40.0;

/// Speed of the bots in the tables.
const SPEED: f64 = 1000.0;

/// Speed up of the jumps that events make in the tables.
const JUMP: f64 = 700.0;

/// Names of the event that gives a bot its whole speed.
const WHOLE_SPEED: &str = "ON SPAWN SPEED UP/DOWN";

/// Last second of the table about health.
const END: f64 = 4.0;

/// Step of the time in that table.
const STEP: f64 = 0.02;

/// Time after a hit in which a bot gains no health.
const PAUSE: f64 = 0.25;

/// Number of tries to crouch for a mean time.
const TRIES: usize = 400_000;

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

/// A body has the same size, and so does its head. Its target is as high above the point where it
/// appears. aimport takes the mean of random sizes.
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
        let mut sizes = vec![hitbox.radius, hitbox.height / 2.0 + rest, above - middle];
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

/// Hits take the same health away, and it comes back equally fast in the steps of the setting.
/// aimport does not say that none comes back for [`PAUSE`] after a hit.
#[test]
fn health_changes_the_same_way() {
    let known = [Known {
        reason: "a bot with a negative gain keeps its health in aimport. No known file has one",
        has: |row| {
            row.numbers("HealthRegenAmount")
                .first()
                .is_some_and(|gain| *gain < 0.0)
        },
    }];
    Table::read("aimbeast/health").check(&known, 0, |row| {
        let mut records = row.records(&BOT, &["Health", "Invincible?"]);
        let gain = row.numbers("HealthRegenAmount");
        if let [amount, interval] = gain[..] {
            records.push(("EnableHealthRegen?", Value::Bool(true)));
            records.push(("HealthRegenAmount", number(amount)));
            records.push(("HealthRegenInterval", number(interval)));
        }
        let bot = read_bot(records, Vec::new()).value.character;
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
                && time > last_hit + PAUSE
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

/// A bot with a life time is gone after the same time. In the model it loses its health until
/// then, so that a hit makes it go away earlier, which a row does not say.
#[test]
fn life_times_are_the_same() {
    let known = [Known {
        reason: "a life time of 0 or less never ends in aimport. No known file has one",
        has: |row| {
            row.is_on("LifeTime?") && row.number("LifeTime") <= 0.0 && !row.is_on("is hit once")
        },
    }];
    Table::read("aimbeast/lifetimes").check(&known, 4, |row| {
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

/// A new bot always has its whole speed when it appears again. Only a slow-down can change it
/// before, because no new bot has an event that makes it faster.
#[test]
fn bots_appear_with_their_whole_speed() {
    let is_reset = new_events(false, true) == WHOLE_SPEED;
    Table::read("aimbeast/lives").check(&[], 18, |row| {
        let has_event = is_slowed(row) && is_reset;
        let is_faster = row.text("what happened before").contains("doubled");
        if is_faster || row.is_on("has an event") != has_event {
            return Finding::NoRule;
        }
        compare(&[SPEED], &[row.number("MaxWalkSpeed")])
    });
}

/// The events of a new bot that jumps in the air and those that give it its whole speed work
/// together.
#[test]
fn events_at_the_start_work_together() {
    Table::read("aimbeast/second_lives").check(&[], 6, |row| {
        let names = row.text("its events").trim_start_matches('-');
        let jumps = names.contains("JUMP");
        let slows = row.is_on("the hit that killed it slowed it down");
        if names != new_events(jumps, slows) {
            return Finding::NoRule;
        }
        let pushes = if jumps { vec![JUMP] } else { Vec::new() };
        let expected = [vec![row.number("MaxWalkSpeed")], row.numbers("pushes up")];
        compare(&[vec![SPEED], pushes].concat(), &expected.concat())
    });
}

/// Returns the names of the events of a new bot, which may jump in the air, and which hits may slow
/// down.
fn new_events(jumps: bool, slows: bool) -> String {
    let mut bot = read_bot(moving(), Vec::new()).value;
    bot.character.health = 100.0;
    if jumps {
        bot.character.movement.gravity = 1.0;
        bot.character.movement.air_jumps = Some(AirJumps {
            count: 3,
            speed: JUMP / 2.0,
        });
        bot.patterns[0].value.jumps = Some(Jumps {
            interval: Range::new(0.1, 0.1),
            held: Held::ByChance(0.2),
        });
    }
    let mut weapon = read_weapon(Vec::new()).value;
    weapon.damage.body = DAMAGE;
    weapon.slowdown = slows.then_some(Slowdown::Steady {
        part: 0.5,
        time: 0.2,
    });
    let bot = written(&scenario(bot, weapon), &BOT, &BOT_RECORDS);
    let count = if bot.flag("EnableEvents?") {
        bot.number("EventsCount") as usize
    } else {
        0
    };
    let names = (1..=count).map(|number| {
        let names = ["Trigger", "Triggered"].map(|key| bot.text(&format!("Event{key}_{number}")));
        names.join(" ")
    });
    names.collect::<Vec<_>>().join(", ")
}

/// Tells whether a hit has slowed a bot down in its last life.
fn is_slowed(row: &Row) -> bool {
    row.text("what happened before").contains("slow")
}

/// A bot falls at most as fast. aimport reports that a drag only slows it down gradually.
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
        if row.number("TerminalVelocityDrag") > 0.0 && found != before {
            return Finding::NoRule;
        }
        compare(&[300.0, -20.0, found], &row.numbers("speed after"))
    });
}

/// Returns the records of a capsule with the settings of a row for crouching.
fn croucher(row: &Row) -> Vec<NamedValue> {
    let mut records = moving();
    records.push(("BotType", text("CAPSULE")));
    records.extend(both(
        ["CapsuleHeightMin", "CapsuleHeightMax"],
        row.number("CapsuleHeight"),
    ));
    if let [height, speed] = row.numbers("own height and speed")[..] {
        records.extend([
            ("OverrideCrouchHeightM?", Value::Bool(true)),
            ("OverrideCrouchHeight", number(height)),
            ("OverrideCrouchSpeedM?", Value::Bool(true)),
            ("OverrideCrouchSpeed", number(speed)),
        ]);
    }
    records
}

/// A bot that crouches is as high and as fast. aimport does not say that going down and up takes a
/// moment.
#[test]
fn crouching_bots_have_the_same_size() {
    let names = ["CrouchHeightMultiplier", "CrouchSpeedMultiplier"];
    Table::read("aimbeast/crouch_shape").check(&[], 154, |row| {
        let time = row.number("second");
        let is_down = (0.75..=1.5).contains(&time);
        if !is_down && (0.5..1.75).contains(&time) && time != 0.5 {
            return Finding::NoRule;
        }
        let mut profile = row.records(&MOVEMENT, &names);
        profile.extend([
            ("CanCrouch?", Value::Bool(true)),
            ("CrouchTimer", number(0.5)),
            ("CrouchChance", number(0.5)),
        ]);
        let bot = read_bot(croucher(row), profile).value;
        let crouching = bot.patterns[0].value.crouching.filter(|_| is_down);
        let [height, speed] = crouching.map_or([1.0; 2], |it| [it.height, it.speed]);
        let half = bot.character.hitbox.height * height / 2.0;
        let columns = ["half of its height", "MaxWalkSpeed"];
        let expected = columns.map(|column| row.number(column));
        compare_within(1e-3, &[half, SPEED * speed], &expected)
    });
}

/// Returns when a bot goes down and up for the answers of the dice: it tries after each time, and
/// a success starts the time that it stays down anew.
fn moves(timer: f64, time: f64, answers: impl IntoIterator<Item = bool>) -> Vec<[f64; 2]> {
    let mut found: Vec<[f64; 2]> = Vec::new();
    for (number, _) in (1..).zip(answers).filter(|(_, answer)| *answer) {
        let now = f64::from(number) * timer;
        match found.last_mut() {
            Some([_, up]) if now < *up + 1e-6 => *up = now + time,
            _ => found.push([now, now + time]),
        }
    }
    found
}

/// Reads how a bot of some type crouches with these settings.
fn crouching(kind: &str, can: bool, [timer, time, chance]: [f64; 3]) -> Option<Crouching> {
    let mut bot = moving();
    bot.push(("BotType", text(kind)));
    let mut profile = vec![
        ("CanCrouch?", Value::Bool(can)),
        ("CrouchTimer", number(timer)),
        ("CrouchChance", number(chance)),
    ];
    profile.extend(both(["CrouchTimeMin", "CrouchTimeMax"], time));
    read_bot(bot, profile).value.patterns[0].value.crouching
}

/// A bot goes down and up as [`moves`] says, and aimport has the mean times of that.
#[test]
fn bots_crouch_as_long() {
    Table::read("aimbeast/crouch_times").check(&[], 0, |row| {
        let (timer, kind) = row
            .text("CrouchTimer")
            .split_once(" for ")
            .unwrap_or_default();
        let time = row.number("CrouchTimeMin");
        if !kind.is_empty() {
            let (kind, can) = kind.split_once(", CanCrouch? ").expect("the cell has both");
            let timer = timer.parse().expect("the cell starts with a number");
            let tries = crouching(kind, can == "yes", [timer, time, 0.5]).is_some();
            let found = if tries { "tries" } else { "never tries" };
            return compare_equal(found, row.text("moves"));
        }
        let timer = row.number("CrouchTimer");
        let answers = row
            .text("answers of the dice")
            .chars()
            .map(|answer| answer == 'y');
        let found = moves(timer, time, answers);
        let found = found.iter().flat_map(|[down, up]| [*down, *up]);
        let words = row.text("moves").split(' ');
        let expected: Vec<f64> = words.filter_map(|word| word.parse().ok()).collect();
        let finding = compare_within(1e-3, &found.collect::<Vec<_>>(), &expected);
        if finding == Finding::Same {
            mean_times(timer, time)
        } else {
            finding
        }
    });
}

/// Compares the mean times of many tries with those of aimport.
fn mean_times(timer: f64, time: f64) -> Finding {
    let chance = 0.3;
    let mut seed = 1_u32;
    let answers = std::iter::repeat_with(move || {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        f64::from(seed) / f64::from(u32::MAX) < chance
    });
    let found = moves(timer, time, answers.take(TRIES));
    let count = found.len() as f64;
    let down = found.iter().map(|[down, up]| up - down).sum::<f64>() / count;
    let all = (found[found.len() - 1][1] - found[0][0]) / count;
    let Some(Crouching {
        interval,
        held: Held::ByChance(share),
        ..
    }) = crouching("CAPSULE", true, [timer, time, chance])
    else {
        return Finding::Different("it does not crouch".to_owned());
    };
    let interval = interval.mean();
    let own = [
        interval / (1.0 - share),
        interval / (1.0 - share) + interval / share,
    ];
    compare_within(0.02 * all, &own, &[down, all])
}
