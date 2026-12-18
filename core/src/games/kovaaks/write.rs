//! Writes the shared model as a KovaaKs scenario, and reports what each value
//! became.
//!
//! The settings are those of a file from KovaaKs 3.9.10, in its order
//! (docs/kovaaks-sce-format.md, section 2). Settings that no rule sets keep
//! their defaults.

use super::format::{Document, Line, Map};
use super::{CHALLENGE, INFINITE_TIME};
use crate::model::{Bots, Losses, Multipliers, Points, Scenario, Sourced};
use crate::report::{NO_POINTS, Report};

/// Most slots for bots that are written.
const MOST_SLOTS: i32 = 1000;

/// Map without any geometry.
const EMPTY_MAP: &str =
    "{\r\n    \"materialSets\": [],\r\n    \"objects\": [],\r\n    \"version\": \"1.0.0\"\r\n}";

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
    ("MapScale", "4.0"),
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

/// Writes a scenario and reports what each value became.
pub(super) fn write(model: &Scenario, report: &mut Report) -> Document {
    let mut writer = Writer {
        header: HEADER.map(|(key, value)| (key, value.to_owned())),
        report,
    };
    writer.write_score(model);
    writer.write_session(model);
    writer.write_names(model);
    let pairs = writer.header.into_iter().map(|(key, value)| Line::Pair {
        key: key.to_owned(),
        value,
    });
    Document {
        top: pairs.chain([Line::Other(String::new())]).collect(),
        sections: Vec::new(),
        map: Map::Json(EMPTY_MAP.to_owned()),
    }
}

/// Writes a number like the game, with up to six decimals and at least one.
fn format_number(number: f64) -> String {
    let text = format!("{number:.6}");
    let text = text.trim_end_matches('0');
    let zero = if text.ends_with('.') { "0" } else { "" };
    format!("{text}{zero}")
}

/// Replaces characters that would end a line.
fn clean(name: &str) -> String {
    name.replace(char::is_control, "_")
}

/// Divides the slots between the bots by weight. The bots with the largest
/// remainders get the slots that are left.
fn share_slots(bots: &Bots, slots: i32) -> Vec<usize> {
    let total: f64 = bots.kinds.iter().map(|kind| kind.weight).sum();
    let exact = |kind: usize| bots.kinds[kind].weight / total * f64::from(slots);
    let mut shares: Vec<_> = (0..bots.kinds.len())
        .map(|kind| exact(kind) as usize)
        .collect();
    let mut order: Vec<_> = (0..shares.len()).collect();
    order.sort_by(|a, b| exact(*b).fract().total_cmp(&exact(*a).fract()));
    let left = (slots as usize).saturating_sub(shares.iter().sum());
    for kind in order.into_iter().take(left) {
        shares[kind] += 1;
    }
    shares
}

/// A scenario that is being written.
struct Writer<'a> {
    /// Every setting in the order of the game.
    header: [(&'static str, String); HEADER.len()],
    /// Says what each value became.
    report: &'a mut Report,
}

impl Writer<'_> {
    /// Changes a setting.
    fn set(&mut self, key: &str, value: String) {
        let mut header = self.header.iter_mut();
        if let Some((_, old)) = header.find(|(found, _)| *found == key) {
            *old = value;
        }
    }

    /// Writes a value as one setting and reports it.
    fn convert<T>(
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
    fn convert_number(&mut self, value: &Sourced<f64>, key: &str) {
        self.convert(value, key, format_number(value.value), &[]);
    }

    /// Writes what ends a run after an amount of something. Nothing ends it if
    /// the source has settings for a limit that it never reaches.
    fn convert_limit(&mut self, limit: &Sourced<Option<f64>>, key: &str) {
        match limit.value {
            Some(amount) => self.convert(limit, key, format_number(amount), &[]),
            None => self.leave_out(limit, &[]),
        }
    }

    /// Reports a value that KovaaKs has nothing for.
    fn leave_out<T>(&mut self, value: &Sourced<T>, reasons: &[&'static str]) {
        self.report.add_value(value, None, reasons);
    }

    /// Writes the settings about the session and the end of a run.
    fn write_session(&mut self, model: &Scenario) {
        let target = Some("IsChallenge = true".to_owned());
        self.report.add(&[], target, &[CHALLENGE]);
        self.write_time_limit(model);
        self.convert_number(&model.time_scale, "Timescale");
        self.convert_number(&model.time_per_kill, "TimeRefilledByKill");
        self.convert_limit(&model.kill_limit, "EndChallengeAfterKills");
        self.convert_limit(&model.damage_limit, "EndChallengeAfterDamage");
        let reason = "KovaaKs cannot end a run after a number of misses";
        self.leave_out(&model.miss_limit, &[reason]);
        let lives = model.player_lives.value.unwrap_or_default();
        self.convert(
            &model.player_lives,
            "PlayerMaxLives",
            lives.to_string(),
            &[],
        );
        let reason = "the lives of bots are not converted yet";
        self.leave_out(&model.bot_lives, &[reason]);
    }

    /// Writes the time limit in game seconds, which is very long if a run has
    /// no end.
    fn write_time_limit(&mut self, model: &Scenario) {
        let key = "Timelimit";
        let limit = model.time_limit.value * model.time_scale.value;
        if model.infinite_time.value {
            let text = format_number(limit.max(INFINITE_TIME));
            self.convert(&model.infinite_time, key, text, &[]);
        } else {
            let sources = model.time_limit.clone().with(&model.time_scale);
            self.convert(&sources, key, format_number(limit), &[]);
        }
    }

    /// Writes what gives points, takes them away and multiplies them.
    fn write_score(&mut self, model: &Scenario) {
        let points = &model.points;
        let hit = self.write_hits(points);
        self.convert_number(&points.per_damage, "ScorePerDamage");
        let over_damage = !points.capped_damage.value;
        let text = over_damage.to_string();
        self.convert(&points.capped_damage, "EnableOverDamage", text, &[]);
        self.convert_number(&points.per_midair_direct, "ScorePerMidairDirect");
        self.convert_number(&points.per_any_direct, "ScorePerAnyDirect");
        self.write_losses(&model.losses);
        self.write_multipliers(&model.multipliers);
        let others = [
            hit,
            points.per_damage.value,
            points.per_midair_direct.value,
            points.per_any_direct.value,
            points.per_second_left.value,
        ];
        let only_kills = others.iter().all(|points| *points == 0.0);
        if only_kills
            && !points.others
            && points.per_kill.value > 0.0
            && !points.by_lifetime.value
            && model.kill_limit.value.is_some()
            && model.multipliers.time_left.value > 0.0
        {
            self.write_race(model);
        } else {
            self.write_kills(model);
        }
        if only_kills && points.per_kill.value == 0.0 {
            self.report.add(&[], None, &[NO_POINTS]);
        }
    }

    /// Writes the score of a run that is multiplied by the time left. As each
    /// finished run has the same kills, points for the time left rank them in
    /// the same order.
    fn write_race(&mut self, model: &Scenario) {
        let time = &model.multipliers.time_left;
        let score = time.clone().with(&model.points.per_kill);
        let reason = "KovaaKs cannot multiply by the time left, but points for it rank finished runs \
                      in the same order";
        self.convert(&score, "ScorePerTime", format_number(1.0), &[reason]);
        let reason = "KovaaKs cannot weigh misses against the time left like this, so they cost \
                      nothing";
        self.leave_out(&model.losses.per_miss, &[reason]);
    }

    /// Writes the points for kills, for the time left and for misses.
    fn write_kills(&mut self, model: &Scenario) {
        let points = &model.points;
        let kill = points.per_kill.clone().with(&points.by_lifetime);
        let text = format_number(kill.value);
        let reasons: &[_] = if points.by_lifetime.value {
            &["KovaaKs cannot divide the points for a kill by the lifetime of the bot"]
        } else {
            &[]
        };
        self.convert(&kill, "ScorePerKill", text, reasons);
        let per_game_second = points.per_second_left.value / model.time_scale.value;
        let text = format_number(per_game_second);
        self.convert(&points.per_second_left, "ScorePerTime", text, &[]);
        self.convert_number(&model.losses.per_miss, "ScoreLossPerMiss");
        let reason = "KovaaKs can add points for the time left, but not multiply by it";
        self.leave_out(&model.multipliers.time_left, &[reason]);
    }

    /// Writes the points for hits and returns them. KovaaKs gives the same
    /// points wherever a hit lands.
    fn write_hits(&mut self, points: &Points) -> f64 {
        let (body, head) = (&points.per_body_hit, &points.per_headshot);
        let both = body.clone().with(head).with(&points.only_headshots);
        let (hit, reasons): (_, &[_]) = if points.only_headshots.value {
            let reason = "only headshots count, so the bots must only take headshots, but bots are \
                          not converted yet";
            (head.value, &[reason])
        } else if body.value != head.value {
            let reason = "KovaaKs gives the same points for all hits, so headshots count as body \
                          hits";
            (body.value, &[reason])
        } else {
            (body.value, &[])
        };
        self.convert(&both, "ScorePerHit", format_number(hit), reasons);
        hit
    }

    /// Writes what takes points away, except for misses.
    fn write_losses(&mut self, losses: &Losses) {
        self.convert_number(&losses.per_damage_taken, "ScoreLossPerDamageTaken");
        self.convert_number(&losses.per_death, "ScoreLossPerDeath");
        let direct = &losses.per_midair_direct_taken;
        self.convert_number(direct, "ScoreLossPerMidairDirected");
        self.convert_number(&losses.per_any_direct_taken, "ScoreLossPerAnyDirected");
        self.convert_number(&losses.per_reload, "ScoreLossPerReload");
    }

    /// Writes what the score is multiplied by, except for the time left.
    fn write_multipliers(&mut self, multipliers: &Multipliers) {
        let root = Some("MultSqrtAcc");
        self.write_multiplier(&multipliers.accuracy, "ScoreMultAccuracy", root);
        let root = Some("MultSqrtDamageEff");
        let damage = &multipliers.damage_efficiency;
        self.write_multiplier(damage, "ScoreMultDamageEfficiency", root);
        let kills = &multipliers.kill_efficiency;
        self.write_multiplier(kills, "ScoreMultKillEfficiency", None);
        for missing in [
            &multipliers.critical_rate,
            &multipliers.damage_done,
            &multipliers.kills_per_death,
        ] {
            self.leave_out(missing, &["KovaaKs has no such score multiplier"]);
        }
    }

    /// Writes a multiplier as its switch and the setting that takes its square
    /// root, if there is one.
    fn write_multiplier(&mut self, power: &Sourced<f64>, switch: &str, root: Option<&str>) {
        let is_root = power.value < 1.0;
        let reasons: &[_] = if power.value > 1.0 {
            &["KovaaKs multiplies by this once, and the source does it twice"]
        } else {
            &[]
        };
        let text = (power.value > 0.0).to_string();
        match root.filter(|_| is_root && power.value > 0.0) {
            Some(root) => {
                let target = format!("{switch} = {text}, {root} = true");
                self.report.add_value(power, Some(target), reasons);
                self.set(switch, text);
                self.set(root, true.to_string());
            }
            None => self.convert(power, switch, text, reasons),
        }
    }

    /// Writes the names of the scenario, the character, the map and the bots.
    fn write_names(&mut self, model: &Scenario) {
        self.convert(&model.name, "Name", clean(&model.name.value), &[]);
        let character = clean(&model.character.value);
        self.set("PlayerCharacters", character.clone());
        let reason = "characters are not converted yet, so the new file has none with this name";
        self.convert(&model.character, "PlayerProfile", character, &[reason]);
        let map = format!("{}.json", clean(&model.map.value));
        let reason = "maps are not converted yet, so the new file has an empty one";
        self.convert(&model.map, "MapName", map, &[reason]);
        if let Some(geometry) = &model.geometry {
            self.report
                .add_value(geometry, None, &["maps are not converted yet"]);
        }
        self.write_bots(&model.bots);
    }

    /// Writes one name for each slot, and settings for each slot that mean the
    /// same as none.
    fn write_bots(&mut self, bots: &Sourced<Bots>) {
        let slots = bots.value.count.min(MOST_SLOTS);
        let shares = share_slots(&bots.value, slots);
        let kinds = bots.value.kinds.iter();
        let files = kinds.map(|kind| format!("{}.bot", clean(&kind.name).replace(';', "_")));
        let used = files.zip(shares.iter().copied());
        let used: Vec<(String, usize)> = used.filter(|(_, share)| *share > 0).collect();
        let added: Vec<_> = used
            .iter()
            .flat_map(|(file, share)| vec![file.as_str(); *share])
            .collect();
        let files: Vec<_> = used.iter().map(|(file, _)| file.as_str()).collect();
        let mut reasons =
            vec!["bots are not converted yet, so the new file has none with these names"];
        if shares.contains(&0) {
            reasons.push("KovaaKs has one bot in each slot, so some bots have no place");
        }
        if slots < bots.value.count {
            reasons.push("aimport writes at most 1000 bots");
        }
        self.convert(bots, "AddedBots", added.join(";"), &reasons);
        self.set("BotCharacters", files.join(";"));
        self.set("BotMaxLives", vec!["0"; added.len()].join(";"));
        self.set("BotTeams", vec!["2"; added.len()].join(";"));
    }
}
