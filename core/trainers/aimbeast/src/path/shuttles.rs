//! Lets a bot glide to and fro along a line on invisible blocks (docs/porting-followup.md, C-051).
//!
//! The sides of a bot turn around some frames later than its flight, so together they lead over a hairpin. A block has a single movement.

#[cfg(test)]
mod tests;

use super::rides::{body, is_carried, seat, under};
use crate::AIMBEAST;
use crate::common::rides::Ride;
use contracts::report::Report;
use contracts::scenario::Scenario;
use contracts::scenario::profiles::{Bot, Line};
use geometry::space::Point;
use physics::PHYSICS;
use physics::obstacles::Obstacles;

/// Reason for the blocks.
const GLIDES: &str = "the sides of an Aimbeast bot turn around later than its flight, so it stands on an invisible block that glides to and fro";

/// Returns into how many equal steps a whole way of a line has to be divided, so that the first way consists of some of them too, and how many these are. The source itself may turn around a bit earlier or later.
fn steps(line: &Line, first: f64) -> Option<[f64; 2]> {
    let most = (line.time / line.loose).ceil() as u32;
    let mut all = (1..=most).map(f64::from).map(|whole| {
        let step = line.time / whole;
        [(first / step).round().max(1.0), whole]
    });
    all.find(|[own, whole]| (first - own * line.time / whole).abs() <= line.loose)
}

/// Returns places that divide the way from one place to another one into equal parts, without the first one.
fn between(from: Point, to: Point, count: f64) -> impl Iterator<Item = Point> {
    let parts = (1..=count as u32).map(move |part| f64::from(part) / count);
    parts.map(move |part| from + (to - from) * part)
}

/// Returns how far a bot gets from one place towards another one before something is in its way, also if it floats as low as a walker can. It keeps the distance from that which the engine keeps from everything.
fn reach(from: Point, to: Point, bot: &Bot, walls: &Obstacles) -> Point {
    let [_, most] = PHYSICS.walking.above_floor;
    let [apart, _] = PHYSICS.ground.back;
    let along = (to - from).unit();
    let ways = [0.0, most].map(|down| {
        let low = body(from - Point::new(0.0, 0.0, down), bot);
        let stop = walls.first_stop(&low, to - from);
        let way = (to - from).length();
        stop.map_or(way, |(part, out)| way * part - apart / along.dot(out).abs())
    });
    from + along * ways[0].min(ways[1])
}

/// Returns a line without what is in its way. A bot of the source slides along a wall that its ends touch, but nothing slides on a block. So the line ends before that, if less than the radius of the bot is enough.
fn cleared(line: &Line, bot: &Bot, walls: &Obstacles) -> Option<Line> {
    let ends = line.ends.map(|end| reach(line.start, end, bot, walls));
    let [near, far] = ends;
    let mut moved = ends.iter().zip(&line.ends).map(|(new, old)| *new - *old);
    let is_near = moved.all(|way| way.length() < bot.character.hitbox.radius);
    let is_free =
        reach(near, far, bot, walls) == near + (far - near).unit() * (far - near).length();
    let places = [line.start, near, far, near];
    (is_near && is_free && is_carried(&places, bot, walls)).then_some(Line { ends, ..*line })
}

/// Returns after how many seconds of a run a bot surely stands on its block. A timer of 0.02 s lets it appear, one of 0.01 s gives it its gravity, and then its next movement finds the block
/// (docs/porting-followup.md, C-105). Each of these takes at most a frame, if that is as long as it can be.
fn stands(longest: f64) -> f64 {
    let [appears, falls, stands] = [longest; 3];
    appears + falls + stands
}

/// Returns the time from one end of the timer of a block to the next one, if it rests for the longest frame at the end of each step. An end that comes while the block moves does nothing. So the last one before the next way must not come in the rest, or that way would begin
/// too early. A way begins within a frame, and the whole frame counts for it, so it can be over a frame earlier than that. The closer the ends are to each other, the less a way loses that ends too late in a frame that is even longer.
fn beat(step: f64, rest: f64) -> f64 {
    let [frame, early] = [rest; 2];
    step / (step / (frame + early)).floor().max(1.0)
}

/// Builds the block that glides along a line for the whole run, and before it the one that takes the bot there from its start. The game goes so many times as fast as the clock of the player.
///
/// The second one turns around as the bot of the source does: at once, and as fast in the middle of its way. It only rests for the longest frame that the settings allow while somebody plays, because a way that ends in a frame does not begin again in it. The first one does so too, and it is at the end where the second
/// one takes over a whole frame before that leaves.
fn glide(line: &Line, bot: &Bot, walls: &Obstacles, scale: f64) -> Option<[Ride; 2]> {
    let longest = scale / AIMBEAST.path_shuttles.lowest;
    let first = (line.ends[0] - line.start).length() / line.speed;
    let is_below = line.ends[0].z <= line.ends[1].z;
    let steps = (!is_below).then(|| steps(line, first));
    let [own, whole] = steps.unwrap_or(Some([1.0, 1.0]))?;
    let line = cleared(line, bot, walls)?;
    let [near, far] = line.ends;
    let mut places: Vec<_> = between(line.start, near, own).collect();
    let (step, wait, other, taken) = if is_below {
        (first + longest, near, far, line.first)
    } else {
        places.extend(between(near, far, whole));
        (line.time / whole, far, near, line.first + line.time)
    };
    let begins = line.first + longest / 2.0 - own * step;
    let late = (stands(longest) - begins).max(0.0);
    let way = line.time - longest;
    let [least, usual, _] = PHYSICS.ground.heights;
    let higher = Point::new(0.0, 0.0, (usual - least) / 2.0);
    let to = Ride {
        start: line.start,
        first: under(line.start, bot),
        places: places.iter().map(|place| under(*place, bot)).collect(),
        begins: begins + late,
        step,
        beat: beat(step, longest),
        way: step - longest,
        power: 1.0,
        goes_round: false,
        waits: None,
    };
    let on = Ride {
        start: line.start,
        first: under(wait + higher, bot),
        places: [other, wait]
            .map(|place| under(place + higher, bot))
            .to_vec(),
        begins: taken + longest / 2.0 + late,
        step: line.time,
        beat: beat(line.time, longest),
        way,
        power: (line.speed * way / (near - far).length()).max(1.0),
        goes_round: true,
        waits: None,
    };
    (on.way > 0.0).then_some([to, on])
}

/// Returns the scenario in which its only bot glides along its line, with the blocks for that, if it has one, nobody can kill it, and nothing is in the way. Reports its movement then.
pub(crate) fn lay(
    scenario: &Scenario,
    can_die: impl Fn(&Bot) -> bool,
    report: &mut Report,
) -> Option<(Scenario, Vec<Ride>)> {
    let map = &scenario.geometry.as_ref()?.value;
    let [kind] = &scenario.bots.value.kinds[..] else {
        return None;
    };
    let bot = &kind.profile.as_ref()?.value;
    let mut lines = bot.patterns.iter().filter_map(|it| it.value.line);
    let line = lines.next().filter(|_| !can_die(bot))?;
    let rides = glide(&line, bot, &Obstacles::of(map), scenario.time_scale.value)?;
    let mut new = scenario.clone();
    let mut groups = new.geometry.as_mut()?.value.spawn_groups.iter_mut();
    let group = groups.find(|group| group.bots.contains(&kind.name))?;
    let own = new.bots.value.kinds.first_mut()?.profile.as_mut()?;
    for pattern in std::mem::take(&mut own.value.patterns) {
        let target = "invisible blocks that glide from one end of its way to the other";
        report.add_value(&pattern, Some(target.to_owned()), &[GLIDES]);
    }
    seat(group, &mut own.value, &rides[0]);
    Some((new, rides.to_vec()))
}
