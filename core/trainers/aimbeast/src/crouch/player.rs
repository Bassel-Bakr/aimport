//! What the keys of a player do in a scenario that is played, but no conversion needs (`AB_C_Trainer`).

use crate::AIMBEAST;
use crate::file::files::Profile;
use contracts::scenario::profiles::{CrouchKey, Leap, Low, Lowering, Movement, Nod};

/// Lets the crouch key change the highest speed at once, also in the air, while the body keeps its size and only the camera goes down
/// (`ReceiveTick`, `InpActEvt_Crouch` and `Crouch_TL__UpdateFunc`). It does nothing for a player whose keys do nothing, like the keys for walking and
/// jumping (16289 to 16672 and 28882 to 29595), while the sights still change the speed (52533). The movement component of the player has the same control in the
/// air at each speed (`AirControlBoostMultiplier`).
pub(crate) fn play(movement: &mut Movement, has_keys: bool) {
    movement.rules.keeps_control = true;
    movement.rules.ignores_keys = !has_keys;
    movement.crouch.is_idle = !has_keys;
    if !has_keys {
        return;
    }
    let walks = movement.speed != 0.0;
    let numbers = &AIMBEAST.crouch_player;
    movement.crouch = CrouchKey {
        low: Some(Low {
            speed: if walks {
                movement.crouch_speed / movement.speed
            } else {
                0.0
            },
            own_speed: if walks { 0.0 } else { movement.crouch_speed },
            acceleration: 1.0,
            own_acceleration: 0.0,
            height: 1.0,
            lowering: Lowering {
                time: 0.0,
                is_smooth: false,
            },
        }),
        nod: Some(Nod {
            way: numbers.way,
            time: numbers.time,
        }),
        ..CrouchKey::default()
    };
}

/// Reads how fast the player is, also while aiming down the sights, and how it leaps or blinks (`ReceiveTick`, `InpActEvt_Leap` and
/// `InpActEvt_Blink`). The game takes speeds and the control in the air as they are, also below 0: two factors below 0 make a speed again (52698), and such a control turns the keys
/// around (0x1429fb330, 0x1429faf70).
pub(crate) fn read(movement: &mut Movement, player: &Profile) {
    [movement.speed, movement.crouch_speed, movement.air_control] =
        ["MovSpeed", "CrouchMovSpeed", "AirControl"].map(|key| player.signed(key));
    movement.acceleration = player.signed("MovAcceleration");
    movement.rules.aimed = Some(["ADSMovSpeed", "ADSCrouchMovSpeed"].map(|key| player.signed(key)));
    movement.rules.leap = leap(player);
}

/// Reads how the player leaps or blinks, if the scenario allows that and knows the kind. The game takes all of these numbers as they are, also below 0.
fn leap(player: &Profile) -> Option<Leap> {
    let mode = player.text("LeapMode");
    let is = |name: &str| mode.eq_ignore_ascii_case(name);
    let can = player.flag("EnableLeap?") && (is("Leap") || is("Blink"));
    can.then(|| Leap {
        way: player.signed_range("LeapDistanceMin", "LeapDistanceMax"),
        up: is("Leap").then(|| player.signed_range("Leap Z Force Min", "Leap Z Force Max")),
        time: AIMBEAST.crouch_player.blink,
        pause: player.signed("LeapChargeTime"),
        bonuses: ["LeapBonusLR", "LeapBonusFB"].map(|key| player.signed(key).trunc()),
    })
}
