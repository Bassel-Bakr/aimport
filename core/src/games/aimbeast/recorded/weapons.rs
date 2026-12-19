//! Compares what weapons do.

use super::*;
use crate::games::aimbeast::characters::split_knockback;
use crate::model::profiles::{Magazine, Slowdown};
use crate::model::space::Point;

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

/// Tells whether a weapon shoots more than twice in a row of the table about that, so that it has
/// reloaded.
fn shoots_often(row: &Row) -> bool {
    row.text("times of the shots").split(' ').count() > 2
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
    let known = [
        Known {
            reason: "aimport does not round the number of shots",
            has: |row| {
                shoots_often(row)
                    && row.number("AmmoCount") == 2.5
                    && row.number("FireRate") == 600.0
            },
        },
        Known {
            reason: "aimport does not know the longest time to reload",
            has: |row| {
                let ends = ["ReloadTime", "ReloadTimeMax"].map(|name| row.number(name));
                let is_fast =
                    row.number("FireRate") == 600.0 && row.text("WeaponCategory") == "FULL AUTO";
                row.number("GameVersion") >= 2.1
                    && ends[0] != ends[1]
                    && (is_fast || shoots_often(row))
            },
        },
    ];
    Table::read("aimbeast/shots").check(&known, 0, |row| {
        let weapon = read_weapon(row.records(&WEAPON, &settings)).value;
        let found = shots(&weapon, Mouse::read(row.text("the mouse is")));
        let times = row.text("times of the shots").split(' ');
        let expected: Vec<_> = times.filter_map(|time| time.parse().ok()).collect();
        compare_within(STEP / 2.0, &found, &expected)
    });
}

/// Name of the setting that fills a magazine after an event.
fn switch(event: &str) -> &'static str {
    match event {
        "kill" => "RefillAmmoOnKill?",
        _ => "RefillAmmoOnHit?",
    }
}

/// Tells whether an event puts back a number of bullets instead of all of them.
fn is_number(row: &Row, event: &str) -> bool {
    let number = match event {
        "kill" => "RefillAmmoOnKillAmount",
        _ => "RefillAmmoOnHitAmount",
    };
    !row.is_on(switch(event)) && row.number(number) > 0.0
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
    let known = [Known {
        reason: "aimport does not know the numbers without their switch",
        has: |row| is_number(row, row.text("event")),
    }];
    Table::read("aimbeast/refills").check(&known, 0, |row| {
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
    let known = [Known {
        reason: "aimport does not know the numbers without their switch",
        has: |row| {
            let fills = |event| row.is_on(switch(event));
            let kills = row.is_on("the hit kills");
            let is_full = fills("hit") || (kills && fills("kill"));
            !is_full && (is_number(row, "hit") || (kills && is_number(row, "kill")))
        },
    }];
    Table::read("aimbeast/last_bullets").check(&known, 0, |row| {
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
    let length = x.hypot(y).hypot(z);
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
    let known = [Known {
        reason: "a bot below its point is in the air, but aimport lets it stand. No known file has one",
        has: |row| {
            let names = ["GroundKnockback", "AirKnockback"].map(|name| row.number(name));
            row.number("HeightFromGround of the bot") < -0.5 && names[0] != names[1]
        },
    }];
    Table::read("aimbeast/pushes").check(&known, 0, |row| {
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
/// in a way that aimport only reports.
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

/// A projectile has the same size, speed, weight and explosion.
#[test]
fn projectiles_are_the_same() {
    let settings = [
        "ProjectileBulletRenderScale",
        "ProjectileVelocity",
        "ProjectileGravityScale",
        "ProjectileSplashRange",
    ];
    let known = [Known {
        reason: "aimport takes 10 cm for the radius of each one",
        has: |row| row.number("radius that hits") != 10.0,
    }];
    Table::read("aimbeast/projectile_sizes").check(&known, 0, |row| {
        let mut records = row.records(&WEAPON, &settings);
        records.push(("WeaponType", text("PROJECTILE")));
        let found = read_weapon(records).value.projectile.expect("it has one");
        let found = [
            found.radius,
            found.speed,
            found.gravity,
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

/// A projectile pushes a bot equally hard along its way. Nothing in aimport says that a push
/// depends on the distance.
#[test]
fn projectiles_push_bots() {
    let known = [Known {
        reason: "aimport does not let projectiles push",
        has: |row| {
            !row.is_on("ProjectileScaleKnockbackForce?") && row.text("added speed") != "0,0,0"
        },
    }];
    Table::read("aimbeast/projectile_pushes").check(&known, 16, |row| {
        if row.is_on("ProjectileScaleKnockbackForce?") {
            return Finding::NoRule;
        }
        let mut records = row.records(&WEAPON, &["GroundKnockback", "AirKnockback"]);
        records.push(("WeaponType", text("PROJECTILE")));
        let knockback = read_weapon(records).value.knockback.unwrap_or_default();
        let speed = if row.is_on("bot is on the ground") {
            knockback.ground
        } else {
            knockback.air
        };
        let found = push(row.point("place of the hit"), speed);
        compare_within(1e-3, &found, &added_speed(row))
    });
}
