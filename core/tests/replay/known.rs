//! What the replay accepts over all installed scenarios: the mistakes that are known but not fixed
//! yet, and how much may stay unchecked. Both may only get smaller.

use std::collections::{BTreeMap, BTreeSet};

use super::Outcome;
use super::rules::{CLIMB, EYES, FLIGHT, Finding, LINES, PLACES, STARTS, TARGET_COUNT, VIEW};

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

/// What is accepted from KovaaKs to Aimbeast. Today, the shares of what is unchecked are 0.030,
/// 0.066, 0.088, 0.003, 0.011 and 0.005. Launch pads grew with the tracks of paths (C-052).
pub static TO_AIMBEAST: Limits = Limits {
    known: &[
        Known {
            cause: "jumps that last about as long as a movement profile are rarer in Aimbeast",
            findings: &[CLIMB],
            scenarios: &["LDDH Fixed", "LDDH Slow"],
        },
        Known {
            cause: "a jetpack works as with the most common movement profile with all of them",
            findings: &[CLIMB],
            scenarios: &["Leisphere Angelic"],
        },
        Known {
            cause: "how a bot that cannot fly follows a path that leads up and down is not read yet",
            findings: &[PLACES],
            scenarios: &["TSK - Box Tracking 3D"],
        },
        Known {
            cause: "the replay takes a path along straight legs between its waypoints, but a bot cuts the \
                    corners within its reach (C-051)",
            findings: &[PLACES],
            scenarios: &[
                "TSK - Box Tracking",
                "TSK - Box Tracking Close",
                "TSK - Box Tracking Small",
                "TSK WHAT THE Tracking",
            ],
        },
        Known {
            cause: "a player in a tunnel starts beside the walls and not in them, because the body is wider (C-041)",
            findings: &[STARTS],
            scenarios: &[
                "Anti-Centering",
                "Anti-Centering Easy",
                "Anti-Centering Trippy",
            ],
        },
        Known {
            cause: "a player who only glides starts in the ring, where launch pads keep the speed, and not \
                    at the top of the slope (C-070)",
            findings: &[STARTS, EYES],
            scenarios: &["Revolving Tracking", "Revolving Tracking Slow"],
        },
        Known {
            cause: "the replay does not know the large meshes that stop nothing, which are built from a \
                    box around each of their parts (C-060)",
            findings: &[VIEW],
            scenarios: &[
                "Flow Fix Check",
                "Flow Fix Early Braking",
                "Flow Fix Early Click",
                "Flow Fix Hesitation",
                "Flow Fix Lingering",
                "Flow Fix Micro Adjust",
                "Flow Fix Overflick",
                "Flow Fix Pacing Drop",
                "Flow Fix Pathing",
                "Flow Fix Recovery",
                "Flow Fix Slow Start",
                "Flow Fix Speed Build",
                "Flow Fix Wide Control",
            ],
        },
        Known {
            cause: "the replay does not know the shapes of props, of which some stop looks and shots in \
                    both games (C-060)",
            findings: &[VIEW, LINES],
            scenarios: &["1w2ts reload", "Winter 2026"],
        },
        Known {
            cause: "the replay does not know the props and the water that only look good, which the player sees \
                    in both games (C-060)",
            findings: &[VIEW],
            scenarios: &[
                "360 Tracking OW2",
                "Control Paradise",
                "Frog Simulator - @wa11p1per",
                "Houston Outlaws - Blink Tracking OW2",
                "Iron - Tracking Warzone",
                "Night Lantern - @wa11p1per",
                "Piano Tiles I 50% SLOW",
                "e1se One Tap EASY",
                "iiTzTimmy - Ascended Tracking 90",
                "iiTzTimmy - Tile Frenzy",
                "iiTzTimmy - Tile Frenzy 180 Strafing 400Prct Track",
            ],
        },
        Known {
            cause: "the replay does not know that the push of a hit takes health, which the target does not \
                    have from the start in Aimbeast (C-061)",
            findings: &["another number of hits kills"],
            scenarios: &[
                "Reactive Clicking Hard",
                "Reactive Flick",
                "Reactive Flick v3 Micro",
            ],
        },
    ],
    unchecked: &[
        ("start and view", 0.035),
        ("points", 0.075),
        ("look of", 0.095),
        ("pushes up", 0.004),
        ("JumpPads", 0.015),
        ("Teleporters", 0.007),
    ],
};

/// What is accepted from Aimbeast to KovaaKs. Today, the share of what is unchecked is 0.087.
pub static TO_KOVAAKS: Limits = Limits {
    known: &[
        Known {
            cause: "the legs of a path that hops stood for lie between its spawn points, which the replay \
                    compares one by one",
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
            ],
        },
        Known {
            cause: "the replay counts BotNumber, but Spawn Bots Threshold keeps all new bots away while one \
                    is there (C-069)",
            findings: &[TARGET_COUNT],
            scenarios: &["143 DOUBLE SPEED"],
        },
    ],
    unchecked: &[("", 0.15)],
};

/// A scenario with the outcome of its comparison.
pub type Compared = (String, Outcome);

/// Beginnings of the names of installed scenarios that the converter made.
const OWN: [&str; 2] = ["Kov2Beast ", "Beast2Kov "];

/// Tells whether the converter made a scenario with a name.
fn is_own(name: &str) -> bool {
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
