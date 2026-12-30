//! Finds the straight line on which a bot goes to and fro in a run of the source (docs/porting-followup.md, C-051).

#[cfg(test)]
mod tests;

use contracts::scenario::map::Trip;
use contracts::scenario::profiles::Line;
use geometry::space::Point;

/// A turn of a bot at one of the ends of its line.
struct Turn {
    /// How many steps of its trip that is after the first one.
    step: f64,
    /// How far along the line it gets.
    part: f64,
    /// Whether that is the far end.
    is_far: bool,
    /// How far it goes in a step before and after that, once it goes at its usual speed.
    way: f64,
}

/// Returns the place of a trip that is farthest away from another one.
fn farthest(places: &[Point], from: Point) -> Option<Point> {
    let away = |place: &Point| (*place - from).length();
    let all = places.iter().copied();
    all.max_by(|one, other| away(one).total_cmp(&away(other)))
}

/// Returns the steps at which a bot turns around, with the first and the last one of its trip.
fn ends(parts: &[f64]) -> Vec<usize> {
    let mut ends = vec![0];
    let mut goes_far = None;
    for (step, pair) in parts.windows(2).enumerate() {
        let goes = pair[1] > pair[0];
        if pair[1] != pair[0] && goes_far.replace(goes).is_some_and(|last| last != goes) {
            ends.push(step);
        }
    }
    ends.push(parts.len() - 1);
    ends
}

/// Returns the step at which a bot passes a part of its line between two others, and how far it goes in a step there.
fn pass(parts: &[f64], [from, to]: [usize; 2], level: f64) -> Option<[f64; 2]> {
    let mut pairs = parts[from..=to].windows(2).enumerate();
    let is_passed = |pair: &[f64]| (pair[0] >= level) != (pair[1] >= level);
    let (step, pair) = pairs.find(|(_, pair)| is_passed(pair))?;
    let way = pair[1] - pair[0];
    let share = (level - pair[0]) / way;
    Some([(from + step) as f64 + share, way.abs()])
}

/// Returns the turn between two other ends of the ways of a bot. It is in the middle between the moments at which the bot passes the same place before and after it, which is halfway to the closer one of the others.
fn turn(parts: &[f64], [last, own, next]: [usize; 3]) -> Option<Turn> {
    let [before, part, after] = [last, own, next].map(|step| parts[step]);
    let is_far = part > before;
    let closer = if is_far {
        before.max(after)
    } else {
        before.min(after)
    };
    let level = (part + closer) / 2.0;
    let [from, to] = [
        pass(parts, [last, own], level)?,
        pass(parts, [own, next], level)?,
    ];
    Some(Turn {
        step: (from[0] + to[0]) / 2.0,
        part,
        is_far,
        way: (from[1] + to[1]) / 2.0,
    })
}

/// Returns the mean of some numbers, if there are any.
fn mean(all: impl Iterator<Item = f64> + Clone) -> Option<f64> {
    let count = all.clone().count();
    (count > 0).then(|| all.sum::<f64>() / count as f64)
}

/// Returns the line on which a bot goes to and fro during its whole trip, if it does. The source only looks from time to time whether the bot has to turn around. So each turn can be as far from the usual place as the bot gets
/// between two looks, and so can the whole way be beside the line.
pub(super) fn line(trip: &Trip) -> Option<Line> {
    let places = &trip.places;
    let start = *places.first()?;
    let far = farthest(places, start)?;
    let near = farthest(places, far)?;
    let along = (far - near).unit();
    let parts: Vec<_> = places.iter().map(|it| (*it - near).dot(along)).collect();
    let all = ends(&parts);
    let turns = all
        .windows(3)
        .map(|all| turn(&parts, [all[0], all[1], all[2]]));
    let turns: Vec<_> = turns.collect::<Option<_>>()?;
    let [first, .., last] = &turns[..] else {
        return None;
    };
    let steps = (last.step - first.step) / (turns.len() - 1) as f64;
    let speed = mean(turns.iter().map(|turn| turn.way))? / trip.step;
    let end = |is_far: bool| {
        let own = turns.iter().filter(move |turn| turn.is_far == is_far);
        mean(own.map(|turn| turn.part))
    };
    let ends = [end(first.is_far)?, end(!first.is_far)?];
    let loose = speed * trip.look;
    let mut parted = turns.iter().map(|turn| {
        let end = ends[usize::from(turn.is_far != first.is_far)];
        (turn.part - end).abs()
    });
    let beside = |(place, part): (&Point, &f64)| (*place - near - along * *part).length();
    let is_line = parted.all(|away| away <= loose)
        && places
            .iter()
            .zip(&parts)
            .map(beside)
            .all(|away| away <= loose);
    is_line.then(|| Line {
        start,
        ends: ends.map(|part| near + along * part),
        first: trip.begin + first.step * trip.step,
        time: steps * trip.step,
        speed,
        loose: trip.look,
    })
}
