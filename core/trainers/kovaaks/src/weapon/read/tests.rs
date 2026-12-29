//! Compares the weapons with those of the game.

use super::*;
use crate::file::kinds::CHARACTER;
use crate::recorded::{Cells, Finding, Known, Row, Table, compare, compare_within, drawn};
use geometry::maths::Maths;

/// Highest angle of the spread in the game.
const WIDEST: f64 = 360.0;

/// Reads a weapon from the settings of a row and some others.
fn weapon(row: &Row, others: &[(&str, &str)]) -> Sourced<Weapon> {
    let sections = [row.section(&WEAPON, others)];
    let profiles = Profiles::new(&sections);
    read(&profiles, "", &[], &profiles.character(""))
}

/// Projectiles add `InheritOwnerVelocity` times the speed of who shoots them to their own (0x14108d9e0 of KovaaKs), and the other game
/// has nothing like it.
#[test]
fn speeds_of_shooters_are_reported() {
    for (kind, share, speed, expected) in [
        ("Projectile", "1.0", "400", true),
        ("Projectile", "0.0", "400", false),
        ("Projectile", "1.0", "0", false),
        ("Hitscan", "1.0", "400", false),
    ] {
        let weapon = [("Type", kind), ("InheritOwnerVelocity", share)];
        let weapon = WEAPON.settings(weapon.into_iter());
        let body = CHARACTER.settings([("MaxSpeed", speed)].into_iter());
        assert_eq!(
            is_carried(&weapon, &body),
            expected,
            "{kind} {share} {speed}"
        );
    }
}

/// The player stands or moves with full speed, and shoots without aiming down the sight.
#[test]
fn spread_depends_on_the_speed() {
    Table::read("c006_spread_choice").check(&[], 310, |row| {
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
            ("SpreadMSH", &spread),
        ];
        let weapon = weapon(row, &keys);
        let radius = weapon.value.spread.standing.min(WIDEST);
        let [up, aside] = ["degrees up", "degrees aside"].map(|key| row.number(key));
        let dice = row.dice();
        let is_square = weapon.caveats.iter().any(|it| it.contains("a square"));
        if is_circle {
            compare(&[radius * dice[0]], &[up.hypotenuse(aside)])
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
        let goes_back = end[0].hypotenuse(end[1]) < peak[0].hypotenuse(peak[1]);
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
