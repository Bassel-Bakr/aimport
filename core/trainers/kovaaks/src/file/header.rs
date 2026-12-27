//! The settings of a scenario before its sections (docs/kovaaks-sce-format.md, section 2).

use crate::file::format::{Document, Line};
use crate::file::kinds::pairs;
use crate::file::text::format_number;
use contracts::report::Report;
use contracts::scenario::Sourced;
use support::settings::{Group, Key, Numbers, Settings};

/// Lowest value of settings that must be more than 0.
const POSITIVE: f64 = f32::MIN_POSITIVE as f64;

/// Settings that must be numbers, with the lowest usable value of each.
const NUMBERS: [(&str, f64); 30] = [
    ("Timelimit", POSITIVE),
    ("Timescale", POSITIVE),
    ("TimeRefilledByKill", 0.0),
    ("ScorePerKill", 0.0),
    ("ScorePerHit", 0.0),
    ("ScorePerDamage", 0.0),
    ("ScorePerMidairDirect", 0.0),
    ("ScorePerAnyDirect", 0.0),
    ("ScorePerTime", 0.0),
    ("ScorePerDistance", 0.0),
    ("MaxDistanceTraveledScore", 0.0),
    ("MBSTime1", 0.0),
    ("MBSTime2", 0.0),
    ("MBSTime3", 0.0),
    ("MBSTime1Mult", 0.0),
    ("MBSTime2Mult", 0.0),
    ("MBSTime3Mult", 0.0),
    ("MaxMBSScore", 0.0),
    ("ScoreLossPerMiss", 0.0),
    ("ScoreLossPerDamageTaken", 0.0),
    ("ScoreLossPerDeath", 0.0),
    ("ScoreLossPerMidairDirected", 0.0),
    ("ScoreLossPerAnyDirected", 0.0),
    ("ScoreLossPerReload", 0.0),
    ("EndChallengeAfterKills", 0.0),
    ("EndChallengeAfterDamage", 0.0),
    ("PlayerMaxLives", 0.0),
    ("MapScale", POSITIVE),
    ("LockedFOVMin", 0.0),
    ("LockedFOVMax", 0.0),
];

/// Every known top-level setting.
static GROUPS: constants::Numbers<Vec<Group>> =
    constants::Numbers::new("kovaaks/settings/scenario");

/// Reads the table of the settings.
pub(crate) fn load() {
    GROUPS.load();
}

/// Reads the settings of a file.
pub(crate) fn read<'a>(document: &'a Document) -> Settings<'a> {
    Settings::new(
        pairs(&document.top).collect(),
        &GROUPS,
        &Numbers::new(NUMBERS),
    )
}

/// Reads a number that limits something, where 0 means no limit.
pub(crate) fn limit(top: &Settings, key: &str) -> Sourced<Option<f64>> {
    let limit = Some(top.number(key).unwrap_or_default()).filter(|limit| *limit > 0.0);
    top.sourced(limit, &[key])
}

/// Every setting with its default, in the order of the game.
const HEADER: [(&str, &str); 90] = [
    ("Name", ""),
    ("PlayerCharacters", ""),
    ("BotCharacters", ""),
    ("IsChallenge", "true"),
    ("OvershotProtectionTimer", "0.25"),
    ("Timelimit", "60.0"),
    ("PlayerProfile", ""),
    ("AddedBots", ""),
    ("PlayerMaxLives", "0"),
    ("BotMaxLives", ""),
    ("PlayerTeam", "1"),
    ("BotTeams", ""),
    ("ScoreToWin", "0.0"),
    ("ScorePerDamage", "0.0"),
    ("ScorePerHit", "0.0"),
    ("ScorePerKill", "0.0"),
    ("ScorePerMidairDirect", "0.0"),
    ("ScorePerAnyDirect", "0.0"),
    ("ScoreLossPerDamageTaken", "0.0"),
    ("ScoreLossPerDeath", "0.0"),
    ("ScoreLossPerMidairDirected", "0.0"),
    ("ScoreLossPerAnyDirected", "0.0"),
    ("ScoreMultAccuracy", "false"),
    ("ScoreMultDamageEfficiency", "false"),
    ("ScoreMultKillEfficiency", "false"),
    ("ScorePerTime", "0.0"),
    ("ScorePerDistance", "0.0"),
    ("MBSEnable", "false"),
    ("MBSTime1", "0.5"),
    ("MBSTime2", "1.0"),
    ("MBSTime3", "1.5"),
    ("MBSTime1Mult", "1.0"),
    ("MBSTime2Mult", "2.0"),
    ("MBSTime3Mult", "3.0"),
    ("MBSFBInstead", "false"),
    ("MBSRequireEnemyAlive", "false"),
    ("MaxDistanceTraveledScore", "0.0"),
    ("MaxMBSScore", "0.0"),
    ("DistanceScoreCondition", "None"),
    ("DistScoreCondAcceptTime", "0.2"),
    ("ScoreLossPerMiss", "0.0"),
    ("ScoreLossPerReload", "0.0"),
    ("MultSqrtAcc", "false"),
    ("MultSqrtDamageEff", "false"),
    ("EnableOverDamage", "true"),
    ("MapName", ""),
    ("MapScale", "1.0"),
    ("BlockProjectilePredictors", "false"),
    ("BlockCheats", "true"),
    ("InvinciblePlayer", "false"),
    ("InvincibleBots", "false"),
    ("Timescale", "1.0"),
    ("BlockHealthbars", "false"),
    ("TimeRefilledByKill", "0.0"),
    ("BlockHitMarkers", "false"),
    ("BlockHitSounds", "false"),
    ("BlockMissSounds", "false"),
    ("BlockFCT", "false"),
    ("LockFOVRange", "false"),
    ("LockedFOVMin", "60.0"),
    ("LockedFOVMax", "120.0"),
    ("LockedFOVScale", "Clamped Horizontal"),
    ("EndChallengeAfterKills", "0.0"),
    ("EndChallengeAfterDamage", "0.0"),
    ("ForceParticleEffectsOn", "false"),
    ("IsTimeDilationActive", "false"),
    ("IsTargetSizeActive", "false"),
    ("IsHeightLocked", "false"),
    ("PerformanceMetricType", "Accuracy"),
    ("TimeDilationType", "TargetDilation"),
    ("MaxTargetSizeMultiplier", "2.0"),
    ("MinTargetSizeMultiplier", "0.1"),
    ("MaxTargetSpeedMultiplier", "2.0"),
    ("MinTargetSpeedMultiplier", "0.1"),
    ("PerformanceTarget", "0.5"),
    ("PerformanceThreshold", "0.01"),
    ("TimeDilationBaseMultiplier", "1.0"),
    ("TargetSizeBaseMultiplier", "1.0"),
    ("AdjustmentRate", "0.05"),
    ("AdjustmentInterval", "1.5"),
    ("AimTypeTag", "Other"),
    ("AimSubTypeTag", "Other"),
    ("AimTypeFlicking", "false"),
    ("AimTypeProjectile", "false"),
    ("AimTypePlayerMovement", "false"),
    ("DifficultyTag", "3"),
    ("SearchTags", ""),
    ("Description", ""),
    ("GameVersion", "3.9.10"),
    ("ScenarioVersion", "Initial"),
];

/// Adds a setting that a file lacks, where the game writes it.
pub(crate) fn add(lines: &mut Vec<Line>, key: &str, value: &str) {
    let rank = |key: &str| HEADER.iter().position(|(own, _)| Key(own) == Key(key));
    let own = rank(key);
    let is_before = |line: &Line| match line {
        Line::Pair { key, .. } => rank(key).is_some_and(|rank| Some(rank) < own),
        _ => false,
    };
    let place = lines.iter().rposition(is_before).map_or(0, |last| last + 1);
    let line = Line::Pair {
        key: key.to_owned().into(),
        value: value.to_owned().into(),
    };
    lines.insert(place, line);
}

/// The settings of a scenario that is being written.
pub(crate) struct Header<'a> {
    /// Every setting in the order of the game.
    settings: [(&'static str, String); HEADER.len()],
    /// Says what each value became.
    pub(crate) report: &'a mut Report,
}

impl<'a> Header<'a> {
    /// Starts with the defaults of all settings.
    pub(crate) fn new(report: &'a mut Report) -> Self {
        Self {
            settings: HEADER.map(|(key, value)| (key, value.to_owned())),
            report,
        }
    }

    /// Returns the lines of the file.
    pub(crate) fn into_lines(self) -> Vec<Line<'static>> {
        let pairs = self.settings.into_iter().map(|(key, value)| Line::Pair {
            key: key.into(),
            value: value.into(),
        });
        pairs.chain([Line::Other("".into())]).collect()
    }

    /// Changes a setting.
    pub(crate) fn set(&mut self, key: &str, value: String) {
        let mut settings = self.settings.iter_mut();
        if let Some((_, old)) = settings.find(|(found, _)| *found == key) {
            *old = value;
        }
    }

    /// Writes a value as one setting and reports it.
    pub(crate) fn convert<T>(
        &mut self,
        value: &Sourced<T>,
        key: &str,
        text: String,
        reasons: &[&'static str],
    ) {
        let target = format!("{key} = {text}");
        self.report.add_value(value, Some(target), reasons);
        self.set(key, text);
    }

    /// Writes a number as one setting and reports it.
    pub(crate) fn convert_number(&mut self, value: &Sourced<f64>, key: &str) {
        self.convert(value, key, format_number(value.value), &[]);
    }

    /// Writes what ends a run after an amount of something. Nothing ends it if
    /// the source has settings for a limit that it never reaches.
    pub(crate) fn convert_limit(&mut self, limit: &Sourced<Option<f64>>, key: &str) {
        match limit.value {
            Some(amount) => self.convert(limit, key, format_number(amount), &[]),
            None => self.leave_out(limit, &[]),
        }
    }

    /// Reports a value that KovaaKs has nothing for.
    pub(crate) fn leave_out<T>(&mut self, value: &Sourced<T>, reasons: &[&'static str]) {
        self.report.add_value(value, None, reasons);
    }
}
