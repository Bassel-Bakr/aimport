//! Reads how bots shoot at the player (docs/porting-followup.md, C-056).

use crate::file::kinds::AIM;
use crate::file::kinds::WEAPON;
use crate::read::profiles::Profiles;
use contracts::model::aiming::Aiming;
use contracts::model::profiles::Bot;
use contracts::model::profiles::Gun;
use contracts::model::profiles::Player;
use contracts::model::profiles::Range;
use contracts::model::profiles::Spread;
use contracts::model::profiles::Weapon;
use contracts::model::HitDamage;
use contracts::model::Sourced;
use support::settings::Settings;

/// Reason for a bot whose shots hurt other bots.
const OTHERS: &str = "its shots at other bots are lost";

/// Reason for a bot that does not aim at the body of the player.
const BESIDE: &str = "it does not shoot, because it would have to aim above or below the player";

/// Reason for a bot whose shots stay where it shoots them.
const NEAR: &str = "its shots hardly leave it, so they only hurt whom it touches, which is lost";

/// All reasons for shots that are lost.
const LOST: [&str; 3] = [OTHERS, BESIDE, NEAR];

/// Speed in centimetres per second up to which a projectile hardly leaves the bot.
const SLOWEST: f64 = 100.0;

/// Settings of an aim profile for its errors.
const ERRORS: [&str; 3] = ["TrackError", "FlickError", "MaxError"];

/// Whom a bot can shoot at.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Foes {
    /// Whether the player is one.
    pub player: bool,
    /// Whether other bots are.
    pub bots: bool,
}

/// Returns the first of some reasons that is about shots that are lost.
pub(crate) fn loss(losses: &[&'static str]) -> Option<&'static str> {
    let mut losses = losses.iter().copied();
    losses.find(|caveat| LOST.contains(caveat))
}

/// Takes the shots away from a bot that flies until it dies. It has hit what it touches by then, and
/// maybe the flight stands in for all of its shots.
pub(crate) fn disarm(bot: &mut Sourced<Bot>, all: bool) {
    bot.value.gun = bot.value.gun.take().filter(|_| !all);
    let is_done = |caveat| caveat == NEAR || all && LOST.contains(&caveat);
    bot.caveats.retain(|caveat| !is_done(*caveat));
}

/// Adds to a bot what it shoots at the player, and why its other shots are lost. It gets neither if
/// they change nothing. Points can also be lost for the damage that the player takes.
pub(crate) fn arm(
    bot: &mut Sourced<Bot>,
    gun: Option<(Sourced<Gun>, f64)>,
    player: &Player,
    costs_points: bool,
    foes: Foes,
) {
    let Some((gun, above)) = gun else {
        return;
    };
    let weapon = &gun.value.weapon;
    let hurts = weapon.damage.body > 0.0;
    if foes.bots && hurts {
        bot.caveats.push(OTHERS);
    }
    if !foes.player || !matters(weapon, player, costs_points) {
        return;
    }
    let bullet = weapon.projectile;
    if bullet.is_some_and(|it| it.speed <= SLOWEST) {
        bot.caveats.push(NEAR);
    } else if above.abs() > player.character.hitbox.height / 2.0 {
        bot.caveats.push(BESIDE);
    } else {
        bot.value.gun = Some(gun);
    }
}

/// Tells whether hits on the player hurt, cost points or push.
fn matters(weapon: &Weapon, player: &Player, costs_points: bool) -> bool {
    let hurts = weapon.damage.body > 0.0 && (costs_points || !player.character.invincible);
    hurts || weapon.knockback.is_some() && player.character.movement.speed > 0.0
}

/// Reads the first weapon that a bot with this character may shoot, and how far above the middle of
/// its target it aims. Each weapon has its own way to aim, and a bot only shoots while it aims closer
/// to its target than at the angle of that. One that does not aim never shoots.
pub(crate) fn read(
    profiles: &Profiles,
    bot: &Settings,
    body: &Settings,
) -> Option<(Sourced<Gun>, f64)> {
    if !bot.flag("UseWeapons") || bot.flag("NoAiming") {
        return None;
    }
    let ways = bot.text("AimingProfileNames").split(';');
    let weapons = body.text("WeaponProfileNames").split(';');
    let weapons = weapons.zip(ways.chain(std::iter::repeat("")));
    let weapons = weapons.filter(|(weapon, _)| !weapon.is_empty());
    let mut armed = weapons.map(|(weapon, way)| (weapon, profiles.find(&AIM, way, &[])));
    let (name, way) = armed.find(|(_, way)| {
        let angle = way.value.number("ShootFov");
        angle.is_some_and(|angle| angle > 0.0)
    })?;
    let gun = Gun {
        weapon: one_bullet(profiles.weapon(name, &[], body).value),
        chance: chance(&way.value),
        delay: delay(&way.value),
    };
    let mut gun = profiles.find(&WEAPON, name, &[]).map(|_| gun);
    gun.sources.extend_from_slice(&way.sources);
    Some((gun, way.value.signed("VerticalAimOffset")))
}

/// Makes one bullet of all that a weapon shoots at once. Its spread and recoil only change how often
/// a bot hits.
fn one_bullet(weapon: Weapon) -> Weapon {
    let HitDamage { body, head } = weapon.damage;
    Weapon {
        damage: HitDamage {
            body: body * weapon.bullets,
            head: head * weapon.bullets,
        },
        bullets: 1.0,
        is_automatic: true,
        spread: Spread::default(),
        recoil: None,
        aiming: Aiming::default(),
        ..weapon
    }
}

/// Tells whether a bot turns straight to its target in each frame.
fn is_simple(way: &Settings) -> bool {
    way.text("AimingStyle").eq_ignore_ascii_case("Simple")
}

/// Returns the chance that a shot hits, which is only known for a bot that aims without any error.
fn chance(way: &Settings) -> Option<f64> {
    let mut errors = ERRORS.iter().map(|key| way.number(key));
    (is_simple(way) || errors.all(|error| error == Some(0.0))).then_some(1.0)
}

/// Returns the time from the sight of a target to the first shot.
fn delay(way: &Settings) -> Range {
    if is_simple(way) {
        return Range::default();
    }
    let reaction = way.range("MinReactionTime", "MaxReactionTime");
    let pause = way.range("MinShootDelay", "MaxShootDelay");
    Range::new(reaction.min + pause.min, reaction.max + pause.max)
}
