//! Reads what gives and takes points while a scenario plays (0x14117ba70 and 0x14119dbb0, docs/porting-followup.md, C-107).

use simulation::arena::score::{Step, Strafes, Worth};
use support::settings::Settings;

/// The choices of `DistanceScoreCondition` besides `None`.
const STEPS: [(&str, Step); 4] = [
    ("LooseAntiMirror", Step::LooseAntiMirror),
    ("LooseMirror", Step::LooseMirror),
    ("StrictAntiMirror", Step::StrictAntiMirror),
    ("StrictMirror", Step::StrictMirror),
];

/// Reads what a scenario gives points for.
pub(super) fn worth(top: &Settings) -> Worth {
    let number = |key: &str| top.signed(key);
    let power = |switch, root| match [switch, root].map(|key| top.flag(key)) {
        [false, _] => 0.0,
        [true, false] => 1.0,
        [true, true] => 0.5,
    };
    Worth {
        kill: number("ScorePerKill"),
        hit: number("ScorePerHit"),
        damage: number("ScorePerDamage"),
        direct: number("ScorePerAnyDirect"),
        midair: number("ScorePerMidairDirect"),
        second: number("ScorePerTime"),
        way: number("ScorePerDistance"),
        most_for_way: number("MaxDistanceTraveledScore"),
        miss: number("ScoreLossPerMiss"),
        reload: number("ScoreLossPerReload"),
        directed: number("ScoreLossPerAnyDirected"),
        taken: number("ScoreLossPerDamageTaken"),
        midaired: number("ScoreLossPerMidairDirected"),
        death: number("ScoreLossPerDeath"),
        powers: [
            power("ScoreMultAccuracy", "MultSqrtAcc"),
            power("ScoreMultDamageEfficiency", "MultSqrtDamageEff"),
            f64::from(u8::from(top.flag("ScoreMultKillEfficiency"))),
        ],
        counts_all: top.flag("EnableOverDamage"),
        step: step(top),
        grace: number("DistScoreCondAcceptTime"),
        strafes: top.flag("MBSEnable").then(|| strafes(top)),
    }
}

/// Reads which steps of the player count. A name that is none lets all of them count.
fn step(top: &Settings) -> Step {
    let name = top.text("DistanceScoreCondition");
    let found = STEPS
        .iter()
        .find(|(choice, _)| choice.eq_ignore_ascii_case(name));
    found.map(|(_, step)| *step).unwrap_or_default()
}

/// Reads what strafes give.
fn strafes(top: &Settings) -> Strafes {
    let numbers = |keys: [&str; 3]| keys.map(|key| top.signed(key));
    Strafes {
        ends: numbers(["MBSTime1", "MBSTime2", "MBSTime3"]),
        factors: numbers(["MBSTime1Mult", "MBSTime2Mult", "MBSTime3Mult"]),
        is_ahead: top.flag("MBSFBInstead"),
        needs_bot: top.flag("MBSRequireEnemyAlive"),
        most: top.signed("MaxMBSScore"),
    }
}
