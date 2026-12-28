//! Checks for whom the penalty after jumps counts.

use super::STEADY;
use crate::recorded::scenario;

/// The penalty needs a duration and a share above 0, like in the game (`FUN_14106fd70` of 3.9.16).
#[test]
fn penalties_need_both_settings() {
    for (duration, share, gravity, expected) in [
        ("0.25", "0.9", "1", true),
        ("0", "0.9", "1", false),
        ("0.25", "0", "1", false),
        ("0.25", "0.9", "0", false),
    ] {
        let body = format!(
            "MaxSpeed=500\nGravity={gravity}\nJumpSpeedPenaltyDuration={duration}\nJumpSpeedPenaltyPercent={share}"
        );
        let dodge = "DodgeProfileNames=D\n[Dodge Profile]\nName=D\nToggleLeftRight=true\n[Bot Profile]\nName=Other";
        let scenario = scenario("", dodge, &body);
        let bot = scenario.bots.value.kinds[0].profile.as_ref();
        let caveats = &bot.expect("the bot is there").caveats;
        assert_eq!(caveats.contains(&STEADY), expected, "{body}: {caveats:?}");
    }
}
