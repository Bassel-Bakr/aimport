//! What the replay accepts over all installed scenarios: the mistakes that are known but not fixed
//! yet, and how much may stay unchecked. Both may only get smaller.

use std::collections::{BTreeMap, BTreeSet};

use super::Outcome;
use super::rules::{DECORATION, EYES, FALLS, Finding, PLACES, VIEW};

/// What is accepted in one direction.
pub struct Limits {
    /// All known mistakes. The first one that fits is the cause of a finding.
    known: &'static [Known],
    /// What may stay unchecked by the start of its description, with the largest share of the
    /// scenarios.
    unchecked: &'static [(&'static str, f64)],
}

/// A mistake of the converter that is not fixed yet. One that no longer happens fails the check, so
/// it has to be removed.
struct Known {
    /// Why the conversion differs.
    cause: &'static str,
    /// Names of the findings that it causes.
    findings: &'static [&'static str],
    /// The scenarios that have it.
    scenarios: Scenarios,
}

/// The scenarios with a mistake.
enum Scenarios {
    /// Those with one of these names, which are the names of the files without the extension.
    Named(&'static [&'static str]),
    /// Any, but at most this share of all.
    Share(f64),
}

/// The scenarios with random distances at spawn points that are turned.
const TURNED: &[&str] = &[
    "CatClick Medium",
    "Clicking Static 5",
    "DM ww2t Even Smaller S3",
    "DM ww2t Level 1 S3",
    "DM ww2t Pokeball Level 1 S3",
    "DM ww2t Pokeball Level 4 S3",
    "Flow Easy",
    "Frog House Smooth",
    "STRE VT Floating Heads Advanced S5 Level 1",
    "STRE VT Floating Heads Advanced S5 Level 2",
    "VT DotTS Advanced S5",
    "VT DotTS Advanced S5 Jumbo",
    "VT DotTS Advanced S5 Level 1",
    "VT DotTS Advanced S5 Level 2",
    "VT DotTS Advanced S5 Speed",
    "VT DotTS Entry S5",
    "VT DotTS Intermediate S5",
    "VT DotTS Intermediate S5 Speed",
    "VT DotTS Novice S5",
    "VT DriftTS Advanced S5",
    "VT DriftTS Advanced S5 80% Speed",
    "VT DriftTS Advanced S5 90% Speed",
    "VT DriftTS Advanced S5 Hard",
    "VT DriftTS Advanced S5 Level 1",
    "VT DriftTS Advanced S5 Level 2",
    "VT DriftTS Advanced S5 Level 3",
    "VT DriftTS Intermediate S5",
    "VT DriftTS Intermediate S5 Hard",
    "VT DriftTS Novice S5",
    "VT Floating Heads Advanced S5",
    "VT Floating Heads Intermediate S5",
    "VT Floating Heads Intermediate S5 Hard",
    "VT Floating Heads Novice S5",
    "VT Floating Heads Viscose Medium",
    "VT FlyTS Intermediate S5 5s",
    "VT ww5t Advanced S5",
    "VT ww5t Advanced S5 Pokeball",
    "VT ww5t Advanced S5 Speed",
    "VT ww5t Elite S5",
    "VT ww5t Entry S5 Speed",
    "VT ww5t Intermediate S5",
    "VT ww5t Intermediate S5 Pokeball",
    "VT ww5t Intermediate S5 Speed",
    "VT ww5t Novice S5",
    "cA x-axis flick",
    "tamAngleSmoothness",
];

/// What is accepted from KovaaKs to Aimbeast. Today, 0.084 of all lack blocks, and the shares of
/// what is unchecked are 0.030, 0.066 and 0.088.
pub static TO_AIMBEAST: Limits = Limits {
    known: &[
        Known {
            cause: "the room of the player is searched from the body without its head",
            findings: &[FALLS, EYES],
            scenarios: Scenarios::Named(&[
                "patCircleSwitch NR",
                "patCircleSwitch easy NR",
                "patTS Voltaic",
                "patTS Voltaic Easy",
            ]),
        },
        Known {
            cause: "the player gets into another room if the body of 170 cm does not fit",
            findings: &[FALLS, EYES],
            scenarios: Scenarios::Named(&[
                "Anti-Centering",
                "Anti-Centering Easy",
                "Anti-Centering Trippy",
                "Sliding Sphere apex",
                "iiTzTimmy - Tile Frenzy 180 Strafing 400Prct Track",
            ]),
        },
        Known {
            cause: "eyes below the ground of the body get above it",
            findings: &[EYES],
            scenarios: Scenarios::Named(&["High Ground Tracking a+ Easy"]),
        },
        Known {
            cause: "an invisible cone has no tip",
            findings: &[EYES],
            scenarios: Scenarios::Named(&["Smooth Horizontal Tracking Adapt"]),
        },
        Known {
            cause: "long thin brushes become flat",
            findings: &[VIEW],
            scenarios: Scenarios::Named(&["Gridshot", "Tile Frenzy Flick 15second"]),
        },
        Known {
            cause: "lines after a comment belong to the block before it",
            findings: &[VIEW, PLACES],
            scenarios: Scenarios::Named(&["Smooth Tracking a+ Easy"]),
        },
        Known {
            cause: "a name that ends with a space is not found",
            findings: &[PLACES],
            scenarios: Scenarios::Named(&["Frog Simulator - @wa11p1per"]),
        },
        Known {
            cause: "the box of random distances is turned with the spawn point",
            findings: &[PLACES],
            scenarios: Scenarios::Named(TURNED),
        },
        Known {
            cause: "blocks without collision are left out",
            findings: &[DECORATION],
            scenarios: Scenarios::Share(0.09),
        },
    ],
    unchecked: &[
        ("start and view", 0.035),
        ("points", 0.075),
        ("look of", 0.095),
    ],
};

/// What is accepted from Aimbeast to KovaaKs. Today, the share of what is unchecked is 0.087.
pub static TO_KOVAAKS: Limits = Limits {
    known: &[],
    unchecked: &[("", 0.15)],
};

/// A scenario with the outcome of its comparison.
pub type Compared = (String, Outcome);

impl Known {
    /// Tells whether the mistake causes a finding.
    fn causes(&self, scenario: &str, finding: &Finding) -> bool {
        let is_here = match self.scenarios {
            Scenarios::Named(names) => names.contains(&scenario),
            Scenarios::Share(_) => true,
        };
        is_here && self.findings.contains(&finding.name)
    }

    /// Lists what is wrong with the entry itself, if these scenarios have the mistake.
    fn judge(&self, found: &BTreeSet<&str>, all: &[Compared]) -> Vec<String> {
        let cause = self.cause;
        match self.scenarios {
            Scenarios::Named(names) => {
                let is_fixed = |name: &&&str| {
                    !found.contains(**name) && all.iter().any(|(scenario, _)| scenario == **name)
                };
                let fixed = names.iter().filter(is_fixed);
                fixed
                    .map(|name| format!("{name} is in the list without the mistake: {cause}"))
                    .collect()
            }
            Scenarios::Share(most) => {
                let share = found.len() as f64 / all.len() as f64;
                let is_fine = share <= most && !found.is_empty();
                let problem = format!("{share:.3} of all have the mistake, not {most}: {cause}");
                if is_fine { Vec::new() } else { vec![problem] }
            }
        }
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
            known.judge(&found, compared)
        });
        new.chain(known).chain(self.unchecked(compared)).collect()
    }

    /// Lists what stays unchecked too often, or without a limit.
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
        let shares = self.unchecked.iter().filter_map(|(start, most)| {
            let has_it = |list: &&BTreeSet<String>| list.iter().any(|it| it.starts_with(start));
            let share = lists.clone().filter(has_it).count() as f64 / compared.len() as f64;
            let text = format!("{share:.3} of all are not checked, not {most}: {start}");
            (share > *most).then_some(text)
        });
        shares.chain(others).collect()
    }
}
