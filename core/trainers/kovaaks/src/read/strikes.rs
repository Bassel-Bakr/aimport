//! Lets bots that die by themselves hurt the player up close at the end of their life.

use crate::file::kinds::{BOT, MELEE};
use crate::file::profiles::Profiles;
use crate::read::abilities::MELEE_HITS;
use crate::read::{abilities, characters};
use crate::weapon::strikes::at_the_end;
use contracts::scenario::map::{Area, Map};
use contracts::scenario::profiles::Character;
use contracts::scenario::{Scenario, Sourced};

/// Reason for the last hit of a bot that moves.
const MOVING: &str = "its last hit reaches the player wherever it moves";

/// Adds the last hits of bots to the damage that the player takes when they die. Whether they reach the player
/// depends on their places. A bot that flies at the player has its hits already.
pub(crate) fn add(profiles: &Profiles, scenario: &mut Scenario) {
    let (Some(player), Some(map)) = (&scenario.player, &scenario.geometry) else {
        return;
    };
    let player = &player.value.character;
    for kind in &mut scenario.bots.value.kinds {
        let bot = kind.profile.as_mut();
        let Some(bot) = bot.filter(|bot| bot.value.approach.is_none()) else {
            continue;
        };
        let strike = strike(profiles, &kind.name, &bot.value.character, player);
        let strike = strike.filter(|strike| strike.value.hits(&map.value, &kind.name));
        if let Some(strike) = strike {
            bot.value.blast += strike.value.damage;
            bot.caveats.retain(|caveat| *caveat != MELEE_HITS);
            let is_moving = bot.value.character.movement.speed > 0.0;
            bot.caveats.extend(is_moving.then_some(MOVING));
        }
    }
}

/// The last hit of a bot, which reaches everybody who touches a ball right in front of it.
struct Strike {
    /// Its damage.
    damage: f64,
    /// How far the middle of the ball is from the middle of the bot.
    ahead: f64,
    /// Longest distance from there to the middle of a player whom it reaches.
    reach: f64,
}

impl Strike {
    /// Tells whether it reaches the player from wherever this kind of bots appears.
    fn hits(&self, map: &Map, bot: &str) -> bool {
        let areas = map.areas(bot);
        let mut players = map.player_spawns.iter();
        let hits = |area: &Area, player| {
            let [front, ..] = area.rotation.axes();
            let ball = area.position + front * self.ahead;
            (ball - player).length() + area.size.length() / 2.0 <= self.reach
        };
        !areas.is_empty() && players.all(|it| areas.iter().all(|area| hits(area, it.position)))
    }
}

/// Reads the last hit of a bot with this body, if its only melee ability does one that does not kill the player.
fn strike(
    profiles: &Profiles,
    name: &str,
    body: &Character,
    player: &Character,
) -> Option<Sourced<Strike>> {
    let life = body.life()?;
    let bot = profiles.find(&BOT, name, &[]);
    let character = bot.value.text("CharacterProfile");
    let character = characters::find(profiles, character, &bot.sources);
    let strikes = abilities::of_kind(profiles, &bot, &character.value, &MELEE, "abilmelee");
    let [ability] = <[_; 1]>::try_from(strikes).ok()?;
    let damage = at_the_end(&ability.value, &bot.value, life)?;
    let radius = ability.value.number("HurtboxRadius").unwrap_or_default();
    let is_harmless = player.invincible || player.health > damage;
    is_harmless.then(|| {
        ability.map(|_| Strike {
            damage,
            ahead: body.hitbox.radius + radius,
            reach: radius + player.hitbox.radius,
        })
    })
}
