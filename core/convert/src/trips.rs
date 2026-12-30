//! Takes the way that a bot really goes along its path from a run of the source (docs/porting-followup.md, C-051).
//!
//! A reader can only guess it: walls keep a bot from a waypoint, it begins at its spawn point and not on its round, and it slows down in sharp corners. The rules of the game know all that.

/// Lines on which bots go to and fro.
mod lines;
#[cfg(test)]
mod tests;

use crate::numbers::CONVERT;
use crate::rebounds::Played;
use contracts::scenario::map::Trip;
use contracts::scenario::profiles::Pattern;
use contracts::scenario::{BotKind, Scenario};
use contracts::scene::{Scene, Show, Wish};
use geometry::space::Point;
use physics::PHYSICS;
use simulation::SIMULATION;
use simulation::session::finish;

/// Gives the only path of a scenario the way of its only bot in a whole run, if it lives that long and its runs end. If the bot goes to and fro along a slope instead, it gets the line of that.
pub(crate) fn settle(source: Played, scenario: &mut Scenario) {
    let Some(time) = lasting(scenario) else {
        return;
    };
    let trip = watched(source, time).and_then(|scene| {
        let [track] = &scene.tracks[..] else {
            return None;
        };
        trip(track, scene.rate, scenario.time_scale.value)
    });
    let map = scenario.geometry.as_mut().map(|map| &mut map.value);
    let groups = map.into_iter().flat_map(|map| &mut map.spawn_groups);
    for path in groups.filter_map(|group| group.path.as_mut()) {
        if let Some(round) = trip.as_ref().and_then(round) {
            path.value.points = round;
        }
        path.value.trip.clone_from(&trip);
    }
    let line = trip.as_ref().and_then(lines::line);
    for pattern in slants(&mut scenario.bots.value.kinds) {
        pattern.line = line;
    }
}

/// Returns the movements of some bots that lead along a slope.
fn slants(kinds: &mut [BotKind]) -> impl Iterator<Item = &mut Pattern> {
    let bots = kinds.iter_mut().filter_map(|kind| kind.profile.as_mut());
    let patterns = bots.flat_map(|bot| &mut bot.value.patterns);
    let patterns = patterns.map(|pattern| &mut pattern.value);
    patterns.filter(|pattern| pattern.slope.is_some())
}

/// Returns how many seconds a whole run lasts, or as many as all other runs that are played if it never ends.
pub(crate) fn whole(scenario: &Scenario) -> f64 {
    let time = scenario.time_limit.value;
    let clock = &PHYSICS.clock;
    if scenario.infinite_time.value || time <= 0.0 {
        clock.frames as f64 * clock.frame
    } else {
        time
    }
}

/// Plays the source for some seconds without a player who does anything.
pub(crate) fn watched(source: Played, time: f64) -> Option<Scene> {
    let wish = Wish {
        time,
        life: None,
        seed: SIMULATION.judge.runs.start,
        frames: None,
        is_plain: true,
        is_uneven: false,
    };
    let Played {
        game,
        file,
        name,
        find_file,
    } = source;
    finish(game.play(file, name, find_file, Show::Watch(wish))).and_then(Result::ok)
}

/// Returns the last whole round of a trip, if the bot goes two whole rounds in the same way but for its loose turns. It begins where the bot goes like at the begin of the trip.
fn round(trip: &Trip) -> Option<Vec<Point>> {
    let places = &trip.places;
    let loose = (trip.loose / trip.step).ceil() as usize;
    let steps = places.windows(2).map(|ends| (ends[1] - ends[0]).length());
    let near = loose as f64 * steps.fold(0.0, f64::max);
    let count = places.len();
    let apart = |period: usize| {
        let same = count.checked_sub(period)?.min(count / 2);
        let pairs = count - same..count;
        let pairs = pairs.map(move |step| (places[step] - places[step - period]).length());
        (same >= period).then_some(pairs)
    };
    let is_same = |period: &usize| {
        let mut pairs = apart(*period).into_iter().flatten().peekable();
        pairs.peek().is_some() && pairs.all(|away| away <= near)
    };
    let last = *places.last()?;
    let left = (1..count).find(|period| (last - places[count - 1 - period]).length() > near)?;
    let period = (left..count).find(is_same)?;
    let all = period..period + 2 * loose;
    let best = all.filter_map(|period| Some((period, apart(period)?.fold(0.0, f64::max))));
    let (period, _) = best.min_by(|(_, one), (_, other)| one.total_cmp(other))?;
    let mut round = places[count - period..].to_vec();
    let from = |first: usize| {
        let ways = [0, loose.min(count - 1)];
        let away = ways.map(|step| (round[(first + step) % period] - places[step]).length());
        away.iter().sum::<f64>()
    };
    let first = (0..period).min_by(|one, other| from(*one).total_cmp(&from(*other)))?;
    round.rotate_left(first);
    Some(round)
}

/// Returns how many seconds a run lasts, if the scenario has a single bot at a time, which follows the only path, or goes along a slope from its only place.
fn lasting(scenario: &Scenario) -> Option<f64> {
    let map = &scenario.geometry.as_ref()?.value;
    let bots = &scenario.bots.value;
    let paths = map.spawn_groups.iter().filter(|group| group.path.is_some());
    let profiles = bots.kinds.iter().filter_map(|kind| kind.profile.as_ref());
    let mut patterns = profiles.flat_map(|bot| &bot.value.patterns);
    let mut areas = map.spawn_groups.iter().flat_map(|group| &group.areas);
    let is_at_point = areas
        .next()
        .is_some_and(|area| area.size == Point::default());
    let is_slanted = patterns.any(|pattern| pattern.value.slope.is_some());
    let leads = paths.count() == 1 || (is_slanted && is_at_point && areas.next().is_none());
    let is_alone = bots.count == 1 && bots.kinds.len() == 1 && leads;
    let time = scenario.time_limit.value;
    let ends = !scenario.infinite_time.value && time > 0.0;
    (is_alone && ends).then_some(time)
}

/// Returns the places of a bot in its track with this many moments in a second of a run, if it stays there from when it appears to the end of the run. A round can begin and end a look of the game earlier or later than another one.
fn trip(track: &[f32], rate: f64, time_scale: f64) -> Option<Trip> {
    let moments = track.as_chunks::<6>().0;
    let is_there = |moment: &&[f32; 6]| moment[0] >= 0.0;
    let there = moments.iter().skip_while(|moment| !is_there(moment));
    let late = moments.len() - there.clone().count();
    let is_whole = there.clone().all(|moment| is_there(&moment));
    let places = there.map(|moment| Point::from([1, 2, 3].map(|axis| f64::from(moment[axis]))));
    let places: Vec<_> = places.collect();
    (is_whole && !places.is_empty()).then_some(Trip {
        places,
        step: time_scale / rate,
        loose: 2.0 * CONVERT.trips.look,
        look: CONVERT.trips.look,
        begin: late as f64 * time_scale / rate,
    })
}
