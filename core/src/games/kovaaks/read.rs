//! Reads a KovaaKs scenario into the shared model, and reports every setting
//! and section that the model has no place for.
//!
//! Defaults and score rules follow docs/kovaaks-decompiled.md, section 8, and
//! times and lives follow section 9. KovaaKs counts the time limit and the time
//! left in game seconds, of which `Timescale` pass in a real second.

use super::format::{Document, Line, Section};
use super::{CHALLENGE, INFINITE_TIME};
use crate::model::{Bots, HitDamage, Losses, Multipliers, Points, Scenario, Sourced};
use crate::report::Report;
use crate::settings::{Group, MissingKey, NOT_YET, Settings, parse_number, shorten};

/// Distance at which nearly all real weapons start to lose damage, which is
/// farther than any map is wide.
const OUT_OF_REACH: f64 = 100_000.0;

/// Lowest value of settings that must be more than 0.
const POSITIVE: f64 = f32::MIN_POSITIVE as f64;

/// Settings that must be numbers, with the lowest usable value of each.
const NUMBERS: [(&str, f64); 18] = [
    ("Timelimit", POSITIVE),
    ("Timescale", POSITIVE),
    ("TimeRefilledByKill", 0.0),
    ("ScorePerKill", 0.0),
    ("ScorePerHit", 0.0),
    ("ScorePerDamage", 0.0),
    ("ScorePerMidairDirect", 0.0),
    ("ScorePerAnyDirect", 0.0),
    ("ScorePerTime", 0.0),
    ("ScoreLossPerMiss", 0.0),
    ("ScoreLossPerDamageTaken", 0.0),
    ("ScoreLossPerDeath", 0.0),
    ("ScoreLossPerMidairDirected", 0.0),
    ("ScoreLossPerAnyDirected", 0.0),
    ("ScoreLossPerReload", 0.0),
    ("EndChallengeAfterKills", 0.0),
    ("EndChallengeAfterDamage", 0.0),
    ("PlayerMaxLives", 0.0),
];

/// Every known top-level setting.
static GROUPS: &[Group] = &[
    Group::in_model(&[
        ("Name", ""),
        ("Timelimit", "60"),
        ("Timescale", "1"),
        ("TimeRefilledByKill", "0"),
        ("ScorePerKill", "0"),
        ("ScorePerHit", "0"),
        ("ScorePerDamage", "0"),
        ("ScorePerMidairDirect", "0"),
        ("ScorePerAnyDirect", "0"),
        ("ScorePerTime", "0"),
        ("ScoreLossPerMiss", "0"),
        ("ScoreLossPerDamageTaken", "0"),
        ("ScoreLossPerDeath", "0"),
        ("ScoreLossPerMidairDirected", "0"),
        ("ScoreLossPerAnyDirected", "0"),
        ("ScoreLossPerReload", "0"),
        ("ScoreMultAccuracy", "false"),
        ("ScoreMultDamageEfficiency", "false"),
        ("ScoreMultKillEfficiency", "false"),
        ("EndChallengeAfterKills", "0"),
        ("EndChallengeAfterDamage", "0"),
        ("PlayerMaxLives", "0"),
        ("BotMaxLives", "0"),
        ("PlayerProfile", ""),
        ("AddedBots", ""),
        ("MapName", ""),
    ]),
    Group::in_model(&[("EnableOverDamage", "true")]).switched_by(
        &["ScorePerDamage"],
        "it has no effect without ScorePerDamage",
    ),
    Group::in_model(&[("MultSqrtAcc", "false")]).switched_by(
        &["ScoreMultAccuracy"],
        "it has no effect without ScoreMultAccuracy",
    ),
    Group::in_model(&[("MultSqrtDamageEff", "false")]).switched_by(
        &["ScoreMultDamageEfficiency"],
        "it has no effect without ScoreMultDamageEfficiency",
    ),
    Group::left_out(CHALLENGE, &[("IsChallenge", "")]),
    Group::left_out(
        "it does not seem to end runs in KovaaKs, so it is ignored",
        &[("ScoreToWin", "0")],
    ),
    Group::left_out(
        "movement-based scoring is not converted yet",
        &[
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
    )
    .switched_by(&["MBSEnable"], "it has no effect without MBSEnable"),
    Group::left_out(
        "distance scoring is not converted yet",
        &[
            ("ScorePerDistance", "0"),
            ("MaxDistanceTraveledScore", "0"),
            ("DistanceScoreCondition", "None"),
            ("DistScoreCondAcceptTime", "0.2"),
        ],
    )
    .switched_by(
        &["ScorePerDistance"],
        "it has no effect without ScorePerDistance",
    ),
    Group::left_out(
        "the field of view is not converted yet",
        &[
            ("LockFOVRange", "false"),
            ("LockedFOVMin", "60"),
            ("LockedFOVMax", "120"),
            ("LockedFOVScale", "Clamped Horizontal"),
        ],
    )
    .switched_by(&["LockFOVRange"], "it has no effect without LockFOVRange"),
    Group::left_out(
        "adaptive difficulty is not converted yet",
        &[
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
    )
    .switched_by(
        &["IsTimeDilationActive", "IsTargetSizeActive"],
        "it has no effect without IsTimeDilationActive or IsTargetSizeActive",
    ),
    Group::left_out(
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
    Group::left_out("maps are not converted yet", &[("MapScale", "0")]),
    Group::left_out(
        NOT_YET,
        &[
            ("OvershotProtectionTimer", "0.25"),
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
    Group::left_out(
        "it only describes the scenario",
        &[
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

/// Splits a name from its extension, if it has one of the given ones.
fn split_extension<'a>(name: &'a str, extensions: &[&str]) -> (&'a str, &'a str) {
    name.rsplit_once('.')
        .filter(|(_, found)| extensions.iter().any(|e| e.eq_ignore_ascii_case(found)))
        .unwrap_or((name, ""))
}

/// Returns the items of a list that are not empty.
fn split_names(list: &str) -> Vec<&str> {
    list.split(';').filter(|name| !name.is_empty()).collect()
}

/// Returns the keys and values of a block.
fn pairs(lines: &[Line]) -> Vec<(String, String)> {
    let pairs = lines.iter().filter_map(|line| match line {
        Line::Pair { key, value } => Some((key.clone(), value.clone())),
        Line::Other(_) => None,
    });
    pairs.collect()
}

/// Reads a scenario into the model, and reports the settings and sections that
/// the model has no place for.
pub(super) fn read(document: &Document, file_name: &str) -> Result<(Scenario, Report), MissingKey> {
    let source = Source {
        sections: &document.sections,
        top: Settings::new(pairs(&document.top), GROUPS, &NUMBERS),
    };
    let mut report = Report::default();
    source.top.account_for_all(&mut report);
    source.report_sections(&mut report);
    Ok((source.read(file_name)?, report))
}

/// A KovaaKs scenario that is being read.
struct Source<'a> {
    /// Profile sections.
    sections: &'a [Section],
    /// Top-level settings.
    top: Settings,
}

impl Source<'_> {
    /// Reads the settings that the model has.
    fn read(&self, file_name: &str) -> Result<Scenario, MissingKey> {
        let infinite = self.number("Timelimit") >= INFINITE_TIME;
        let name = Some(self.top.text("Name")).filter(|name| !name.is_empty());
        Ok(Scenario {
            name: self
                .top
                .sourced(name.unwrap_or(file_name).to_owned(), &["Name"]),
            time_limit: self.time_limit(),
            infinite_time: self.top.sourced(infinite, &["Timelimit"]),
            time_per_kill: self.top.sourced_number("TimeRefilledByKill"),
            time_scale: self.top.sourced_number("Timescale"),
            kill_limit: self.limit("EndChallengeAfterKills"),
            damage_limit: self.limit("EndChallengeAfterDamage"),
            player_lives: self.limit("PlayerMaxLives"),
            bot_lives: self.bot_lives(),
            points: self.points(),
            losses: self.losses(),
            multipliers: self.multipliers(),
            character: self.name("PlayerProfile", &[])?,
            map: self.name("MapName", &["json", "map"])?,
            bots: self.bots()?,
            ..Scenario::default()
        })
    }

    /// Returns a number. Unusable ones are at their default.
    fn number(&self, key: &str) -> f64 {
        self.top.number(key).unwrap_or_default()
    }

    /// Reads the time limit. At a time scale of 0, which counts as the default
    /// 1, the game does not divide it either.
    fn time_limit(&self) -> Sourced<f64> {
        let limit = self.number("Timelimit") / self.number("Timescale");
        self.top.sourced(limit, &["Timelimit", "Timescale"])
    }

    /// Reads the points for the time left.
    fn per_second_left(&self) -> Sourced<f64> {
        let mut points = self.top.sourced_number("ScorePerTime");
        points.value *= self.number("Timescale");
        points
    }

    /// Reads a number that limits a run, where 0 means no limit.
    fn limit(&self, key: &str) -> Sourced<Option<f64>> {
        let limit = Some(self.number(key)).filter(|limit| *limit > 0.0);
        self.top.sourced(limit, &[key])
    }

    /// Reads the lives of the bot in each slot. Invincible bots have no limit,
    /// as they never lose one.
    fn bot_lives(&self) -> Sourced<Vec<f64>> {
        let key = "BotMaxLives";
        if self.top.flag("InvincibleBots") {
            let lives = self.top.sourced(Vec::new(), &[key]);
            return lives.caveat("the bots are invincible, so they never lose a life");
        }
        let lives = self.top.text(key).split(';');
        let lives = lives.map(|lives| parse_number(lives).unwrap_or_default());
        self.top.sourced(lives.collect(), &[key])
    }

    /// Reads what gives points.
    fn points(&self) -> Points {
        let per_hit = self.top.sourced_number("ScorePerHit");
        let capped = !self.top.flag("EnableOverDamage");
        let others = ["ScorePerDistance", "MBSEnable"];
        Points {
            per_kill: self.top.sourced_number("ScorePerKill"),
            per_body_hit: per_hit.clone(),
            per_headshot: per_hit,
            per_damage: self.top.sourced_number("ScorePerDamage"),
            capped_damage: self.top.sourced(capped, &["EnableOverDamage"]),
            hit_damage: self.hit_damage(),
            per_midair_direct: self.top.sourced_number("ScorePerMidairDirect"),
            per_any_direct: self.top.sourced_number("ScorePerAnyDirect"),
            per_second_left: self.per_second_left(),
            others: others.iter().any(|key| !self.top.is_default(key)),
            ..Points::default()
        }
    }

    /// Returns the damage of the player's hits, if it is always the same: one
    /// weapon, no abilities, no explosions, no charging and no damage lost to
    /// distance.
    fn hit_damage(&self) -> Option<HitDamage> {
        let character = self.profile("Character Profile", self.top.text("PlayerProfile"))?;
        let weapons = split_names(character.text("WeaponProfileNames"));
        let name = weapons.first()?;
        let weapon = self.profile("Weapon Profile", name)?;
        let body = weapon.number("DamagePerShot")?;
        let one_weapon = weapons.iter().all(|other| other.eq_ignore_ascii_case(name))
            && split_names(character.text("AbilityProfileNames")).is_empty()
            && split_names(weapon.text("AlsoShoot")).is_empty()
            && split_names(weapon.text("ADSShoot")).is_empty();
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
    fn profile(&self, kind: &str, name: &str) -> Option<Settings> {
        let find = |matches: fn(&str, &str) -> bool| {
            let sections = self.sections.iter();
            sections
                .filter(|section| section.name == kind)
                .map(|section| Settings::new(pairs(&section.lines), &[], &[]))
                .find(|profile| matches(profile.text("Name"), name))
        };
        find(|found, wanted| found == wanted).or_else(|| find(str::eq_ignore_ascii_case))
    }

    /// Reads what takes points away.
    fn losses(&self) -> Losses {
        Losses {
            per_miss: self.top.sourced_number("ScoreLossPerMiss"),
            per_damage_taken: self.top.sourced_number("ScoreLossPerDamageTaken"),
            per_death: self.top.sourced_number("ScoreLossPerDeath"),
            per_midair_direct_taken: self.top.sourced_number("ScoreLossPerMidairDirected"),
            per_any_direct_taken: self.top.sourced_number("ScoreLossPerAnyDirected"),
            per_reload: self.top.sourced_number("ScoreLossPerReload"),
        }
    }

    /// Reads what the score is multiplied by.
    fn multipliers(&self) -> Multipliers {
        let kills = "ScoreMultKillEfficiency";
        Multipliers {
            accuracy: self.multiplier("ScoreMultAccuracy", "MultSqrtAcc"),
            damage_efficiency: self.multiplier("ScoreMultDamageEfficiency", "MultSqrtDamageEff"),
            kill_efficiency: self.top.sourced(f64::from(self.top.flag(kills)), &[kills]),
            ..Multipliers::default()
        }
    }

    /// Reads the power of a multiplier from its switch and from the setting
    /// that takes its square root, which only matters while it is on.
    fn multiplier(&self, switch: &str, root: &str) -> Sourced<f64> {
        match [switch, root].map(|key| self.top.flag(key)) {
            [false, _] => self.top.sourced(0.0, &[switch]),
            [true, false] => self.top.sourced(1.0, &[switch]),
            [true, true] => self.top.sourced(0.5, &[switch, root]),
        }
    }

    /// Reads a name without its extension. It must not be empty.
    fn name(&self, key: &'static str, extensions: &[&str]) -> Result<Sourced<String>, MissingKey> {
        match split_extension(self.top.text(key), extensions).0 {
            "" => Err(MissingKey(key)),
            name => Ok(self.top.sourced(name.to_owned(), &[key])),
        }
    }

    /// Reads the bot in each slot. The weight of a bot is its number of slots.
    fn bots(&self) -> Result<Sourced<Bots>, MissingKey> {
        let key = "AddedBots";
        let mut bots = Bots::default();
        let mut has_rotation = false;
        for slot in split_names(self.top.text(key)) {
            let (name, extension) = split_extension(slot, &["bot", "rot"]);
            bots.add(name, 1.0);
            bots.count += 1;
            has_rotation |= extension.eq_ignore_ascii_case("rot");
        }
        if bots.kinds.is_empty() {
            return Err(MissingKey(key));
        }
        let bots = self.top.sourced(bots, &[key]);
        Ok(if has_rotation {
            bots.caveat("a bot rotation is written as if it were one bot")
        } else {
            bots
        })
    }

    /// Reports the profile sections, one entry for each kind, and the map.
    fn report_sections(&self, report: &mut Report) {
        let mut kinds: Vec<(&str, Vec<String>)> = Vec::new();
        for section in self.sections {
            let profile = Settings::new(pairs(&section.lines), &[], &[]);
            let name = shorten(profile.get("Name").unwrap_or("(no name)"));
            match kinds.iter_mut().find(|(kind, _)| *kind == section.name) {
                Some((_, names)) => names.push(name),
                None => kinds.push((&section.name, vec![name])),
            }
        }
        for (kind, names) in kinds {
            let source = format!("[{}] {}", shorten(kind), names.join(", "));
            report.add(&[source], None, &[section_reason(kind)]);
        }
        let map = "[Map Data]".to_owned();
        report.add(&[map], None, &["maps are not converted yet"]);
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
