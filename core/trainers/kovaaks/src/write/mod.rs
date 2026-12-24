//! Writes the shared model as a KovaaKs scenario, which has everything in one
//! file, and reports what each value became.
//!
//! The settings are those of a file from KovaaKs 3.9.10, in its order
//! (docs/kovaaks-sce-format.md, section 2). Settings that no rule sets keep
//! their defaults.

pub(crate) mod profiles;

use crate::CHALLENGE;
use crate::INFINITE_TIME;
use crate::STEEPEST_SLOPE;
use crate::file::format::Document;
use crate::file::format::Line;
use crate::file::format::Map;
use crate::file::sections::Sections;
use crate::write::profiles::NAME_ONLY;
use crate::write::profiles::NewBots;
use contracts::model::Losses;
use contracts::model::Multipliers;
use contracts::model::Points;
use contracts::model::Scenario;
use contracts::model::Sourced;
use contracts::model::map;
use contracts::model::profiles::Movement;
use contracts::model::profiles::Player;
use contracts::model::profiles::Range;
use contracts::report::NO_POINTS;
use contracts::report::Report;
use physics::obstacles::Obstacles;

/// Reason for a map with a slope that is a floor in only one of the games.
const OTHER_SLOPES: &str = "KovaaKs lets everybody walk up slopes of up to 44.8 degrees, so some of this map can be \
                            walked up by others than before";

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

/// Writes a scenario and reports what each value became.
pub(crate) fn write(model: &Scenario, report: &mut Report) -> Document<'static> {
    let mut writer = Writer {
        header: HEADER.map(|(key, value)| (key, value.to_owned())),
        report,
    };
    let mut sections = Sections::default();
    writer.write_score(model);
    writer.write_session(model);
    writer.convert(&model.name, "Name", clean(&model.name.value), &[]);
    let player = crate::write::profiles::player(model);
    writer.write_player(model, &player, &mut sections);
    let bots = writer.write_bots(model, &player.value, &mut sections);
    let map = writer.write_map(model, &player.value, &bots);
    let pairs = writer.header.into_iter().map(|(key, value)| Line::Pair {
        key: key.into(),
        value: value.into(),
    });
    Document {
        top: pairs.chain([Line::Other("".into())]).collect(),
        sections: sections.into_sections(),
        map: Map::Json(map.into()),
    }
}

/// Writes a number like the game, with up to six decimals and at least one.
pub(crate) fn format_number(number: f64) -> String {
    let text = format!("{number:.6}");
    let text = text.trim_end_matches('0');
    let zero = if text.ends_with('.') { "0" } else { "" };
    format!("{text}{zero}")
}

/// Replaces characters that would end a line.
pub(crate) fn clean(name: &str) -> String {
    name.replace(char::is_control, "_")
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
        self.write_field_of_view(&model.field_of_view);
        let lives = crate::weapon::misses::lives(model).to_string();
        let reasons = crate::weapon::misses::reasons(model);
        let key = "PlayerMaxLives";
        self.convert(&model.miss_limit, key, lives.clone(), &reasons);
        self.convert(&model.player_lives, key, lives, &[]);
    }

    /// Writes the limits of the horizontal field of view.
    fn write_field_of_view(&mut self, limits: &Sourced<Option<Range>>) {
        let Some(Range { min, max }) = limits.value else {
            return self.leave_out(limits, &[]);
        };
        let [min, max] = [min, max].map(format_number);
        let target = format!("LockFOVRange = true, LockedFOVMin = {min}, LockedFOVMax = {max}");
        self.report.add_value(limits, Some(target), &[]);
        self.set("LockFOVRange", true.to_string());
        self.set("LockedFOVMin", min);
        self.set("LockedFOVMax", max);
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
        let hit = self.write_hits(model);
        self.convert_number(&points.per_damage, "ScorePerDamage");
        let over_damage = !points.capped_damage.value;
        let text = over_damage.to_string();
        self.convert(&points.capped_damage, "EnableOverDamage", text, &[]);
        self.convert_number(&points.per_midair_direct, "ScorePerMidairDirect");
        self.convert_number(&points.per_any_direct, "ScorePerAnyDirect");
        self.write_distance(points);
        self.write_strafes(points);
        self.write_losses(&model.losses);
        self.write_multipliers(&model.multipliers);
        let others = [
            hit,
            points.per_damage.value,
            points.per_midair_direct.value,
            points.per_any_direct.value,
            points.per_second_left.value,
            points.per_distance.value,
        ];
        let only_kills = others.iter().all(|points| *points == 0.0) && points.strafes.is_none();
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

    /// Writes the points for the distance and their limit.
    fn write_distance(&mut self, points: &Points) {
        self.convert_number(&points.per_distance, "ScorePerDistance");
        self.convert_limit(&points.most_for_distance, "MaxDistanceTraveledScore");
    }

    /// Writes the points for strafes.
    fn write_strafes(&mut self, points: &Points) {
        let Some(strafes) = &points.strafes else {
            return;
        };
        let value = &strafes.value;
        let mut pairs = vec![
            ("MBSEnable".to_owned(), true.to_string()),
            ("MBSFBInstead".to_owned(), value.ahead.to_string()),
            (
                "MBSRequireEnemyAlive".to_owned(),
                value.needs_bot.to_string(),
            ),
            (
                "MaxMBSScore".to_owned(),
                format_number(value.most.unwrap_or_default()),
            ),
        ];
        for (number, tier) in (1..).zip(value.tiers) {
            pairs.push((format!("MBSTime{number}"), format_number(tier.end)));
            pairs.push((format!("MBSTime{number}Mult"), format_number(tier.factor)));
        }
        let shown = Vec::from_iter(pairs.iter().map(|(key, text)| format!("{key} = {text}")));
        self.report.add_value(strafes, Some(shown.join(", ")), &[]);
        for (key, text) in pairs {
            self.set(&key, text);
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
    fn write_hits(&mut self, model: &Scenario) -> f64 {
        let points: &Points = &model.points;
        let (body, head) = (&points.per_body_hit, &points.per_headshot);
        let both = body.clone().with(head).with(&points.only_headshots);
        let (hit, reasons): (_, &[_]) = if points.only_headshots.value {
            if crate::write::profiles::have_heads(model) {
                (head.value, &[])
            } else {
                let reason = "only headshots count, but some bots have no head, so all hits on \
                              them count";
                (head.value, &[reason])
            }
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

    /// Writes the player with the weapons.
    fn write_player(
        &mut self,
        model: &Scenario,
        player: &Sourced<Player>,
        sections: &mut Sections,
    ) {
        let name = crate::write::profiles::write_player(model, player, sections, self.report);
        let reasons: &[_] = if model.player.is_some() {
            &[]
        } else {
            &[NAME_ONLY]
        };
        self.set("PlayerCharacters", name.clone());
        self.convert(&model.character, "PlayerProfile", name, reasons);
    }

    /// Writes the bots, what is in each slot, and the settings for each slot.
    fn write_bots(
        &mut self,
        model: &Scenario,
        player: &Player,
        sections: &mut Sections,
    ) -> NewBots {
        let new = crate::write::profiles::write_bots(model, player, sections, self.report);
        let bots = &model.bots;
        let mut slots = crate::file::slots::fill(&bots.value, &new.names, sections);
        if bots.value.kinds.iter().any(|kind| kind.profile.is_none()) {
            slots.reasons.push(NAME_ONLY);
        }
        let count = slots.added.len();
        self.convert(bots, "AddedBots", slots.added.join(";"), &slots.reasons);
        self.set("BotCharacters", slots.all.join(";"));
        self.set("BotTeams", vec!["2"; count].join(";"));
        self.set("InvincibleBots", new.invincible.to_string());
        self.write_bot_lives(&model.bot_lives, count);
        new
    }

    /// Writes how often the bot in each slot comes back. No limit is 0.
    fn write_bot_lives(&mut self, lives: &Sourced<Vec<f64>>, count: usize) {
        let first = lives.value.first().copied().unwrap_or_default();
        let is_even = lives.value.iter().all(|lives| *lives == first);
        let (lives_of_all, reasons): (_, &[_]) = if is_even {
            (first, &[])
        } else {
            let reason = "the bots have different numbers of lives, so they come back without end";
            (0.0, &[reason])
        };
        let text = vec![format!("{lives_of_all:.0}"); count].join(";");
        self.convert(lives, "BotMaxLives", text, reasons);
    }

    /// Writes the name of the map and returns its content.
    fn write_map(&mut self, model: &Scenario, player: &Player, bots: &NewBots) -> String {
        let name = format!("{}.json", clean(&model.map.value));
        let mut reasons = Vec::new();
        let frame = crate::map::write::Frame::of(&player.character);
        let empty = map::Map::default();
        let source = model.geometry.as_ref().map_or(&empty, |map| &map.value);
        let new = crate::map::write::write(source, frame, &bots.bodies, &mut reasons);
        reasons.extend(slope_loss(source, model));
        match &model.geometry {
            Some(geometry) => {
                self.convert(&model.map, "MapName", name, &[]);
                let target = format!("[Map Data] {}", new.summary);
                self.report.add_value(geometry, Some(target), &reasons);
                let groups = geometry.value.spawn_groups.iter();
                for path in groups.filter_map(|group| group.path.as_ref()) {
                    let count = crate::path::write::waypoints(&path.value.points).len();
                    let target = format!("[Map Data] {count} waypoints of a looping path");
                    self.report.add_value(path, Some(target), &[]);
                }
            }
            None => {
                let reasons = [vec![NAME_ONLY], reasons].concat();
                self.convert(&model.map, "MapName", name, &reasons);
            }
        }
        new.text
    }
}

/// Returns the reason for a map with a slope that somebody only walks up before or after the conversion.
fn slope_loss(map: &map::Map, model: &Scenario) -> Option<&'static str> {
    let bots = model.bots.value.kinds.iter();
    let bots = bots.filter_map(|kind| Some(&kind.profile.as_ref()?.value.character));
    let player = model.player.iter().map(|player| &player.value.character);
    let mut walkers = bots.chain(player).map(|character| &character.movement);
    let obstacles = Obstacles::of(map);
    let is_changed = |movement: &Movement| {
        let old = movement.steepest_slope;
        let limits = [old.min(STEEPEST_SLOPE), old.max(STEEPEST_SLOPE)];
        movement.speed > 0.0 && !movement.floats() && obstacles.has_slope(limits)
    };
    walkers.any(is_changed).then_some(OTHER_SLOPES)
}
