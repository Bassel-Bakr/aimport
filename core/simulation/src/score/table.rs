//! What runs give that are not perfect.

use super::Course;
use super::perfect::{self, Aim, End, Feat};
use super::run::{Run, points};
use super::words::plain;
use contracts::scenario::Scenario;
use contracts::score::{Row, Style, Table};

/// Real seconds of a run that has no end.
const MINUTE: f64 = 60.0;

/// How much faster than the best run another one may shoot, because the last shot of a run needs no time.
const ROOM: f64 = 1.02;

/// The accuracy that tells how much misses cost.
const LESS: f64 = 0.8;

/// Usual kills in a second.
const RATES: [f64; 4] = [1.0, 1.5, 2.0, 2.5];

/// Accuracies of somebody who clicks, in percent.
const CLICKS: [f64; 4] = [100.0, 90.0, 80.0, 70.0];

/// Accuracies of somebody who tracks, in percent.
const TRACKS: [f64; 6] = [100.0, 90.0, 80.0, 70.0, 60.0, 50.0];

/// Returns what runs give.
pub(super) fn table(course: &Course) -> Table {
    if clicks(course) {
        by_kills(course)
    } else {
        by_accuracy(course)
    }
}

/// Tells whether somebody clicks on the bots, and does not track them.
pub(super) fn clicks(course: &Course) -> bool {
    let kill_time = kill_time(course);
    Style {
        kill_time,
        kept: 1.0,
    }
    .is_click()
}

/// Returns what it takes to get points.
pub(super) fn style(course: &Course) -> Style {
    Style {
        kill_time: kill_time(course),
        kept: kept(course),
    }
}

/// Returns the real seconds from the first hit of a bot to the last one, if bots die.
fn kill_time(course: &Course) -> Option<f64> {
    let run = &course.feat.run;
    let interval = perfect::interval(course.weapon) / course.speed;
    (run.kills > 0.0).then(|| (run.hits / run.kills - 1.0) * interval)
}

/// Returns the share of the points that is left with less accuracy.
fn kept(course: &Course) -> f64 {
    let aim = if course.feat.run.heads > 0.0 {
        Aim::Head
    } else {
        Aim::Body
    };
    let points = |accuracy: f64| {
        if clicks(course) {
            let run = steady(course, rates(course)[0], accuracy)?;
            Some(points(course.scenario, &run))
        } else {
            by_aim(course, aim, accuracy)
        }
    };
    let whole = points(1.0).filter(|whole| *whole > 0.0);
    let part = whole.and_then(|whole| Some(points(LESS)? / whole));
    part.unwrap_or(1.0).clamp(0.0, 1.0)
}

/// Returns the points of somebody who tracks and aims like this, unless the run never ends.
fn by_aim(course: &Course, aim: Aim, accuracy: f64) -> Option<f64> {
    let end = time(course) * course.speed;
    let feat = perfect::play(course.scenario, course.weapon, aim, accuracy, end);
    value(course, &feat)
}

/// Returns the real seconds of a run, as if one without an end took a minute.
fn time(course: &Course) -> f64 {
    let time = perfect::length(course.scenario) / course.speed;
    if time.is_finite() { time } else { MINUTE }
}

/// Returns the kills in a second of the best run.
pub(super) fn highest(course: &Course) -> f64 {
    course.feat.run.kills * course.speed / course.feat.time.max(perfect::interval(course.weapon))
}

/// Returns the kills in a second for the rows.
fn rates(course: &Course) -> [f64; 4] {
    let highest = highest(course);
    if highest >= RATES[3] {
        RATES
    } else {
        [1.0, 2.0, 3.0, 4.0].map(|quarters| highest * quarters / 4.0)
    }
}

/// Returns what runs give by the kills in a second and by the accuracy.
fn by_kills(course: &Course) -> Table {
    let rows = rates(course).map(|rate| {
        let runs = CLICKS.map(|percent| steady(course, rate, percent / 100.0));
        Row {
            name: plain(rate),
            points: runs
                .map(|run| run.map(|run| points(course.scenario, &run)))
                .to_vec(),
        }
    });
    let is_even = |row: &Row| {
        let mut others = row.points.iter().flatten();
        others.all(|points| Some(*points) == row.points[0])
    };
    let is_single = rows.iter().all(is_even);
    let mut table = Table {
        label: "Kills a second",
        columns: CLICKS.map(percent).to_vec(),
        rows: rows.to_vec(),
        time: time(course),
    };
    if is_single {
        table.columns.clear();
        table.rows.iter_mut().for_each(|row| row.points.truncate(1));
    }
    table
}

/// Returns the most kills of a run, if there is such a number.
fn most_kills(scenario: &Scenario, damage: f64) -> f64 {
    let by_damage = scenario.damage_limit.value.map(|limit| limit / damage);
    let limits = [
        scenario.kill_limit.value,
        by_damage,
        scenario.total_bot_lives(),
    ];
    let limits = limits.into_iter().flatten().map(f64::ceil);
    limits.fold(f64::INFINITY, f64::min)
}

/// Tells whether the weapon shoots often enough for this many kills in a second with this accuracy, while bots are there.
fn is_possible(course: &Course, rate: f64, accuracy: f64) -> bool {
    let feat = &course.feat;
    let time = (feat.time - feat.idle).max(perfect::interval(course.weapon));
    let most = feat.run.shots * course.speed / time;
    rate * feat.run.shots / feat.run.kills / accuracy <= most * ROOM
}

/// Returns a run with this many kills in each second and this accuracy, unless it is not possible or would never end.
pub(super) fn steady(course: &Course, rate: f64, accuracy: f64) -> Option<Run> {
    if !is_possible(course, rate, accuracy) {
        return None;
    }
    let (best, scenario) = (&course.feat.run, course.scenario);
    let of_kill = |amount: f64| amount / best.kills;
    let of_shot = |amount: f64| amount / best.shots;
    let gain = scenario.time_per_kill.value;
    let most = most_kills(scenario, of_kill(best.damage));
    let start = time(course);
    let is_enough = start + most * gain >= most / rate;
    let kills = if most.is_finite() && is_enough {
        most
    } else if rate * gain < 1.0 {
        rate * start / (1.0 - rate * gain)
    } else {
        return None;
    };
    let hits = kills * of_kill(best.hits);
    let shots = hits / accuracy;
    Some(Run {
        kills,
        haste: kills * rate / f64::from(scenario.bots.value.count.max(1)),
        hits,
        heads: kills * of_kill(best.heads),
        shots,
        damage: kills * of_kill(best.damage),
        possible: shots * of_shot(best.possible),
        reloads: shots * of_shot(best.reloads),
        left: (start + kills * gain - kills / rate).max(0.0),
    })
}

/// Returns what runs give by the accuracy, with all hits on the head or on the body if that matters.
fn by_accuracy(course: &Course) -> Table {
    let all = [("Head", Aim::Head), ("Body", Aim::Body)];
    let run = |aim, percent: f64| by_aim(course, aim, percent / 100.0);
    let [head, body] = all.map(|(_, aim)| run(aim, 100.0));
    let is_even = head == body;
    let aims = if is_even { &all[1..] } else { &all[..] };
    let rows = TRACKS.map(|accuracy| Row {
        name: percent(accuracy),
        points: aims.iter().map(|(_, aim)| run(*aim, accuracy)).collect(),
    });
    let names = aims.iter().filter(|_| !is_even);
    Table {
        label: "Accuracy",
        columns: names.map(|(name, _)| (*name).to_owned()).collect(),
        rows: rows.to_vec(),
        time: time(course),
    }
}

/// Returns the points of a run that somebody has played, unless it never ends.
fn value(course: &Course, feat: &Feat) -> Option<f64> {
    (feat.end != End::Never).then(|| points(course.scenario, &feat.run))
}

/// Writes a percentage.
fn percent(value: f64) -> String {
    format!("{value}%")
}
