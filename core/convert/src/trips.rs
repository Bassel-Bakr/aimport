//! Takes the way that a bot really goes along its path from a run of the source (docs/porting-followup.md, C-051).
//!
//! A reader can only guess it: walls keep a bot from a waypoint, it begins at its spawn point and not on its round, and it slows down in sharp corners. The rules of the game know all that.

#[cfg(test)]
mod tests;

use crate::numbers::CONVERT;
use crate::rebounds::Played;
use contracts::scenario::Scenario;
use contracts::scenario::map::Trip;
use contracts::scene::{Show, Wish};
use geometry::space::Point;
use simulation::session::finish;

/// Gives the only path of a scenario the way of its only bot in a whole run, if it lives that long and its runs end.
pub(crate) fn settle(source: Played, scenario: &mut Scenario) {
    let Some(time) = lasting(scenario) else {
        return;
    };
    let wish = Wish {
        time,
        life: None,
        seed: CONVERT.trips.seed,
        frames: None,
    };
    let Played {
        game,
        file,
        name,
        find_file,
    } = source;
    let played = finish(game.play(file, name, find_file, Show::Watch(wish)));
    let scene = played.and_then(Result::ok);
    let trip = scene.and_then(|scene| {
        let [track] = &scene.tracks[..] else {
            return None;
        };
        trip(track, scene.rate, time, scenario.time_scale.value)
    });
    let map = scenario.geometry.as_mut().map(|map| &mut map.value);
    let groups = map.into_iter().flat_map(|map| &mut map.spawn_groups);
    for path in groups.filter_map(|group| group.path.as_mut()) {
        if let Some(round) = trip.as_ref().and_then(|trip| round(&trip.places)) {
            path.value.points = round;
        }
        path.value.trip.clone_from(&trip);
    }
}

/// Returns the last whole round of a way, if it goes round in about the same way again and again. It begins where the bot goes like at the begin of the way.
fn round(places: &[Point]) -> Option<Vec<Point>> {
    let numbers = &CONVERT.trips;
    let steps = places.windows(2).map(|ends| (ends[1] - ends[0]).length());
    let near = numbers.near as f64 * steps.fold(0.0, f64::max);
    let count = places.len();
    let apart = |period: usize| {
        let same = count.checked_sub(period)?.min(count / 2);
        let begin = count - same;
        let pairs = (begin..count).map(|step| (places[step] - places[step - period]).length());
        (same >= numbers.fewest).then(|| pairs.fold(0.0, f64::max))
    };
    let is_same = |period: &usize| apart(*period).is_some_and(|away| away <= near);
    let last = *places.last()?;
    let left = (1..count).find(|period| (last - places[count - 1 - period]).length() > near)?;
    let period = (left..count).find(is_same)?;
    let all = period..period + 2 * numbers.near;
    let best = all.filter_map(|period| Some((period, apart(period)?)));
    let (period, _) = best.min_by(|(_, one), (_, other)| one.total_cmp(other))?;
    let mut round = places[count - period..].to_vec();
    let from = |first: usize| {
        let ways = [0, numbers.ahead.min(places.len() - 1)];
        let away = ways.map(|step| (round[(first + step) % period] - places[step]).length());
        away.iter().sum::<f64>()
    };
    let first = (0..period).min_by(|one, other| from(*one).total_cmp(&from(*other)))?;
    round.rotate_left(first);
    Some(round)
}

/// Returns how many seconds a run lasts, if the scenario has a single bot at a time, which follows the only path, and if it is no longer than somebody would wait for.
fn lasting(scenario: &Scenario) -> Option<f64> {
    let map = &scenario.geometry.as_ref()?.value;
    let bots = &scenario.bots.value;
    let paths = map.spawn_groups.iter().filter(|group| group.path.is_some());
    let is_alone = bots.count == 1 && bots.kinds.len() == 1 && paths.count() == 1;
    let time = scenario.time_limit.value;
    let ends = !scenario.infinite_time.value && time > 0.0 && time <= CONVERT.trips.longest;
    (is_alone && ends).then_some(time)
}

/// Returns the places of a bot in its track with this many moments in a second, if it was there all the time in a run of some seconds.
fn trip(track: &[f32], rate: f64, time: f64, time_scale: f64) -> Option<Trip> {
    let moments = track.as_chunks::<6>().0;
    let is_there = |moment: &&[f32; 6]| moment[0] >= 0.0;
    let there = moments.iter().skip_while(|moment| !is_there(moment));
    let places = there.take_while(is_there);
    let places: Vec<_> = places
        .map(|moment| Point::from([1, 2, 3].map(|axis| f64::from(moment[axis]))))
        .collect();
    let lived = places.len() as f64 / rate;
    (lived >= time - CONVERT.trips.late).then_some(Trip {
        places,
        step: time_scale / rate,
    })
}
