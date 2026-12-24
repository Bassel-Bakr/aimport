//! Reads a KovaaKs scenario into the shared model, and reports every setting
//! and section that the model has no place for.
//!
//! Defaults and score rules follow docs/kovaaks-decompiled.md, section 8, and
//! times and lives follow section 9. KovaaKs counts the time limit and the time
//! left in game seconds, of which `Timescale` pass in a real second.

pub(crate) mod profiles;

use crate::file::format::Document;
use crate::file::kinds::CHARACTER;
use crate::file::kinds::WEAPON;
use crate::file::kinds::pairs;
use crate::map::read::Layout;
use crate::read::profiles::Profiles;
use crate::read::profiles::forget_steps;
use crate::read::profiles::split_names;
use crate::INFINITE_TIME;
use crate::OUT_OF_REACH;
use crate::weapon::backfire;
use crate::flight::glides;
use crate::path::read as paths;
use crate::reaction::read as reactions;
use crate::movement::tilts;
use contracts::model::profiles::Range;
use contracts::model::HitDamage;
use contracts::model::Losses;
use contracts::model::Multipliers;
use contracts::model::Points;
use contracts::model::Scenario;
use contracts::model::Sourced;
use contracts::model::Strafes;
use contracts::model::Tier;
use contracts::report::Report;
use support::settings::Group;
use support::settings::MissingKey;
use support::settings::Numbers;
use support::settings::Settings;
use support::settings::parse_number;
use support::tables::self as tables;
use support::tables::Table;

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

/// Settings of the points for strafes.
const STRAFES: [&str; 10] = [
    "MBSEnable",
    "MBSTime1",
    "MBSTime2",
    "MBSTime3",
    "MBSTime1Mult",
    "MBSTime2Mult",
    "MBSTime3Mult",
    "MBSFBInstead",
    "MBSRequireEnemyAlive",
    "MaxMBSScore",
];

/// Every known top-level setting.
static GROUPS: Table<Vec<Group>> =
    Table::new(|| tables::read(include_str!("../settings/scenario.json")));

/// Splits a name from its extension, if it has one of the given ones.
pub(crate) fn split_extension<'a>(name: &'a str, extensions: &[&str]) -> (&'a str, &'a str) {
    name.rsplit_once('.')
        .filter(|(_, found)| extensions.iter().any(|e| e.eq_ignore_ascii_case(found)))
        .unwrap_or((name, ""))
}

/// Reads a scenario into the model, and reports the settings and sections that
/// the model has no place for.
pub(crate) fn read(document: &Document, file_name: &str) -> Result<(Scenario, Report), MissingKey> {
    let source = Source {
        profiles: Profiles::new(&document.sections),
        top: Settings::new(
            pairs(&document.top).collect(),
            &GROUPS,
            &Numbers::new(NUMBERS),
        ),
    };
    let mut scenario = source.read(file_name)?;
    let scale = source.top.number("MapScale").unwrap_or(1.0);
    let layout = Layout::read(&document.map, scale);
    let map = layout.convert(&source.top, &source.profiles, &scenario.bots.value);
    let paths = layout.paths(&source.top, &source.profiles, &scenario.bots.value);
    scenario.geometry = Some(map);
    paths::follow(&source.profiles, &paths, &mut scenario);
    source.profiles.add_flights(&mut scenario);
    backfire::apply(&source.profiles, &mut scenario);
    glides::apply(&mut scenario);
    tilts::apply(&source.profiles, &mut scenario);
    forget_steps(&mut scenario);
    reactions::settle_followers(&mut scenario);
    let mut report = Report::default();
    source.top.account_for_all(&mut report);
    source.profiles.account_for_all(&scenario, &mut report);
    layout.account_for_all(&mut report);
    Ok((scenario, report))
}

/// A KovaaKs scenario that is being read.
struct Source<'a> {
    /// The profile sections.
    profiles: Profiles<'a>,
    /// Top-level settings.
    top: Settings<'a>,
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
            player: Some(self.profiles.player(&self.top)),
            field_of_view: self.field_of_view(),
            map: self.name("MapName", &["json", "map"])?,
            bots: self.profiles.bots(&self.top)?,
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

    /// Reads the limits of the horizontal field of view.
    fn field_of_view(&self) -> Sourced<Option<Range>> {
        let [switch, min, max] = ["LockFOVRange", "LockedFOVMin", "LockedFOVMax"];
        if !self.top.flag(switch) {
            return Sourced::default();
        }
        let limits = Some(self.top.range(min, max));
        self.top.sourced(limits, &[switch, min, max])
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
            per_distance: self.top.sourced_number("ScorePerDistance"),
            most_for_distance: self.most_for_distance(),
            strafes: self.strafes(),
            ..Points::default()
        }
    }

    /// Reads the limit of the points for the distance, which only counts if the distance gives
    /// points.
    fn most_for_distance(&self) -> Sourced<Option<f64>> {
        if self.number("ScorePerDistance") > 0.0 {
            self.limit("MaxDistanceTraveledScore")
        } else {
            Sourced::default()
        }
    }

    /// Reads the points for strafes, if they are on. A limit of 0 means none.
    fn strafes(&self) -> Option<Sourced<Strafes>> {
        if !self.top.flag("MBSEnable") {
            return None;
        }
        let tier = |number: usize| Tier {
            end: self.number(&format!("MBSTime{number}")),
            factor: self.number(&format!("MBSTime{number}Mult")),
        };
        let strafes = Strafes {
            tiers: [1, 2, 3].map(tier),
            ahead: self.top.flag("MBSFBInstead"),
            needs_bot: self.top.flag("MBSRequireEnemyAlive"),
            most: Some(self.number("MaxMBSScore")).filter(|most| *most > 0.0),
        };
        Some(self.top.sourced(strafes, &STRAFES))
    }

    /// Returns the damage of the player's hits, if it is always the same: one
    /// weapon, no abilities, no explosions, no charging and no damage lost to
    /// distance.
    fn hit_damage(&self) -> Option<HitDamage> {
        let name = self.top.text("PlayerProfile");
        let character = CHARACTER.read(Some(self.profiles.section(&CHARACTER, name)?));
        let weapons = split_names(character.text("WeaponProfileNames"));
        let name = weapons.first()?;
        let weapon = WEAPON.read(Some(self.profiles.section(&WEAPON, name)?));
        let number = |key| weapon.get(key).and_then(parse_number);
        let body = number("DamagePerShot")?;
        let one_weapon = weapons.iter().all(|other| other.eq_ignore_ascii_case(name))
            && split_names(character.text("AbilityProfileNames")).is_empty()
            && split_names(weapon.text("AlsoShoot")).is_empty()
            && split_names(weapon.text("ADSShoot")).is_empty();
        let loses_damage = number("DamageAtMaxRange") != Some(body)
            && number("DamageFalloffStartDistance").is_none_or(|start| start < OUT_OF_REACH);
        let varies = weapon.flag("Explosive") || weapon.text("Category") == "Charge";
        let head = if weapon.flag("HeadshotCapable") {
            body * number("HeadshotMultiplier")?
        } else {
            body
        };
        (one_weapon && !loses_damage && !varies).then_some(HitDamage { body, head })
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
}
