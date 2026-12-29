//! Compares what weapons do with recordings of the game.

use crate::AIMBEAST;
use crate::common::engine::pull;
use crate::file::format::{StructArray, Tag, Value};
use crate::file::parts::{NamedValue, number, text};
use crate::file::presets::WEAPON_RECORDS;
use crate::file::schema::{CHARACTER, WEAPON};
use crate::read::player;
use crate::recorded::{
    NAME, Records, both, file, moving, read_bot, read_player, read_weapon, scenario, with_files,
    written,
};
use crate::weapon::read::{Stances, split_knockback};
use contracts::scenario::profiles::{Magazine, Slowdown, Spread, Weapon};
use geometry::maths::Maths;
use geometry::space::Point;
use support::recorded::{Finding, Row, Table, compare, compare_equal, compare_within, drawn};

/// Step of the game's time in the tables.
const STEP: f64 = 0.01;

/// Number of steps that a click lasts.
const CLICK: u32 = 2;

/// How long the tables look at a weapon.
const END: f64 = 2.0;

/// Bullets of the magazines in the tables about refills.
const SHOTS: f64 = 10.0;

/// Speed from which a player has the whole spread of a moving one, in the table about it.
const FASTEST: f64 = 500.0;

/// When a player holds the mouse button down.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Mouse {
    /// From the start until some step.
    Held(u32),
    /// For [`CLICK`], again and again after this number of steps.
    Clicked(u32),
}

impl Mouse {
    /// Reads a cell.
    fn read(cell: &str) -> Self {
        let mut numbers = cell.split(' ').filter_map(|word| word.parse().ok());
        match (cell.starts_with("clicked"), numbers.next()) {
            (true, Some(time)) => Self::Clicked(steps(time)),
            (false, Some(time)) => Self::Held(steps(time)),
            _ => Self::Held(u32::MAX),
        }
    }

    /// Tells whether the button goes down in this step.
    fn goes_down(self, step: u32) -> bool {
        match self {
            Self::Held(_) => step == 0,
            Self::Clicked(steps) => step.is_multiple_of(steps),
        }
    }

    /// Tells whether the button is down in this step.
    fn is_down(self, step: u32) -> bool {
        match self {
            Self::Held(end) => step <= end,
            Self::Clicked(steps) => step % steps <= CLICK,
        }
    }
}

/// Returns the number of steps that a time takes.
fn steps(time: f64) -> u32 {
    (time / STEP - 1e-6).ceil() as u32
}

/// Returns when a weapon shoots. A click can be too early after the last one that counts, even
/// after one during a reload. If the button is down when a reload ends, the weapon shoots at once.
fn shots(weapon: &Weapon, mouse: Mouse) -> Vec<f64> {
    let interval = steps(weapon.shot_interval);
    let size = weapon.magazine.map_or(f64::INFINITY, |it| it.shots);
    let reload = weapon.magazine.map_or(0, |it| steps(it.reload_time).max(1));
    let repeats = weapon.is_automatic && matches!(mouse, Mouse::Held(_));
    let [mut next_click, mut next_shot, mut full] = [0; 3];
    let mut left = size;
    let mut found = Vec::new();
    for step in 0..=steps(END) {
        let is_ready = step >= next_click;
        let clicks = is_ready && mouse.goes_down(step);
        if clicks {
            next_click = step + interval;
        }
        let goes_on = (step == full && step > next_click) || (repeats && step >= next_shot);
        let shoots = clicks || (is_ready && goes_on && mouse.is_down(step));
        if step < full || !shoots {
            continue;
        }
        found.push(f64::from(step) * STEP);
        next_shot = step + interval;
        if step == full {
            next_click = next_shot;
        }
        left -= 1.0;
        if left <= 0.0 {
            full = step + reload;
            left = size;
        }
    }
    found
}

/// A weapon shoots and reloads at the same times.
#[test]
fn weapons_shoot_at_the_same_times() {
    let settings = [
        "WeaponCategory",
        "FireRate",
        "InfiniteAmmo?",
        "AmmoCount",
        "ReloadTime",
        "ReloadTimeMax",
        "GameVersion",
    ];
    Table::read("aimbeast/shots").check(&[], 0, |row| {
        let weapon = read_weapon(row.records(&WEAPON, &settings)).value;
        let found = shots(&weapon, Mouse::read(row.text("the mouse is")));
        let times = row.text("times of the shots").split(' ');
        let expected: Vec<_> = times.filter_map(|time| time.parse().ok()).collect();
        compare_within(STEP / 2.0, &found, &expected)
    });
}

/// Reads a magazine with the settings of a row about refills.
fn magazine(row: &Row, shots: f64) -> Magazine {
    let mut records = row.records(
        &WEAPON,
        &[
            "RefillAmmoOnKill?",
            "RefillAmmoOnHit?",
            "RefillAmmoOnKillAmount",
            "RefillAmmoOnHitAmount",
        ],
    );
    records.push(("InfiniteAmmo?", Value::Bool(false)));
    records.push(("AmmoCount", number(shots)));
    let weapon = read_weapon(records).value;
    weapon.magazine.expect("it has a magazine")
}

/// A hit or a kill puts back as many bullets. Nothing is missing after a whole reload.
#[test]
fn hits_and_kills_put_bullets_back() {
    Table::read("aimbeast/refills").check(&[], 0, |row| {
        let magazine = magazine(row, SHOTS);
        let back = match row.text("event") {
            "kill" => magazine.shots_per_kill,
            _ => magazine.shots_per_hit,
        };
        let used = (row.number("used before") - back).max(0.0);
        let reloads = row.is_on("reloads") && back == 0.0;
        let later = if reloads { 0.0 } else { used };
        let expected = ["used at once", "used 1.2 s later"].map(|column| row.number(column));
        compare(&[used, later], &expected)
    });
}

/// The last shot of a magazine puts back as many bullets.
#[test]
fn last_bullets_come_back() {
    Table::read("aimbeast/last_bullets").check(&[], 0, |row| {
        let shots = row.number("AmmoCount");
        let magazine = magazine(row, shots);
        let for_kill = if row.is_on("the hit kills") {
            magazine.shots_per_kill
        } else {
            0.0
        };
        let used = (shots - magazine.shots_per_hit - for_kill).max(0.0);
        compare_equal(
            (used, used == shots),
            (row.number("used bullets"), row.is_on("reloads")),
        )
    });
}

/// A hit does the damage of the part that it hits, after it has slowed the bot down.
#[test]
fn hits_do_the_same() {
    Table::read("aimbeast/hits").check(&[], 0, |row| {
        let names = ["SlowEnemyOnHit?", "HeadDamage", "BodyDamage"];
        let mut records = row.records(&WEAPON, &names);
        records.push(("SlowEnemyOnHitAmount", number(0.25)));
        records.push(("SlowEnemyOnHitDuration", number(0.75)));
        let weapon = read_weapon(records).value;
        let is_head =
            [row.text("part that is hit"), row.text("name of the bone")].contains(&"head");
        let (part, factor, damage) = if is_head {
            ("head", 2, weapon.damage.head)
        } else {
            ("body", 1, weapon.damage.body)
        };
        let slows = match weapon.slowdown {
            Some(Slowdown::Steady { part, time }) => format!("slow {part} for {time} s, then "),
            _ => String::new(),
        };
        let found = if is_head || !row.is_on("OnlyHeadshot?") {
            format!("points of the {part} x {factor}, then {slows}damage {damage}")
        } else {
            "-".to_owned()
        };
        compare_equal(found.as_str(), row.text("what happens"))
    });
}

/// Returns the speed of a push from the middle of the world through a place.
fn push(place: Point, speed: f64) -> [f64; 3] {
    let [x, y, z] = place.axes();
    let length = x.hypotenuse(y).hypotenuse(z);
    [x, y, z].map(|axis| speed * axis / length)
}

/// Returns the added speed of a row, which is missing if nothing changes.
fn added_speed(row: &Row) -> Vec<f64> {
    let speed = row.numbers("added speed");
    if speed.is_empty() {
        vec![0.0; 3]
    } else {
        speed
    }
}

/// A hit pushes a bot equally hard along the shot.
#[test]
fn hits_push_bots() {
    Table::read("aimbeast/pushes").check(&[], 0, |row| {
        let mut player =
            read_player(row.records(&WEAPON, &["GroundKnockback", "AirKnockback"])).value;
        let parts = split_knockback(&mut player);
        let height = row.number("HeightFromGround of the bot");
        let ends = both(["HeightFromGroundMin", "HeightFromGroundMax"], height);
        let bot = read_bot(ends.into(), Vec::new()).value;
        let part = parts[usize::from(bot.character.knockback == 0.0)];
        let knockback = player.weapons[0].value.knockback.unwrap_or_default();
        let found = push(row.point("place of the hit"), knockback.ground * part);
        compare_within(1e-3, &found, &added_speed(row))
    });
}

/// A player who stands or runs has the same spread. Aiming, crouching and a lower speed change it
/// in a way that AimPort only reports.
#[test]
fn shots_have_the_same_spread() {
    Table::read("aimbeast/spread").check(&[], 51, |row| {
        let weapon = read_weapon(row.records(&WEAPON, &["Spread", "SpreadMoving"])).value;
        let speed = row.number("speed");
        let found = if row.is_on("aims") || row.is_on("crouches") {
            return Finding::NoRule;
        } else if speed == 0.0 {
            weapon.spread.standing
        } else if speed >= FASTEST {
            weapon.spread.moving
        } else {
            return Finding::NoRule;
        };
        compare(&[found], &[row.number("half angle in degrees")])
    });
}

/// Returns the spread of the game for a player with this speed, whose fastest one is `ceiling`. An empty range gives
/// its far end, as in `MapRangeClamped`.
fn spread_at(speed: f64, ceiling: f64, [standing, moving]: [f64; 2]) -> f64 {
    let part = if ceiling == 0.0 {
        f64::from(speed >= ceiling)
    } else {
        (speed / ceiling).clamp(0.0, 1.0)
    };
    standing + (moving - standing) * part
}

/// A player who cannot walk gets the spread of standing from a new file, and is read with the one that the game takes.
#[test]
fn still_players_have_one_spread() {
    let keys = ["Spread", "SpreadMoving"];
    let mut weapon = read_weapon(Vec::new()).value;
    let factor = AIMBEAST.weapon_write.spread_per_degree;
    weapon.spread = Spread {
        standing: 1.0,
        moving: 3.0,
    };
    let bot = read_bot(moving(), Vec::new()).value;
    let mut scenario = scenario(bot, weapon);
    let player = scenario.player.as_mut().expect("there is a player");
    player.value.character.movement.speed = 0.0;
    let new = written(&scenario, &WEAPON, &WEAPON_RECORDS);
    let spreads = keys.map(|key| new.number(key) / factor);
    assert_eq!(spread_at(0.0, 0.0, spreads), 1.0);
    let character = vec![("Weapon", text(NAME)), ("MovSpeed", number(0.0))];
    let records = vec![(keys[0], number(factor)), (keys[1], number(3.0 * factor))];
    let stances = Stances {
        aims: false,
        crouches: false,
    };
    let found = with_files(
        &[file(&CHARACTER, character), file(&WEAPON, records)],
        |files| player::read(NAME, stances, files),
    );
    let found = found.value.weapons[0].value.spread.standing;
    assert_eq!(found, spread_at(0.0, 0.0, [1.0, 3.0]));
}

/// A shot turns the view as far, and the turn goes back or stays.
#[test]
fn recoil_turns_the_view() {
    Table::read("aimbeast/recoil").check(&[], 18, |row| {
        if row.is_on("aims (factor 0.5)") || row.is_on("crouches (0.75") {
            return Finding::NoRule;
        }
        let mut records = row.records(&WEAPON, &["RecoilSpeed", "ResetRecoil?"]);
        records.push(("EnableRecoil?", Value::Bool(true)));
        let ends = [
            (
                "vertical",
                ["MinRecoilVerticalStrength", "MaxRecoilVerticalStrength"],
            ),
            (
                "horizontal",
                ["MinRecoilHorizontalStrength", "MaxRecoilHorizontalStrength"],
            ),
        ];
        for (column, names) in ends {
            let values = row.numbers(column);
            records.extend(
                names
                    .into_iter()
                    .zip(values)
                    .map(|(name, value)| (name, number(value))),
            );
        }
        let recoil = read_weapon(records).value.recoil.expect("it has recoil");
        let dice = row.number("answer of the dice");
        let [up, right] = [recoil.up, recoil.sideways].map(|range| drawn(range, dice));
        let stays = if recoil.returns { 0.0 } else { 1.0 };
        let columns = [
            "highest turn up",
            "widest turn to the right",
            "turn up after 2 s",
            "turn to the right after 2 s",
        ];
        let expected = columns.map(|column| row.number(column));
        compare(&[up, right, up * stays, right * stays], &expected)
    });
}

/// Returns the records of a weapon with a pattern whose points are in a cell.
fn patterned(cell: &str, kind: &'static str) -> Vec<NamedValue> {
    let points = cell.split(' ').map(turn_of);
    let points = points.map(|[x, y]| vec![Tag::point([x as f32, y as f32])]);
    let points = StructArray {
        name: "RecoilPattern".into(),
        array_index: 0,
        struct_name: "Vector2D".into(),
        guid: [0; 16],
        elements: points.collect(),
    };
    vec![
        ("RecoilType", text(kind)),
        ("RecoilPattern", Value::Structs(points)),
    ]
}

/// Reads two numbers with a comma between them.
fn turn_of(cell: &str) -> [f64; 2] {
    let (first, second) = cell.split_once(',').expect("there are two numbers");
    [first, second].map(|number| number.parse().expect("it is a number"))
}

/// The bullets of one shot fly to the same places and take as many rounds.
#[test]
fn bullets_fly_to_their_own_places() {
    Table::read("aimbeast/bullet_places").check(&[], 28, |row| {
        let pattern = row.text("RecoilPattern");
        if pattern == "-" || row.is_on("aims") || row.is_on("crouches") {
            return Finding::NoRule;
        }
        let names = ["WeaponCategory", "BulletsPerShot", "EnableRecoil?"];
        let mut records = row.records(&WEAPON, &names);
        records.extend(patterned(pattern, "PREDICTIVE (Multishot)"));
        let weapon = read_weapon(records).value;
        let places = weapon.aiming.places.iter();
        let mut found: Vec<_> = places.flat_map(|place| [place.up, place.right]).collect();
        let is_single = weapon.is_automatic && found.is_empty();
        let bullets = if is_single { 1.0 } else { weapon.bullets };
        found.resize(2 * bullets as usize, 0.0);
        found.push(bullets);
        let expected = row.text("up,right of each bullet").split(' ');
        let mut expected: Vec<_> = expected.flat_map(turn_of).collect();
        expected.push(row.number("used bullets"));
        compare_within(1e-3, &found, &expected)
    });
}

/// Shots in a row turn the view and fly off it in the same way, if every turn ends before the next
/// shot.
#[test]
fn patterns_turn_the_view() {
    Table::read("aimbeast/recoil_patterns").check(&[], 20, |row| {
        let interval = 60.0 / row.number("FireRate");
        let is_whole = 0.2 / row.number("RecoilSpeed") <= interval;
        let turns = row.text("view up,right").split(' ').map(turn_of);
        let turns: Vec<_> = turns.collect();
        let goes_back = turns[1][0] != 1.0;
        if !is_whole || goes_back {
            return Finding::NoRule;
        }
        let names = ["RecoilLoopRangeStart", "RecoilLoopRangeEnd", "RecoilSpeed"];
        let mut records = row.records(&WEAPON, &names);
        let kinds = ["PREDICTIVE", "PREDICTIVE (CSGO)"];
        let kind = kinds
            .into_iter()
            .find(|kind| *kind == row.text("RecoilType"));
        records.extend(patterned(
            row.text("RecoilPattern"),
            kind.expect("the kind is known"),
        ));
        records.push(("EnableRecoil?", Value::Bool(true)));
        let pattern = read_weapon(records).value.aiming.pattern;
        let pattern = pattern.expect("the weapon has a pattern");
        let mut index = 0;
        let [mut up, mut right] = [0.0; 2];
        let mut found = Vec::new();
        for _ in &turns {
            found.extend([up, right].map(|angle| angle * pattern.tracking));
            up += pattern.kicks[index].up;
            right += pattern.kicks[index].right;
            index += 1;
            if index == pattern.kicks.len() {
                index = pattern.restart;
            }
        }
        compare_within(2e-3, &found, turns.as_flattened())
    });
}

/// A projectile has the same size, speed, weight and explosion.
#[test]
fn projectiles_are_the_same() {
    let settings = [
        "ProjectileBulletRenderScale",
        "ProjectileVelocity",
        "ProjectileGravityScale",
        "ProjectileSplashRange",
    ];
    Table::read("aimbeast/projectile_sizes").check(&[], 0, |row| {
        let mut records = row.records(&WEAPON, &settings);
        records.push(("WeaponType", text("PROJECTILE")));
        let found = read_weapon(records).value.projectile.expect("it has one");
        let found = [
            found.radius,
            found.speed,
            found.gravity / pull(),
            found.explosion_radius,
        ];
        let columns = [
            "radius that hits",
            "first speed",
            "part of the gravity",
            "radius of the explosion",
        ];
        compare(&found, &columns.map(|column| row.number(column)))
    });
}

/// A projectile pushes a bot along its way, and only the place of the bot decides how hard.
/// Nothing in AimPort says that a push depends on the distance.
#[test]
fn projectiles_push_bots() {
    Table::read("aimbeast/projectile_pushes").check(&[], 16, |row| {
        if row.is_on("ProjectileScaleKnockbackForce?") {
            return Finding::NoRule;
        }
        let mut records = row.records(&WEAPON, &["GroundKnockback", "AirKnockback"]);
        records.push(("WeaponType", text("PROJECTILE")));
        let mut player = read_player(records).value;
        assert_eq!(split_knockback(&mut player), [1.0; 2]);
        let knockback = player.weapons[0].value.knockback.unwrap_or_default();
        let speed = if row.is_on("bot is on the ground") {
            knockback.ground
        } else {
            knockback.air
        };
        let found = push(row.point("place of the hit"), speed);
        compare_within(1e-3, &found, &added_speed(row))
    });
}
