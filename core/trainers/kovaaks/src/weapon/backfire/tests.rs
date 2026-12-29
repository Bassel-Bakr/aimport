//! Tests for what is lost about explosions.

use super::*;
use crate::file::format::Document;

/// Returns what is lost about a rocket with these settings, for a player whom damage pushes.
fn losses(settings: &str, scores_hits: bool) -> Vec<&'static str> {
    let text = format!(
        "Name=Test\n\n[Weapon Profile]\nName=Rocket\nType=Projectile\nExplosive=true\nRadius=500.0\nDamagePerShot=9.0\n\
         DamageAtCenter=9.0\nDamageAtEdge=9.0\n{settings}\n\n[Map Data]\nreflex map version 8"
    );
    let document = Document::parse(&text).expect("the text is valid");
    let profiles = Profiles::new(&document.sections);
    let shooter = Shooter {
        is_invincible: true,
        knockback: 8.0,
        scores_hits,
    };
    explosion_losses(profiles.section(&WEAPON, "Rocket"), shooter).collect()
}

/// An explosion pushes its own player by the flat push, and by the damage that reaches the player times both factors
/// (0x14108aca0, 0x141063300 and 0x141063480 of KovaaKs 3.9.16).
#[test]
fn explosions_push_their_player() {
    let pushes = |settings| losses(settings, false).contains(&PUSH);
    assert!(pushes("SelfDamageMultiplier=0.5\nKnockbackFactor=5.0"));
    assert!(pushes("SelfDamageMultiplier=0.5\nKnockbackFactorAir=5.0"));
    assert!(pushes(
        "SelfDamageMultiplier=0.0\nFlatKnockbackVertical=100.0"
    ));
    assert!(!pushes("SelfDamageMultiplier=0.0\nKnockbackFactor=5.0"));
    assert!(!pushes(
        "SelfDamageMultiplier=0.5\nKnockbackFactor=0.0\nKnockbackFactorAir=0.0"
    ));
}

/// An explosion counts as one hit for any number of bots (0x14108aca0 of KovaaKs 3.9.16), which matters if hits score.
#[test]
fn explosions_are_one_hit() {
    let at_bots = "ExplodesOnContactWithEnemy=true";
    assert!(losses(at_bots, true).contains(&EACH_BOT));
    assert!(!losses(at_bots, false).contains(&EACH_BOT));
    assert!(!losses("ExplodesOnContactWithEnemy=false", true).contains(&EACH_BOT));
}

/// The push of an explosion is its damage times all factors, for somebody in the air (0x14108aca0 and 0x141063480 of KovaaKs 3.9.16).
#[test]
fn rockets_push_their_shooter() {
    let read = |settings: &str| {
        let text = format!(
            "Name=Test\n\n[Weapon Profile]\nName=Rocket\nType=Hitscan\nRadius=500.0\nDamageAtCenter=120.0\nDamageAtEdge=20.0\nTimeBetweenShots=0.8\nKnockbackFactorAir=15.0\n{settings}\n\n[Map Data]\nreflex map version 8"
        );
        let document = Document::parse(&text).expect("the text is valid");
        let profiles = Profiles::new(&document.sections);
        let shooter = Shooter {
            is_invincible: true,
            knockback: 2.0,
            scores_hits: false,
        };
        rocket(profiles.section(&WEAPON, "Rocket"), shooter)
    };
    let expected = Rocket {
        push: [1800.0, 300.0],
        reach: 500.0,
        pause: 0.8,
    };
    let own = "SelfDamageMultiplier=0.5";
    assert_eq!(read(&format!("Explosive=true\n{own}")), Some(expected));
    assert_eq!(read(&format!("Explosive=false\n{own}")), None);
    assert_eq!(read("Explosive=true\nSelfDamageMultiplier=0.0"), None);
}
