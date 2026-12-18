//! Reads a KovaaKs scenario into the shared model, and reports every setting
//! and section that the model has no place for.
//!
//! Defaults and score rules follow docs/kovaaks-decompiled.md, section 8.

use super::{MissingKey, Report};
use crate::formats::kovaaks::{Document, Line};
use crate::model::{Accuracy, BotSlots, Points, Scenario, Sourced};

/// Time limit in seconds from which KovaaKs authors mean "no time limit".
const INFINITE_TIME: f64 = 100_000.0;

/// Distance at which nearly all real weapons start to lose damage, which is
/// farther than any map is wide.
const OUT_OF_REACH: f64 = 100_000.0;

/// Longest part of a value that a report shows.
const SHOWN_CHARACTERS: usize = 60;

/// Numbers that are converted, with the lowest usable value of each.
const NUMBERS: [(&str, f32); 8] = [
    ("Timelimit", f32::MIN_POSITIVE),
    ("Timescale", f32::MIN_POSITIVE),
    ("ScorePerKill", 0.0),
    ("ScorePerHit", 0.0),
    ("ScorePerDamage", 0.0),
    ("ScorePerTime", 0.0),
    ("ScoreLossPerMiss", 0.0),
    ("EndChallengeAfterKills", 0.0),
];

/// Settings that add points, other than `ScorePerTime`.
const OTHER_POINTS: [&str; 7] = [
    "ScorePerKill",
    "ScorePerHit",
    "ScorePerDamage",
    "ScorePerMidairDirect",
    "ScorePerAnyDirect",
    "ScorePerDistance",
    "MBSEnable",
];

/// Top-level settings that share one reason for not being converted.
struct Group {
    /// Settings that turn the group on. Without any, it is always on.
    switches: &'static [&'static str],
    /// Reason while every switch is at its default.
    idle: &'static str,
    /// Reason while the group is on.
    reason: &'static str,
    /// Each key, with the value KovaaKs uses if it is missing. The value is
    /// empty if it is not known.
    keys: &'static [(&'static str, &'static str)],
}

/// Builds a group that is always on.
const fn always(reason: &'static str, keys: &'static [(&'static str, &'static str)]) -> Group {
    Group {
        switches: &[],
        idle: "",
        reason,
        keys,
    }
}

/// Every known top-level setting. The first groups are converted, so their
/// reasons only apply to values that no rule could use.
static GROUPS: [Group; 21] = [
    always(
        "its value has no effect",
        &[
            ("Timelimit", "60"),
            ("Timescale", "1"),
            ("ScorePerKill", "0"),
            ("ScorePerHit", "0"),
            ("ScorePerDamage", "0"),
            ("ScorePerTime", "0"),
            ("ScoreLossPerMiss", "0"),
            ("ScoreMultAccuracy", "false"),
            ("EndChallengeAfterKills", "0"),
            ("PlayerProfile", ""),
            ("AddedBots", ""),
            ("MapName", ""),
        ],
    ),
    Group {
        switches: &["ScorePerDamage"],
        idle: "it has no effect without ScorePerDamage",
        reason: "its value has no effect",
        keys: &[("EnableOverDamage", "true")],
    },
    Group {
        switches: &["ScoreMultAccuracy"],
        idle: "it has no effect without ScoreMultAccuracy",
        reason: "its value has no effect",
        keys: &[("MultSqrtAcc", "false")],
    },
    always(
        "Aimbeast chooses challenge mode when a scenario is started, and only that mode has a time \
         limit",
        &[("IsChallenge", "")],
    ),
    always(
        "it does not seem to end runs in KovaaKs, so it is ignored",
        &[("ScoreToWin", "0")],
    ),
    always(
        "Aimbeast has no such score multiplier",
        &[
            ("ScoreMultDamageEfficiency", "false"),
            ("ScoreMultKillEfficiency", "false"),
        ],
    ),
    Group {
        switches: &["ScoreMultDamageEfficiency"],
        idle: "it has no effect without ScoreMultDamageEfficiency",
        reason: "Aimbeast has no such score multiplier",
        keys: &[("MultSqrtDamageEff", "false")],
    },
    always(
        "an Aimbeast scenario cannot take points away for this",
        &[
            ("ScoreLossPerDamageTaken", "0"),
            ("ScoreLossPerDeath", "0"),
            ("ScoreLossPerMidairDirected", "0"),
            ("ScoreLossPerAnyDirected", "0"),
            ("ScoreLossPerReload", "0"),
        ],
    ),
    always(
        "Aimbeast has no extra points for direct hits",
        &[("ScorePerMidairDirect", "0"), ("ScorePerAnyDirect", "0")],
    ),
    always(
        "Aimbeast cannot end a run after an amount of damage",
        &[("EndChallengeAfterDamage", "0")],
    ),
    always(
        "an Aimbeast scenario cannot add time for a kill",
        &[("TimeRefilledByKill", "0")],
    ),
    always(
        "Aimbeast has no protection against overshooting",
        &[("OvershotProtectionTimer", "0.25")],
    ),
    always(
        "an Aimbeast scenario cannot limit lives",
        &[("PlayerMaxLives", "0"), ("BotMaxLives", "0")],
    ),
    Group {
        switches: &["MBSEnable"],
        idle: "it has no effect without MBSEnable",
        reason: "movement-based scoring is not converted yet",
        keys: &[
            ("MBSEnable", "false"),
            ("MBSTime1", "0.5"),
            ("MBSTime2", "1"),
            ("MBSTime3", "1.5"),
            ("MBSTime1Mult", "1"),
            ("MBSTime2Mult", "2"),
            ("MBSTime3Mult", "3"),
            ("MBSFBInstead", "false"),
            ("MBSRequireEnemyAlive", "false"),
            ("MaxMBSScore", "0"),
        ],
    },
    Group {
        switches: &["ScorePerDistance"],
        idle: "it has no effect without ScorePerDistance",
        reason: "distance scoring is not converted yet",
        keys: &[
            ("ScorePerDistance", "0"),
            ("MaxDistanceTraveledScore", "0"),
            ("DistanceScoreCondition", "None"),
            ("DistScoreCondAcceptTime", "0.2"),
        ],
    },
    Group {
        switches: &["LockFOVRange"],
        idle: "it has no effect without LockFOVRange",
        reason: "the field of view is not converted yet",
        keys: &[
            ("LockFOVRange", "false"),
            ("LockedFOVMin", "60"),
            ("LockedFOVMax", "120"),
            ("LockedFOVScale", "Clamped Horizontal"),
        ],
    },
    Group {
        switches: &["IsTimeDilationActive", "IsTargetSizeActive"],
        idle: "it has no effect without IsTimeDilationActive or IsTargetSizeActive",
        reason: "Aimbeast has no adaptive difficulty",
        keys: &[
            ("IsTimeDilationActive", "false"),
            ("IsTargetSizeActive", "false"),
            ("PerformanceMetricType", ""),
            ("TimeDilationType", ""),
            ("MaxTargetSizeMultiplier", "2"),
            ("MinTargetSizeMultiplier", "0.1"),
            ("MaxTargetSpeedMultiplier", "2"),
            ("MinTargetSpeedMultiplier", "0.1"),
            ("PerformanceTarget", "0.5"),
            ("PerformanceThreshold", "0.01"),
            ("TimeDilationBaseMultiplier", "1"),
            ("TargetSizeBaseMultiplier", "1"),
            ("AdjustmentRate", "0.05"),
            ("AdjustmentInterval", "1.5"),
        ],
    },
    always(
        "characters, bots and their teams are not converted yet",
        &[
            ("PlayerCharacters", ""),
            ("BotCharacters", ""),
            ("PlayerTeam", "0"),
            ("BotTeams", ""),
            ("InvinciblePlayer", "false"),
            ("InvincibleBots", "false"),
            ("IsHeightLocked", "false"),
        ],
    ),
    always("maps are not converted yet", &[("MapScale", "0")]),
    always(
        "an Aimbeast scenario has no such setting",
        &[
            ("BlockProjectilePredictors", "false"),
            ("BlockCheats", "true"),
            ("BlockHealthbars", "false"),
            ("BlockHitMarkers", "false"),
            ("BlockHitSounds", "false"),
            ("BlockMissSounds", "false"),
            ("BlockFCT", "false"),
            ("ForceParticleEffectsOn", "false"),
            ("DisableCharacterSkinOverrides", ""),
        ],
    ),
    always(
        "it only describes the scenario; Aimbeast names a scenario after its file",
        &[
            ("Name", ""),
            ("Description", ""),
            ("AimTypeTag", ""),
            ("AimSubTypeTag", ""),
            ("AimTypeFlicking", ""),
            ("AimTypeProjectile", ""),
            ("AimTypePlayerMovement", ""),
            ("DifficultyTag", ""),
            ("SearchTags", ""),
            ("GameTag", ""),
            ("WeaponHeroTag", ""),
            ("AuthorsTag", ""),
            ("GameVersion", ""),
            ("ScenarioVersion", ""),
        ],
    ),
];

/// Returns the default of a known top-level setting.
fn default_of(key: &str) -> Option<&'static str> {
    GROUPS
        .iter()
        .flat_map(|group| group.keys)
        .find(|(known, _)| known.eq_ignore_ascii_case(key))
        .map(|(_, default)| *default)
}

/// Reads a number that is neither negative nor too large for the games.
fn parse_number(value: &str) -> Option<f64> {
    let number = value.trim().parse().ok()?;
    (0.0..=f64::from(f32::MAX))
        .contains(&number)
        .then_some(number)
}

/// Reads a true or false value like KovaaKs, which also accepts numbers.
fn parse_flag(value: &str) -> bool {
    value.eq_ignore_ascii_case("true")
        || value
            .trim()
            .parse::<f64>()
            .is_ok_and(|number| number != 0.0)
}

/// Tells whether a value, or each item of a list, means the same as a default.
fn is_default(value: &str, default: &str) -> bool {
    match default {
        "true" | "false" => parse_flag(value) == parse_flag(default),
        _ => value.split(';').all(|item| {
            item.eq_ignore_ascii_case(default)
                || parse_number(item).is_some_and(|number| parse_number(default) == Some(number))
        }),
    }
}

/// Shortens a value to what a report can show in a line.
fn shorten(value: &str) -> String {
    let mut characters = value.chars().filter(|character| !character.is_control());
    let mut shown: String = characters.by_ref().take(SHOWN_CHARACTERS).collect();
    if characters.next().is_some() {
        shown.push_str("...");
    }
    shown
}

/// Splits a name from its extension, if it has one of the given ones.
fn split_extension<'a>(name: &'a str, extensions: &[&str]) -> (&'a str, &'a str) {
    name.rsplit_once('.')
        .filter(|(_, found)| extensions.iter().any(|e| e.eq_ignore_ascii_case(found)))
        .unwrap_or((name, ""))
}

/// The settings of one block.
struct Settings<'a>(Vec<(&'a str, &'a str)>);

impl<'a> Settings<'a> {
    /// Collects the settings of a block.
    fn new(lines: &'a [Line]) -> Self {
        let pairs = lines.iter().filter_map(|line| match line {
            Line::Pair { key, value } => Some((key.as_str(), value.as_str())),
            Line::Other(_) => None,
        });
        Self(pairs.collect())
    }

    /// Keeps only the last one of repeated keys, which is the one that counts.
    fn without_repeats(self) -> Self {
        let repeated = |index: usize, key: &str| {
            let mut later = self.0[index + 1..].iter();
            later.any(|(other, _)| other.eq_ignore_ascii_case(key))
        };
        let pairs = self.0.iter().enumerate();
        let last = pairs.filter(|(index, (key, _))| !repeated(*index, key));
        Self(last.map(|(_, pair)| *pair).collect())
    }

    /// Returns the last value of a key that is set.
    fn get(&self, key: &str) -> Option<&'a str> {
        let mut pairs = self.0.iter().rev();
        pairs
            .find(|(found, _)| found.eq_ignore_ascii_case(key))
            .map(|(_, value)| *value)
    }

    /// Returns the value of a key or its default.
    fn text(&self, key: &str) -> &'a str {
        self.get(key).or(default_of(key)).unwrap_or_default()
    }

    /// Returns a number, if it is usable.
    fn number(&self, key: &str) -> Option<f64> {
        parse_number(self.text(key))
    }

    /// Returns a true or false value.
    fn flag(&self, key: &str) -> bool {
        parse_flag(self.text(key))
    }

    /// Returns the items of a list that are not empty.
    fn names(&self, key: &str) -> Vec<&'a str> {
        self.text(key)
            .split(';')
            .filter(|name| !name.is_empty())
            .collect()
    }

    /// Tells whether a top-level setting is missing or at its default.
    fn is_default(&self, key: &str) -> bool {
        self.get(key)
            .is_none_or(|value| default_of(key).is_some_and(|default| is_default(value, default)))
    }

    /// Describes a top-level setting, unless it is missing or at its default.
    fn describe(&self, key: &str) -> Option<String> {
        let value = self.get(key).filter(|_| !self.is_default(key))?;
        Some(format!("{key}={}", shorten(value)))
    }
}

/// Damage of every hit of the player.
struct HitDamage {
    /// Damage of a hit on the body.
    body: f64,
    /// Damage of a hit on the head.
    head: f64,
}

/// A KovaaKs scenario whose settings are being converted.
pub(super) struct Source<'a> {
    /// The whole scenario.
    document: &'a Document,
    /// Top-level settings without the unusable ones.
    top: Settings<'a>,
    /// Top-level settings with a bad number. They count as missing.
    unusable: Settings<'a>,
}

impl<'a> Source<'a> {
    /// Sorts the settings of a scenario.
    pub(super) fn new(document: &'a Document) -> Self {
        let (unusable, top) = Settings::new(&document.top)
            .without_repeats()
            .0
            .into_iter()
            .partition(|(key, value)| {
                NUMBERS
                    .iter()
                    .find(|(number, _)| number.eq_ignore_ascii_case(key))
                    .is_some_and(|(_, lowest)| {
                        parse_number(value).is_none_or(|number| number < f64::from(*lowest))
                    })
            });
        Self {
            document,
            top: Settings(top),
            unusable: Settings(unusable),
        }
    }

    /// Reads the settings that the model has.
    pub(super) fn read(&self, report: &mut Report) -> Result<Scenario, MissingKey> {
        Ok(Scenario {
            time_limit: self.time_limit(),
            infinite_time: Sourced::new(self.number("Timelimit") >= INFINITE_TIME, &["Timelimit"]),
            time_scale: Sourced::new(self.number("Timescale"), &["Timescale"]),
            kill_limit: self.kill_limit(),
            points: self.points(report),
            accuracy: self.accuracy(),
            character: self.name("PlayerProfile", &[])?,
            map: self.name("MapName", &["json", "map"])?,
            bots: self.bots()?,
        })
    }

    /// Completes the report: shows the values of the reported settings, and
    /// adds the settings and sections that nothing has reported yet.
    pub(super) fn account_for_rest(&self, report: &mut Report) {
        let reported: Vec<String> = report
            .entries
            .iter()
            .flat_map(|entry| entry.sources.clone())
            .collect();
        report.entries.retain_mut(|entry| {
            let general = entry.sources.is_empty();
            entry.sources = self.describe(&entry.sources);
            general || !entry.sources.is_empty()
        });
        self.report_unusable(report);
        self.report_groups(&reported, report);
        self.report_unknown(report);
        self.report_sections(report);
        report.defaults = self.count_defaults();
    }

    /// Describes the settings that are not at their defaults.
    fn describe<K: AsRef<str>>(&self, keys: &[K]) -> Vec<String> {
        keys.iter()
            .filter_map(|key| self.top.describe(key.as_ref()))
            .collect()
    }

    /// Reports settings whose number cannot be used.
    fn report_unusable(&self, report: &mut Report) {
        let unusable: Vec<_> = self
            .unusable
            .0
            .iter()
            .map(|(key, value)| format!("{key}={}", shorten(value)))
            .collect();
        for setting in &unusable {
            let reason = "this is not a usable number, so the default is used";
            report.add(&[setting], None, &[reason]);
        }
    }

    /// Reports known settings that nothing has `reported` yet.
    fn report_groups(&self, reported: &[String], report: &mut Report) {
        for group in &GROUPS {
            let left: Vec<_> = group
                .keys
                .iter()
                .map(|(key, _)| *key)
                .filter(|key| !reported.iter().any(|done| done == key))
                .collect();
            let sources = self.describe(&left);
            let idle = !group.switches.is_empty()
                && group.switches.iter().all(|key| self.top.is_default(key));
            if !sources.is_empty() {
                let sources: Vec<_> = sources.iter().map(String::as_str).collect();
                report.add(
                    &sources,
                    None,
                    &[if idle { group.idle } else { group.reason }],
                );
            }
        }
    }

    /// Reports settings that KovaaKs is not known to have.
    fn report_unknown(&self, report: &mut Report) {
        for (key, value) in &self.top.0 {
            if default_of(key).is_none() {
                let setting = format!("{}={}", shorten(key), shorten(value));
                report.add(&[&setting], None, &["this setting is not known"]);
            }
        }
    }

    /// Reports the profile sections, one entry for each kind, and the map.
    fn report_sections(&self, report: &mut Report) {
        let mut kinds: Vec<(&str, Vec<String>)> = Vec::new();
        for section in &self.document.sections {
            let name = Settings::new(&section.lines).get("Name");
            let name = shorten(name.unwrap_or("(no name)"));
            match kinds.iter_mut().find(|(kind, _)| *kind == section.name) {
                Some((_, names)) => names.push(name),
                None => kinds.push((&section.name, vec![name])),
            }
        }
        for (kind, names) in kinds {
            let source = format!("[{}] {}", shorten(kind), names.join(", "));
            report.add(&[&source], None, &[section_reason(kind)]);
        }
        report.add(&["[Map Data]"], None, &["maps are not converted yet"]);
    }

    /// Counts the settings that are at their defaults.
    fn count_defaults(&self) -> usize {
        let keys = self.top.0.iter().map(|(key, _)| key);
        keys.filter(|key| self.top.is_default(key)).count()
    }

    /// Returns a converted number. Unusable ones are at their default.
    fn number(&self, key: &str) -> f64 {
        self.top.number(key).unwrap_or_default()
    }

    /// Reads the time limit, whose meaning is uncertain at other time scales.
    fn time_limit(&self) -> Sourced<f64> {
        let mut limit = Sourced::new(self.number("Timelimit"), &["Timelimit"]);
        if !self.top.is_default("Timescale") {
            limit.add_caveat(
                "Timescale",
                "KovaaKs may count scaled seconds, so the run may last too long or too short",
            );
        }
        limit
    }

    /// Reads the number of kills that ends a run.
    fn kill_limit(&self) -> Sourced<Option<f64>> {
        let kills = self.number("EndChallengeAfterKills");
        Sourced::new((kills > 0.0).then_some(kills), &["EndChallengeAfterKills"])
    }

    /// Reads what gives and takes points.
    fn points(&self, report: &mut Report) -> Points {
        let mut per_body_hit = Sourced::new(self.number("ScorePerHit"), &["ScorePerHit"]);
        let mut per_headshot = per_body_hit.clone();
        if !self.top.is_default("ScorePerDamage") {
            let damage = self.hit_damage();
            let (body, head) = damage
                .as_ref()
                .map_or((1.0, 1.0), |hit| (hit.body, hit.head));
            self.add_damage_points(&mut per_body_hit, body, damage.is_some());
            self.add_damage_points(&mut per_headshot, head, damage.is_some());
        }
        Points {
            per_kill: Sourced::new(self.number("ScorePerKill"), &["ScorePerKill"]),
            per_body_hit,
            per_headshot,
            lost_per_miss: Sourced::new(self.number("ScoreLossPerMiss"), &["ScoreLossPerMiss"]),
            per_second_left: self.time_points(report),
        }
    }

    /// Adds the points for the damage of one hit to the points of that hit.
    fn add_damage_points(&self, points: &mut Sourced<f64>, damage: f64, known: bool) {
        points.value += self.number("ScorePerDamage") * damage;
        points.keys.push("ScorePerDamage");
        if !known {
            points.add_caveat(
                "ScorePerDamage",
                "the player's hits do not all do one known damage, so each hit counts as 1 damage",
            );
        }
        if !self.top.flag("EnableOverDamage") {
            points.add_caveat(
                "EnableOverDamage",
                "the hit that kills scores in full, not only for the health that was left",
            );
        }
    }

    /// Returns the damage of the player's hits, if it is always the same: one
    /// weapon, no abilities, no explosions, no charging and no damage lost to
    /// distance.
    fn hit_damage(&self) -> Option<HitDamage> {
        let character = self.profile("Character Profile", self.top.text("PlayerProfile"))?;
        let weapons = character.names("WeaponProfileNames");
        let name = weapons.first()?;
        let weapon = self.profile("Weapon Profile", name)?;
        let body = weapon.number("DamagePerShot")?;
        let one_weapon = weapons.iter().all(|other| other.eq_ignore_ascii_case(name))
            && character.names("AbilityProfileNames").is_empty()
            && weapon.names("AlsoShoot").is_empty()
            && weapon.names("ADSShoot").is_empty();
        let loses_damage = weapon.number("DamageAtMaxRange") != Some(body)
            && weapon
                .number("DamageFalloffStartDistance")
                .is_none_or(|start| start < OUT_OF_REACH);
        let varies = weapon.flag("Explosive") || weapon.text("Category") == "Charge";
        let head = if weapon.flag("HeadshotCapable") {
            body * weapon.number("HeadshotMultiplier")?
        } else {
            body
        };
        (one_weapon && !loses_damage && !varies).then_some(HitDamage { body, head })
    }

    /// Finds the settings of a profile. An exact match of the name wins over
    /// one that only differs in case.
    fn profile(&self, kind: &str, name: &str) -> Option<Settings<'a>> {
        let find = |matches: fn(&str, &str) -> bool| {
            let sections = self.document.sections.iter();
            sections
                .filter(|section| section.name == kind)
                .map(|section| Settings::new(&section.lines))
                .find(|profile| matches(profile.text("Name"), name))
        };
        find(|found, wanted| found == wanted).or_else(|| find(str::eq_ignore_ascii_case))
    }

    /// Reads the points for the time left. They are dropped if anything else
    /// gives points, because a target game may not be able to add the two.
    fn time_points(&self, report: &mut Report) -> Sourced<f64> {
        let keys = ["ScorePerTime"];
        let mut points = self.number("ScorePerTime");
        if points > 0.0 && OTHER_POINTS.iter().any(|key| !self.top.is_default(key)) {
            let reason = "Aimbeast cannot add points for the time left to other points";
            report.add(&keys, None, &[reason]);
            points = 0.0;
        }
        Sourced::new(points, &keys)
    }

    /// Reads how the accuracy changes the score. The square root only matters
    /// while the multiplier is on.
    fn accuracy(&self) -> Sourced<Accuracy> {
        let keys = ["ScoreMultAccuracy", "MultSqrtAcc"];
        match keys.map(|key| self.top.flag(key)) {
            [false, _] => Sourced::new(Accuracy::Ignored, &keys[..1]),
            [true, false] => Sourced::new(Accuracy::Multiplies, &keys[..1]),
            [true, true] => Sourced::new(Accuracy::MultipliesByRoot, &keys),
        }
    }

    /// Reads a name without its extension. It must not be empty.
    fn name(&self, key: &'static str, extensions: &[&str]) -> Result<Sourced<String>, MissingKey> {
        match split_extension(self.top.text(key), extensions).0 {
            "" => Err(MissingKey(key)),
            name => Ok(Sourced::new(name.to_owned(), &[key])),
        }
    }

    /// Counts the slots of each bot. Names that only differ in case are the
    /// same bot.
    fn bots(&self) -> Result<Sourced<Vec<BotSlots>>, MissingKey> {
        let key = "AddedBots";
        let mut bots = Sourced::new(Vec::<BotSlots>::new(), &[key]);
        for slot in self.top.names(key) {
            let (name, extension) = split_extension(slot, &["bot", "rot"]);
            match bots
                .value
                .iter_mut()
                .find(|bot| bot.name.eq_ignore_ascii_case(name))
            {
                Some(bot) => bot.slots += 1,
                None => bots.value.push(BotSlots {
                    name: name.to_owned(),
                    slots: 1,
                }),
            }
            if extension.eq_ignore_ascii_case("rot") {
                bots.add_caveat(key, "a bot rotation is written as if it were one bot");
            }
        }
        if bots.value.is_empty() {
            return Err(MissingKey(key));
        }
        Ok(bots)
    }
}

/// Says why a kind of section is not converted.
fn section_reason(kind: &str) -> &'static str {
    match kind {
        "Aim Profile" | "Bot Profile" | "Bot Rotation Profile" | "Dodge Profile" => {
            "bots are not converted yet"
        }
        "Character Profile" => "characters are not converted yet",
        "Weapon Profile" => "weapons are not converted yet",
        "Weapon Ability Profile"
        | "Movement Ability Profile"
        | "Melee Ability Profile"
        | "Sprint Ability Profile" => "abilities are not converted yet",
        _ => "this section is not known",
    }
}
