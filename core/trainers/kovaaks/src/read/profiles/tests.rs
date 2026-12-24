//! Compares the profiles with what KovaaKs' own functions return.

use super::*;
use crate::Kovaaks;
use crate::file::kinds::{CHARACTER, DODGE};
use crate::read::characters;
use crate::recorded::{
    Cells, Finding, Known, Row, Table, compare, compare_equal, compare_within, drawn, shown,
};
use contracts::model::Scenario;
use contracts::model::profiles::{Bot, ClearView};
use contracts::trainer::{Trainer, find_nothing};
use geometry::space::Point;

/// Highest angle of the spread in the game.
const WIDEST: f64 = 360.0;

/// Shortest time in seconds until a bot in the game reacts to a hit.
const SHORTEST_DELAY: f64 = 0.001;

/// Reads a weapon from the settings of a row and some others.
fn weapon(row: &Row, others: &[(&str, &str)]) -> Sourced<Weapon> {
    let sections = [row.section(&WEAPON, others)];
    let profiles = Profiles::new(&sections);
    super::weapon(&profiles, "", &[], &profiles.character(""))
}

/// Reads a scenario with one bot that has the same character as the player.
fn scenario(top: &str, bot: &str, character: &str) -> Scenario {
    let text = format!(
        "PlayerProfile=Me\nAddedBots=A.bot\nMapName=Box.map\n{top}\n\
         [Bot Profile]\nName=A\nCharacterProfile=Me\n{bot}\n\
         [Character Profile]\nName=Me\n{character}\n[Map Data]\nreflex map version 8"
    );
    let found = Kovaaks.read(text.as_bytes(), "File", &find_nothing);
    found.expect("the scenario is valid").0
}

/// Returns the bot of such a scenario.
fn bot(scenario: &Scenario) -> &Bot {
    let bot = scenario.bots.value.kinds[0].profile.as_ref();
    &bot.expect("the bot is there").value
}

/// The spread of the first shot and after many shots is as in the game. The table has about 60
/// frames in a second, and a whole number of them between two shots.
#[test]
fn spread_grows_with_each_shot() {
    Table::read("c003_spread_shots").check(&[], 0, |row| {
        let growth = Growth::read(row.text("growth"));
        let angles = row.numbers("angles");
        let pause = row.number("TimeBetweenShots");
        let frame = pause / (pause * 60.0).round().max(1.0);
        let last = growth.last(pause, frame);
        compare(&[growth.first(), last], &[angles[0], angles[7]])
    });
}

/// The player stands or moves with full speed, and shoots without aiming down the sight.
#[test]
fn spread_depends_on_the_speed() {
    let negative = Known {
        reason: "no file has a largest angle below 0, with which the moving spread does not count",
        has: |row| row.numbers("moving spread")[3] < 0.0 && row.number("speed") == 1000.0,
    };
    Table::read("c006_spread_choice").check(&[negative], 310, |row| {
        let keys = [
            ("SpreadSSH", row.text("standing spread")),
            ("SpreadMSH", row.text("moving spread")),
        ];
        let spread = weapon(row, &keys).value.spread;
        let speed = row.number("speed");
        let used = match row.text("setting") {
            "SH" if speed == 0.0 => spread.standing,
            "SH" if speed == row.number("MaxSpeed") => spread.moving,
            _ => return Finding::NoRule,
        };
        let counts = [("SpreadSSH", row.text("spread that counts"))];
        compare(&[used], &[weapon(row, &counts).value.spread.standing])
    });
}

/// The angle of the spread is the radius of a circle or half the side of a square.
#[test]
fn spread_is_round_or_square() {
    Table::read("c006_spread_place").check(&[], 0, |row| {
        let is_circle = row.text("CircularSpread") == "circle";
        let angle = row.text("angle");
        let spread = format!("0,0,{angle},{angle}");
        let keys = [
            ("CircularSpread", if is_circle { "true" } else { "false" }),
            ("SpreadSSH", &spread),
        ];
        let weapon = weapon(row, &keys);
        let radius = weapon.value.spread.standing.min(WIDEST);
        let [up, aside] = ["degrees up", "degrees aside"].map(|key| row.number(key));
        let dice = row.dice();
        let is_square = weapon.caveats.iter().any(|it| it.contains("a square"));
        if is_circle {
            compare(&[radius * dice[0]], &[up.hypot(aside)])
        } else if is_square == (radius > 0.0) {
            let side = |dice: f64| radius * (2.0 * dice - 1.0);
            compare(&[side(dice[2]), side(dice[1])], &[up, aside])
        } else {
            Finding::Different("the square is not mentioned".to_owned())
        }
    });
}

/// One shot turns the view by the recoil, and the view stays there or goes back.
#[test]
fn recoil_turns_the_view() {
    Table::read("c005_recoil").check(&[], 138, |row| {
        let factor = match [row.text("shot"), row.text("stance")] {
            ["first", "stands"] => row.number("FirstShotRecoilMult"),
            [_, "aims"] => row.number("RecoilADSScale") * row.number("FirstShotRecoilMult"),
            [_, "crouched"] => row.number("RecoilCrouchScale") * row.number("FirstShotRecoilMult"),
            _ => 1.0,
        };
        let is_charged = row.text("charge") != "-" && row.number("charge") != 1.0;
        if factor != 1.0 || is_charged {
            return Finding::NoRule;
        }
        let recoil = weapon(row, &[("TimeBetweenShots", "100")]).value.recoil;
        let [up, aside] = recoil.map_or([Range::default(); 2], |it| [it.up, it.sideways]);
        let dice = row.dice();
        let [peak, end] = ["at the peak", "at the end"]
            .map(|place| ["up", "aside"].map(|way| row.number(&format!("degrees {way} {place}"))));
        let returns = recoil.is_some_and(|it| it.returns);
        let goes_back = end[0].hypot(end[1]) < peak[0].hypot(peak[1]);
        if returns != goes_back && peak != [0.0; 2] {
            return Finding::Different(format!("returns: {returns}"));
        }
        compare(&[drawn(up, dice[0]), drawn(aside, dice[1])], &peak)
    });
}

/// The view moves by the same angle with each shot of a row, if no shot comes too early for that.
/// On its way back, it misses the part of the last frame.
#[test]
fn recoil_adds_up() {
    let cut = Known {
        reason: "a new shot stops the way back of the last kick, but with the installed weapons \
                 only if the player clicks as fast as they can shoot",
        has: |row| {
            let whole = row.number("TimeToRecoilPeak") + row.number("TimeToRecoilReset");
            row.text("RecoilAutoReset") == "true" && row.number("TimeBetweenShots") < whole
        },
    };
    Table::read("c005_recoil_shots").check(&[cut], 0, |row| {
        let recoil = weapon(row, &[]).value.recoil.expect("there is some");
        let shots = ["after shot 3", "after shot 10"].map(|shot| row.numbers(shot));
        let turns = [0, 1].map(|axis| (shots[1][axis] - shots[0][axis]) / 7.0);
        let kicks = [recoil.up.mean(), recoil.sideways.mean()];
        let frame = row.number("frames a second").recip() / row.number("TimeToRecoilReset");
        if recoil.returns {
            compare_within(kicks[0] * frame * 1.001, &[0.0; 2], &turns)
        } else {
            compare(&kicks, &turns)
        }
    });
}

/// A hit pushes its target away from the shooter.
#[test]
fn hits_push_their_target() {
    Table::read("c009_push").check(&[], 0, |row| {
        let weapon = [
            ("DamagePerShot", row.text("damage")),
            ("KnockbackFactor", row.text("KnockbackFactor of the weapon")),
        ];
        let body = [(
            "DamageKnockbackFactor",
            row.text("DamageKnockbackFactor of the target"),
        )];
        let body = body.into_iter().filter(|(_, factor)| *factor != "-");
        let body = characters::read(
            "",
            &row.settings(&CHARACTER, &body.collect::<Vec<_>>()),
            false,
        );
        let push = knockback(&row.settings(&WEAPON, &weapon)).map_or(0.0, |push| push.ground);
        let push = row.point("from the source").unit() * (push * body.knockback);
        compare(&push.axes(), &row.numbers("change of the velocity"))
    });
}

/// A bot reacts to the hits of a row as often and as late as in the game.
#[test]
fn bots_react_to_hits() {
    Table::read("c014_hits").check(&[], 0, |row| {
        let toggles = [("ToggleLeftRight", "true"), ("ToggleForwardBack", "true")];
        let reaction = reaction(&row.settings(&DODGE, &toggles));
        let expected: Vec<_> = row.text("steps").split(" | ").collect();
        match reaction {
            Some(reaction) => compare_equal(steps(reaction, row), expected.join(" | ")),
            None if expected.iter().any(|step| step.contains("react")) => {
                Finding::Different("it never reacts".to_owned())
            }
            None => Finding::Same,
        }
    });
}

/// Says what five hits in a row do to a bot with this reaction. Before the last one, the cooldown
/// ends if there is one.
fn steps(reaction: Reaction, row: &Row) -> String {
    let dice = row.dice();
    let delay = drawn(reaction.delay, dice[1]).max(SHORTEST_DELAY);
    let start = if dice[0] > 1.0 - reaction.chance {
        let cooldown = shown(reaction.cooldown);
        format!("cooldown {cooldown}, react in {} (sum 0)", shown(delay))
    } else {
        format!("cooldown {} (sum 0)", shown(reaction.cooldown))
    };
    let mut sum = 0.0;
    let mut is_cooling = false;
    let mut steps = Vec::new();
    for hit in 1..=5 {
        if hit == 5 && is_cooling {
            is_cooling = false;
            steps.push("cooldown over".to_owned());
        }
        if is_cooling {
            steps.push("nothing (sum 0)".to_owned());
            continue;
        }
        sum += row.number("damage of a hit");
        is_cooling = sum >= reaction.damage;
        steps.push(if is_cooling {
            sum = 0.0;
            start.clone()
        } else {
            let memory = shown(reaction.memory);
            format!("forget in {memory} (sum {})", shown(sum))
        });
    }
    steps.join(" | ")
}

/// Only one of the switches decides what a bot does after a hit.
#[test]
fn one_switch_decides_the_reaction() {
    Table::read("c014_reaction").check(&[], 0, |row| {
        let strafes = match row.text("TargetStrafeOverride") {
            "0" => "Ignore",
            "1" => "Mimic",
            "2" => "Oppose",
            _ => "Other",
        };
        let keys = [
            ("TargetStrafeOverride", strafes),
            ("ToggleLeftRight", "true"),
            ("ToggleForwardBack", "true"),
        ];
        let found = match change_by_hits(&row.settings(&DODGE, &keys)) {
            Some(Change::Sideways) => "turns left or right",
            Some(Change::Forward) => "turns ahead or back",
            Some(Change::Pattern) => "another profile",
            Some(Change::Unfollow) => "another profile without mimicking",
            None => "nothing",
        };
        let happens = row.text("what happens").split(',').next();
        compare_equal(found, happens.unwrap_or_default())
    });
}

/// A hit only slows down its target if both factors are below 1. One that is dead or in the same
/// team does not matter here.
#[test]
fn hits_slow_down_by_two_factors() {
    Table::read("c017_tag").check(&[], 117, |row| {
        let [shooter, target] =
            ["team of the shooter", "team of the target"].map(|it| row.number(it));
        if row.number("health") <= 0.0 || (shooter == target && shooter != 0.0) {
            return Finding::NoRule;
        }
        let found = match slowdown(&row.settings(&WEAPON, &[])) {
            Some(Slowdown::Gradual {
                factor,
                least,
                time,
            }) => vec![time, factor, least],
            _ => vec![0.0; 3],
        };
        let sent = ["sent duration", "sent hit factor", "sent max factor"];
        compare(&found, &sent.map(|key| row.number(key)))
    });
}

/// Hits on a bot count unless it is in the player's team or says no.
#[test]
fn hits_on_mates_do_not_count() {
    Table::read("c020_scoring").check(&[], 0, |row| {
        let [player, bots] = ["team of the shooter", "team of the bot"].map(|key| row.text(key));
        let top = format!("PlayerTeam={player}\nBotTeams={bots}");
        let keys = ["DisableScoring", "Untargetable"].map(|key| format!("{key}={}", row.text(key)));
        let scenario = scenario(&top, &keys.join("\n"), "");
        compare_equal(bot(&scenario).scores, row.number("hits counted") == 1.0)
    });
}

/// A switch of the scenario or of the character makes the player or a bot invincible. Nothing is
/// known here about the switches for damage by the own team, or about negative damage.
#[test]
fn switches_make_invincible() {
    Table::read("damage").check(&[], 40, |row| {
        let switch = row.text("switch of the target");
        if row.number("damage") < 0.0 || switch.starts_with("Block") {
            return Finding::NoRule;
        }
        let is_player = row.text("target") == "player";
        let key = if is_player {
            "InvinciblePlayer"
        } else {
            "InvincibleBots"
        };
        let top = match row.text("InvinciblePlayer or InvincibleBots of the scenario") {
            "on" => format!("{key}=true"),
            _ => String::new(),
        };
        let scenario = scenario(&top, "", &format!("{switch}=true"));
        let player = scenario.player.as_ref().expect("the player is there");
        let found = if is_player {
            player.value.character.invincible
        } else {
            bot(&scenario).character.invincible
        };
        compare_equal(
            found,
            row.number("health after") == row.number("health before"),
        )
    });
}

/// A bot appears at a point with no other body near it that the player does not see, if there is
/// one. The bodies of the table have their middle at their spawn points. Nothing in the model
/// stands for the inverted rule.
#[test]
fn bots_appear_away_from_others() {
    Table::read("spawn_choice").check(&[], 60, |row| {
        let keys = [
            "MainBBRadius",
            "BlockedSpawnRadius",
            "BlockSpawnDistance",
            "BlockSpawnFOV",
            "InvertBlockedSpawn",
        ];
        let body = keys.map(|key| format!("{key}={}", row.text(key)));
        let place = "MainBBHasHead=false\nVerticalSpawnOffset=-230";
        let body = format!("{}\n{place}", body.join("\n"));
        let scenario = scenario("", "", &body);
        let player = scenario.player.as_ref().expect("the player is there");
        let view = player.value.clear_view;
        if view.is_none() && row.number("BlockSpawnFOV") * row.number("BlockSpawnDistance") > 0.0 {
            return Finding::NoRule;
        }
        let radius = bot(&scenario).free_radius;
        let points: Vec<_> = row.text("points").split(';').map(numbers).collect();
        let others = row.text("other bodies").split(';').filter(|it| *it != "-");
        let others: Vec<_> = others.map(numbers).collect();
        let is_free = |point: &[f64]| others.iter().all(|other| distance(point, other) > radius);
        let is_clear = |point: &[f64]| view.is_none_or(|view| !is_seen(row, view, point));
        let all = 0..points.len();
        let free = all.clone().filter(|it| is_free(&points[*it]));
        let free: Vec<_> = free.collect();
        let clear = free.iter().copied().filter(|it| is_clear(&points[*it]));
        let groups = [clear.collect(), free.clone(), all.collect()];
        let group = groups.iter().find(|group| !group.is_empty());
        let chosen = draw(group.expect("there are points"), &points, row.dice()[0]);
        compare(&[chosen as f64], &[row.number("chosen point")])
    });
}

/// Tells whether a point is in the part of the player's view that stays clear.
fn is_seen(row: &Row, view: ClearView, point: &[f64]) -> bool {
    let player = numbers(row.text("place of the player"));
    let [x, y, z] = [0, 1, 2].map(|axis| point[axis] - player[axis]);
    let aim = numbers(row.text("view"));
    let turns = [z.atan2(x.hypot(y)), y.atan2(x)].map(f64::to_degrees);
    let is_near = |axis: usize| {
        let turn = turns[axis] - aim[axis];
        ((turn + 180.0).rem_euclid(360.0) - 180.0).abs() <= view.angle
    };
    distance(point, &player) <= view.reach && is_near(0) && is_near(1)
}

/// The game measures from the point to the middle of the other body, so one that is far above its
/// own point does not block it.
#[test]
fn bodies_above_their_points_block_less() {
    for (body, radius) in [
        ("BlockedSpawnRadius=350\nMainBBHeight=210", 280.0),
        ("BlockedSpawnRadius=350\nMainBBHeight=350", 0.0),
        ("BlockedSpawnRadius=350\nMainBBHeight=400", 0.0),
        ("MainBBRadius=100\nMainBBHeight=90", 120.0),
        (
            "MainBBRadius=100\nMainBBHeight=90\nVerticalSpawnOffset=-90",
            150.0,
        ),
    ] {
        let scenario = scenario("", "", &format!("MainBBHasHead=false\n{body}"));
        assert_eq!(bot(&scenario).free_radius, radius, "{body}");
    }
}

/// Reads numbers with commas between them.
fn numbers(text: &str) -> Vec<f64> {
    text.split(',').filter_map(parse_signed).collect()
}

/// Returns the distance between two points.
fn distance(one: &[f64], other: &[f64]) -> f64 {
    (Point::new(one[0], one[1], one[2]) - Point::new(other[0], other[1], other[2])).length()
}

/// Draws one of some points by their weights, which are the fourth numbers.
fn draw(indices: &[usize], points: &[Vec<f64>], dice: f64) -> usize {
    let total: f64 = indices.iter().map(|index| points[*index][3]).sum();
    let mut left = total * dice;
    for index in indices {
        left -= points[*index][3];
        if left <= 0.0 {
            return *index;
        }
    }
    indices[indices.len() - 1]
}
