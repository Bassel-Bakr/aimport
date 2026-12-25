//! Says what limits the highest score, and what follows from the rules.

use super::Course;
use super::perfect::{self, End};
use super::run::points;
use super::table::clicks;
use contracts::scenario::Scenario;
use contracts::score::{Fact, FactKind};

/// Share of a run without any bot from which on the targets limit it.
const IDLE: f64 = 0.005;

/// Writes a number with at most two digits after the point.
pub(super) fn plain(value: f64) -> String {
    let rounded = (value * 100.0).round() / 100.0;
    rounded.to_string()
}

/// Returns a sentence about something.
fn fact(kind: FactKind, text: String) -> Fact {
    Fact { kind, text }
}

/// Returns everything that is worth knowing about the points of a scenario.
pub(super) fn facts(course: &Course) -> Vec<Fact> {
    let rules = [
        only_heads(course.scenario),
        weapon_choice(course),
        cost_of_miss(course),
        least_accuracy(course),
        floor(course.scenario),
        by_lifetime(course.scenario),
        time_per_kill(course),
        time_left(course.scenario),
        without_death(course.scenario),
    ];
    let rules = rules.into_iter().flatten().chain(factors(course.scenario));
    let rules = rules.map(|text| fact(FactKind::Rule, text));
    let mut facts = limits(course);
    facts.extend(rules);
    facts.extend(left_out(course));
    facts
}

/// Says what sets the limit of the highest score.
fn limits(course: &Course) -> Vec<Fact> {
    let feat = &course.feat;
    let seconds = plain(feat.time / course.speed);
    let run = &feat.run;
    let end = match feat.end {
        End::Never => return vec![fact(FactKind::Limit, endless(course.scenario))],
        End::Time => None,
        End::Kills => Some(format!("after {} kills", plain(run.kills))),
        End::Damage => Some(format!("after {} damage", plain(run.damage))),
        End::Lives => Some(format!(
            "with the last bot, after {} kills",
            plain(run.kills)
        )),
    };
    let end = end.map(|end| {
        let text = format!("The run ends {end}. A perfect one takes {seconds} s.");
        fact(FactKind::Limit, text)
    });
    let mut limits = Vec::from_iter(end);
    limits.push(fact(FactKind::Limit, weapon(course)));
    limits.push(targets(course));
    limits
}

/// Says why a run never ends.
fn endless(scenario: &Scenario) -> String {
    if scenario.time_per_kill.value > 0.0 && scenario.time_limit.value > 0.0 {
        "A perfect run never ends, because each kill adds time. So there is no highest score."
    } else {
        "The run never ends, so there is no highest score."
    }
    .to_owned()
}

/// Says how fast the weapon kills.
fn weapon(course: &Course) -> String {
    let run = &course.feat.run;
    let rate = plain(course.speed / perfect::interval(course.weapon));
    let hits = run.hits / run.kills;
    let effect = if run.kills == 0.0 {
        format!("each for {} damage", plain(run.damage / run.hits))
    } else if hits <= 1.0 {
        "and each kills".to_owned()
    } else if hits.fract() == 0.0 {
        format!("and {} hits kill", plain(hits))
    } else {
        format!(
            "and about {} hits kill",
            plain((hits * 10.0).round() / 10.0)
        )
    };
    let loads = match run.reloads {
        0.0 => String::new(),
        1.0 => " It is loaded again once.".to_owned(),
        times => format!(" It is loaded again {} times.", plain(times)),
    };
    format!("The weapon sets the limit: {rate} shots a second, {effect}.{loads}")
}

/// Says whether there is always a bot.
fn targets(course: &Course) -> Fact {
    let share = course.feat.idle / course.feat.time.max(f64::EPSILON);
    if share > IDLE {
        let percent = plain((share * 100.0).round().max(1.0));
        let text = format!("The targets set it too: for {percent}% of the time, there is none.");
        fact(FactKind::Limit, text)
    } else {
        let text = "The targets don’t: there is always one.".to_owned();
        fact(FactKind::Free, text)
    }
}

/// Says that hits of the body do nothing.
fn only_heads(scenario: &Scenario) -> Option<String> {
    let text = "Only hits of the head count.";
    let is_only = scenario.points.only_headshots.value;
    is_only.then(|| text.to_owned())
}

/// Says which weapon gives most.
fn weapon_choice(course: &Course) -> Option<String> {
    let player = &course.scenario.player.as_ref()?.value;
    let count = player.weapons.len();
    let name = &course.weapon.name;
    (count > 1).then(|| format!("“{name}” gives the most of the {count} weapons."))
}

/// Says what a miss costs, compared to a kill or a hit.
fn cost_of_miss(course: &Course) -> Option<String> {
    let miss = course.scenario.losses.per_miss.value;
    let is_click = clicks(course);
    let gain = gain(course, is_click);
    let ratio = miss / gain;
    let (what, whole) = if is_click {
        ("kills", "a whole kill")
    } else {
        ("hits", "a whole hit")
    };
    let cost = if ratio == 1.0 {
        whole.to_owned()
    } else if ratio == 0.5 {
        whole.replace("a whole", "half a")
    } else {
        format!("as much as {} {what} give", plain(ratio))
    };
    (miss > 0.0 && gain > 0.0).then(|| format!("A miss costs {cost}."))
}

/// Returns the points of a kill or of a hit, before anything multiplies them.
fn gain(course: &Course, is_kill: bool) -> f64 {
    let mut scenario = course.scenario.clone();
    scenario.multipliers = Default::default();
    scenario.points.per_second_left.value = 0.0;
    let run = &course.feat.run;
    points(&scenario, run) / if is_kill { run.kills } else { run.hits }
}

/// Says below which accuracy the score is negative.
fn least_accuracy(course: &Course) -> Option<String> {
    let losses = &course.scenario.losses;
    let run = &course.feat.run;
    let cost = losses.per_miss.value;
    let gain = gain(course, false);
    let least = cost / (gain + cost);
    let percent = plain((least * 100.0).round());
    let can_owe = cost > 0.0 && gain > 0.0 && !losses.stops_at_zero && run.left == 0.0;
    can_owe.then(|| format!("Below {percent}% accuracy, the score is negative."))
}

/// Says that the score is never negative.
fn floor(scenario: &Scenario) -> Option<String> {
    let losses = &scenario.losses;
    let takes_points = losses.per_miss.value > 0.0 || losses.per_reload.value > 0.0;
    let is_floor = losses.stops_at_zero && takes_points;
    is_floor.then(|| "The score never falls below 0.".to_owned())
}

/// Says that fast kills give more.
fn by_lifetime(scenario: &Scenario) -> Option<String> {
    let text = "A kill gives its points divided by the seconds that the bot was there.";
    scenario.points.by_lifetime.value.then(|| text.to_owned())
}

/// Says how much time a kill adds.
fn time_per_kill(course: &Course) -> Option<String> {
    let time = course.scenario.time_per_kill.value;
    (time > 0.0).then(|| format!("Each kill adds {} s.", plain(time)))
}

/// Says what the time left gives.
fn time_left(scenario: &Scenario) -> Option<String> {
    let points = scenario.points.per_second_left.value;
    let text = || format!("Each second that is left gives {} points.", plain(points));
    (points > 0.0).then(text)
}

/// Says that the numbers count a death.
fn without_death(scenario: &Scenario) -> Option<String> {
    let text = "Without a death, the score is 0. The numbers count one.";
    let counts = scenario.multipliers.kills_per_death.value > 0.0;
    counts.then(|| text.to_owned())
}

/// Says what the score is multiplied by.
fn factors(scenario: &Scenario) -> Vec<String> {
    let all = &scenario.multipliers;
    let all = [
        (&all.accuracy, "the accuracy"),
        (&all.damage_efficiency, "the share of the possible damage"),
        (&all.critical_rate, "the share of hits on the head"),
        (&all.damage_done, "the damage"),
        (&all.kills_per_death, "the kills for each death"),
        (&all.time_left, "the seconds left"),
    ];
    let used = all.into_iter().filter(|(power, _)| power.value > 0.0);
    let texts = used.map(|(power, what)| match power.value {
        1.0 => format!("The score is multiplied by {what}."),
        0.5 => format!("The score is multiplied by the square root of {what}."),
        power => format!(
            "The score is multiplied by {what} to the power of {}.",
            plain(power)
        ),
    });
    texts.collect()
}

/// Says what the numbers leave out.
fn left_out(course: &Course) -> Option<Fact> {
    let scenario = course.scenario;
    let (points, losses) = (&scenario.points, &scenario.losses);
    let kinds = scenario.bots.value.kinds.iter();
    let mut bots = kinds.filter_map(|kind| kind.profile.as_ref());
    let blast = course
        .weapon
        .projectile
        .map_or(0.0, |it| it.explosion_radius);
    let suffers = losses.per_damage_taken.value + losses.per_death.value;
    let direct = points.per_midair_direct.value + points.per_any_direct.value;
    let all = [
        (
            points.per_distance.value > 0.0 || points.strafes.is_some(),
            "points for moving",
        ),
        (direct > 0.0, "points for direct hits"),
        (points.others, "points for something else"),
        (
            course.weapon.falloff.is_some(),
            "the loss of damage with distance",
        ),
        (blast > 0.0, "explosions that hit several bots"),
        (
            bots.any(|bot| bot.value.character.regeneration > 0.0),
            "health that the bots gain",
        ),
        (suffers > 0.0, "your own damage and deaths"),
        (
            scenario.multipliers.kill_efficiency.value > 0.0,
            "the share of possible kills",
        ),
    ];
    let names = all.into_iter().filter(|(is_there, _)| *is_there);
    let names: Vec<_> = names.map(|(_, name)| name).collect();
    let text = format!("The numbers leave out {}.", list(&names));
    (!names.is_empty()).then(|| fact(FactKind::Missing, text))
}

/// Writes names one after the other.
fn list(names: &[&str]) -> String {
    match names {
        [first @ .., last] if !first.is_empty() => format!("{} and {last}", first.join(", ")),
        _ => names.concat(),
    }
}
