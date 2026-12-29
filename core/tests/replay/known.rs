//! What the replay accepts over all installed scenarios: the mistakes that are known but not fixed
//! yet, and how much may stay unchecked. Both may only get smaller.

use std::collections::{BTreeMap, BTreeSet};

use super::Outcome;
use super::rules::{BULLETS, CLIMB, EYES, FLIGHT, Finding, PLACES, POINTS, STARTS, TARGETS, VIEW};

/// What is accepted in one direction.
pub struct Limits {
    /// All known mistakes. The first one that fits is the cause of a finding.
    pub known: &'static [Known],
    /// What may stay unchecked by the start of its description, with the largest share of the
    /// scenarios.
    pub unchecked: &'static [(&'static str, f64)],
}

/// A mistake of the converter that is not fixed yet. One that no longer happens fails the check, so
/// it has to be removed.
pub struct Known {
    /// Why the conversion differs.
    pub cause: &'static str,
    /// Names of the findings that it causes.
    pub findings: &'static [&'static str],
    /// The scenarios that have it. These are the names of the files without the extension.
    pub scenarios: &'static [&'static str],
}

/// What is accepted from KovaaKs to Aimbeast.
pub static TO_AIMBEAST: Limits = Limits {
    known: &[
        Known {
            cause: "one speed stands for the jumps of a bot, its jumps in the air and its pushes up (C-034)",
            findings: &[CLIMB],
            scenarios: &["SmoothBot Perfected", "SmoothBot Perfected Easier"],
        },
        Known {
            cause: "a player in a tunnel starts beside the walls and not in them, because the body is wider (C-041)",
            findings: &[STARTS],
            scenarios: &[
                "Anti-Centering",
                "Anti-Centering Easy",
                "Anti-Centering Trippy",
                "AimPort Labels 1000",
                "AimPort Labels 3000",
                "AimPort Labels 10000",
            ],
        },
        Known {
            cause: "the replay does not know where exactly a bot is that has not finished a turn when the next one \
                    begins (C-051)",
            findings: &[PLACES],
            scenarios: &["TSK WHAT THE Tracking"],
        },
        Known {
            cause: "the replay takes the mean time until the game notices a waypoint, and a fast bot flies up to 180 cm \
                    in between (C-051)",
            findings: &[PLACES],
            scenarios: &[
                "TSK - Box Tracking",
                "TSK - Box Tracking 3D",
                "TSK - Box Tracking Close",
                "TSK - Box Tracking Small",
                "World Map",
            ],
        },
        Known {
            cause: "a small player who starts inside of a prop is on top of it, because the body of 170 cm has no room \
                    there (C-021)",
            findings: &[EYES],
            scenarios: &["1w2ts reload"],
        },
        Known {
            cause: "a hollow dome is built from flat plates, which are closer to a player right beside them, and stick out \
                    a little where the view passes them (C-060)",
            findings: &[VIEW],
            scenarios: &["REVENGE - LinearClick", "ControlTrack"],
        },
        Known {
            cause: "a player who only glides starts in the ring, where launch pads keep the speed, and not \
                    at the top of the slope (C-070)",
            findings: &[STARTS, EYES],
            scenarios: &["Revolving Tracking", "Revolving Tracking Slow"],
        },
    ],
    unchecked: &[
        ("start and view", 0.035),
        ("points", 0.075),
        ("look of", 0.015),
        ("pushes up", 0.004),
        ("JumpPads", 0.015),
        ("Teleporters", 0.007),
    ],
};

/// What is accepted from Aimbeast to KovaaKs.
pub static TO_KOVAAKS: Limits = Limits {
    known: &[
        Known {
            cause: "a path that hops stood for gets waypoints that are closer together than the reach of the bot, \
                    which then cuts the curves (C-051)",
            findings: &[PLACES],
            scenarios: &["Kov2Beast World Map"],
        },
        Known {
            cause: "a run only ends at a miss if the shot is a projectile that explodes and kills the player \
                    (C-064)",
            findings: &[FLIGHT],
            scenarios: &[
                "SPHERE FRENZY BAZ 10S 1SHOT",
                "NEVER MISS",
                "SIXSHOT NEVERMISS",
                "REFLEX CLICK 10 TRIES",
            ],
        },
        Known {
            cause: "only a kill puts bullets back in KovaaKs (C-019), and these bots never die, so the player has \
                    to reload",
            findings: &[BULLETS],
            scenarios: &[
                "AIR HOCKEY 360 (NORESET)",
                "TRM APEX ARENA - MID DODGE CLICK",
            ],
        },
        Known {
            cause: "only hits on the head give points, which KovaaKs tells from others by their damage, and that is \
                    the same here, so every run scores 0",
            findings: &[POINTS],
            scenarios: &["DMR", "NTEC", "OBEYA", "OBIR"],
        },
        Known {
            cause: "the reader stops at 1,000 of 2,001 bots, but each waits 0.2 s, so no run of 60 s gets to the 301st",
            findings: &[TARGETS],
            scenarios: &["AIMBOOSTER"],
        },
        Known {
            cause: "the converter looks for room with the whole body above the ground and the game with half of it in \
                    the ground, so on slopes and at the edge of a wall Aimbeast moves bots farther or lets none \
                    appear (C-063)",
            findings: &[PLACES],
            scenarios: &[
                "AIMBOTZ_INFERNO_B SITE",
                "COLBY 45 AP",
                "COLBY 45 AP 2",
                "DMR",
                "NTEC",
                "OBEYA",
                "OBIR",
            ],
        },
    ],
    unchecked: &[("", 0.15)],
};

/// A scenario with the outcome of its comparison.
pub type Compared = (String, Outcome);

/// Beginnings of the names of installed scenarios that the converter made.
const OWN: [&str; 2] = ["Kov2Beast ", "Beast2Kov "];

/// Tells whether the converter made a scenario with a name.
pub fn is_own(name: &str) -> bool {
    OWN.iter().any(|start| name.starts_with(start))
}

impl Known {
    /// Tells whether the mistake causes a finding.
    fn causes(&self, scenario: &str, finding: &Finding) -> bool {
        self.scenarios.contains(&scenario) && self.findings.contains(&finding.name)
    }

    /// Lists the installed scenarios of the entry that are not among those with the mistake.
    fn fixed(&self, found: &BTreeSet<&str>, all: &[Compared]) -> Vec<String> {
        let is_fixed = |name: &&&str| {
            !found.contains(**name) && all.iter().any(|(scenario, _)| scenario == **name)
        };
        let fixed = self.scenarios.iter().filter(is_fixed);
        let cause = self.cause;
        fixed
            .map(|name| format!("{name} is in the list without the mistake: {cause}"))
            .collect()
    }
}

impl Limits {
    /// Returns the known mistake that causes a finding.
    fn cause(&self, scenario: &str, finding: &Finding) -> Option<&Known> {
        let mut known = self.known.iter();
        known.find(|it| finding.reason.is_none() && it.causes(scenario, finding))
    }

    /// Counts what differs for a reason, and what is not checked.
    pub fn count(&self, compared: &[Compared]) -> BTreeMap<String, usize> {
        let mut counts = BTreeMap::new();
        for (scenario, outcome) in compared {
            let found = outcome.findings.iter().filter_map(|it| {
                let cause = self.cause(scenario, it);
                let cause = cause.map(|known| format!("known mistake: {}", known.cause));
                let reason = it.reason.map(str::to_owned).or(cause)?;
                Some(format!("{}: {reason}", it.name))
            });
            let unchecked = outcome.unchecked.iter();
            let unchecked = unchecked.map(|it| format!("not checked: {it}"));
            for line in found.chain(unchecked).collect::<BTreeSet<_>>() {
                *counts.entry(line).or_default() += 1;
            }
        }
        counts
    }

    /// Lists everything that is not accepted.
    pub fn judge(&self, compared: &[Compared]) -> Vec<String> {
        if compared.is_empty() {
            return Vec::new();
        }
        let findings = compared
            .iter()
            .flat_map(|(scenario, outcome)| outcome.findings.iter().map(move |it| (scenario, it)));
        let mistakes: Vec<_> = findings.filter(|(_, it)| it.reason.is_none()).collect();
        let new = mistakes
            .iter()
            .filter(|(scenario, it)| self.cause(scenario, it).is_none());
        let new = new.map(|(scenario, it)| format!("{scenario}: {}: {}", it.name, it.detail));
        let known = self.known.iter().flat_map(|known| {
            let has_it = |(scenario, it): &&(&String, &Finding)| {
                let cause = self.cause(scenario, it);
                cause.is_some_and(|cause| cause.cause == known.cause)
            };
            let found = mistakes.iter().filter(has_it);
            let found = found.map(|(scenario, _)| scenario.as_str()).collect();
            known.fixed(&found, compared)
        });
        new.chain(known).chain(self.unchecked(compared)).collect()
    }

    /// Lists what stays unchecked too often, or without a limit. The own conversions do not count for how
    /// often, because the user installs other ones each time.
    fn unchecked(&self, compared: &[Compared]) -> Vec<String> {
        let lists = compared.iter().map(|(_, outcome)| &outcome.unchecked);
        let has_limit = |it: &&String| {
            self.unchecked
                .iter()
                .any(|(start, _)| it.starts_with(start))
        };
        let all = lists.clone().flatten();
        let others = all.filter(|it| !has_limit(it));
        let others = others.map(|it| format!("not checked without a limit: {it}"));
        let foreign: Vec<_> = compared.iter().filter(|(name, _)| !is_own(name)).collect();
        let shares = self.unchecked.iter().filter_map(|(start, most)| {
            let has_it = |list: &&BTreeSet<String>| list.iter().any(|it| it.starts_with(start));
            let lists = foreign.iter().map(|(_, outcome)| &outcome.unchecked);
            let share = lists.filter(has_it).count() as f64 / foreign.len().max(1) as f64;
            let text = format!("{share:.3} of all are not checked, not {most}: {start}");
            (share > *most).then_some(text)
        });
        shares.chain(others).collect()
    }
}
