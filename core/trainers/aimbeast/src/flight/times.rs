//! Finds the times with which a bot that flies in turns flies like by the rules of the game in its room
//! (docs/porting-followup.md, C-104).

#[cfg(test)]
mod tests;

use crate::AIMBEAST;
use crate::common::events::acts::has_times;
use crate::common::room::Room;
use crate::file::files::Files;
use crate::file::presets::BOT_RECORDS;
use crate::file::schema::BOT;
use crate::flight::wings::wings;
use contracts::scenario::Scenario;
use contracts::scenario::profiles::{Bot, Movement, Range, Swing};
use geometry::space::Point;
use physics::PHYSICS;
use physics::heights::dice::Dice;
use physics::obstacles::Obstacles;
use physics::walking::Climb;
use simulation::zones::glide::frame;
use simulation::zones::wings::Wings;

/// Reason for a bot whose ways depend on its room.
const ROOM: &str = "it turns around before floors and ceilings in Aimbeast, but here at times that make it fly about as far, as fast and as often";

/// What a bot did in a run.
#[derive(Debug, Default, PartialEq)]
struct Flown {
    /// The heights where it was, one for each look.
    heights: Vec<f64>,
    /// How long it flew up and down, and how long it rested.
    times: [f64; 3],
    /// How many ways up and down it began.
    ways: [u32; 2],
    /// Whether its last way was one down.
    is_down: bool,
}

impl Flown {
    /// Adds some time in a direction. A rest does not end a way.
    fn add(&mut self, direction: f64, time: f64) {
        if direction == 0.0 {
            self.times[2] += time;
            return;
        }
        let is_down = direction < 0.0;
        if is_down != self.is_down || self.ways == [0; 2] {
            self.ways[usize::from(is_down)] += 1;
        }
        self.is_down = is_down;
        self.times[usize::from(is_down)] += time;
    }

    /// Notes how high it is, if it is time for the next look.
    fn look(&mut self, height: f64, now: f64) {
        if now >= self.heights.len() as f64 * AIMBEAST.flight_times.look {
            self.heights.push(height);
        }
    }
}

/// Returns how a bot flies in some runs: how far its heights are apart, how far it gets up and down between two looks, and
/// how many ways it begins between them.
fn style(runs: &[Flown]) -> [f64; 3] {
    let steps = runs.iter().flat_map(|run| run.heights.windows(2));
    let far = steps.map(|step| (step[1] - step[0]).abs());
    let (count, way) = far.fold((0, 0.0), |(count, sum), way| (count + 1, sum + way));
    let mut heights: Vec<_> = runs
        .iter()
        .flat_map(|run| run.heights.iter().copied())
        .collect();
    heights.sort_by(f64::total_cmp);
    let last = heights.len().saturating_sub(1) as f64;
    let ends = [1.0 - AIMBEAST.flight_times.ends, AIMBEAST.flight_times.ends];
    let [high, low] = ends.map(|share| heights.get((last * share) as usize).unwrap_or(&0.0));
    let ways = runs.iter().flat_map(|run| run.ways).sum::<u32>();
    let steps = f64::from(count.max(1));
    [high - low, way / steps, f64::from(ways) / steps]
}

/// Returns how much a style is like another one, from 0 to 1.
fn likeness(one: [f64; 3], other: [f64; 3]) -> f64 {
    let parts = one.into_iter().zip(other);
    let shares = parts.map(|(one, other)| {
        if one == other {
            1.0
        } else {
            one.min(other) / one.max(other)
        }
    });
    shares.sum::<f64>() / 3.0
}

/// Where a bot begins to fly in its room.
struct Start {
    /// The middle of its target.
    place: Point,
    /// How far this gets down and up from there.
    room: [f64; 2],
}

impl Start {
    /// Finds the first places of a bot whose body reaches so far down and up from its middle.
    fn all(places: impl Iterator<Item = Point>, obstacles: &Obstacles, half: f64) -> Vec<Self> {
        let places = places.take(AIMBEAST.flight_times.places);
        let starts = places.filter_map(|place| {
            let Room { ground, ceiling } = Room::around(obstacles, place, half)?;
            let low = ground.map_or(f64::NEG_INFINITY, |ground| ground + half - place.z);
            let high = ceiling.map_or(f64::INFINITY, |ceiling| ceiling - half - place.z);
            let room = [low.min(0.0), high.max(0.0)];
            Some(Self { place, room })
        });
        starts.collect()
    }
}

/// Where a bot flies, and for how long.
struct Rooms {
    /// Where it begins.
    starts: Vec<Start>,
    /// How many seconds it lives.
    life: f64,
}

impl Rooms {
    /// Plays it so often from each place.
    fn runs(&self, count: u64, fly: impl Fn(&Start, u64) -> Flown) -> Vec<Flown> {
        let starts = self.starts.iter();
        let all = starts.flat_map(|start| (1..=count).map(move |seed| (start, seed)));
        all.map(|(start, seed)| fly(start, seed)).collect()
    }

    /// Lets a bot fly by the rules of the game. It stays above its place.
    fn fly(&self, wings: &Wings, obstacles: &Obstacles) -> Vec<Flown> {
        self.runs(AIMBEAST.flight_times.runs, |start, seed| {
            let (mut wings, mut dice) = (wings.clone(), Dice(seed));
            let mut place = start.place;
            let mut flown = Flown::default();
            wings.begin(0.0, &mut dice);
            for step in 0..(self.life / frame()) as usize {
                let now = step as f64 * frame();
                flown.look(place.z - start.place.z, now);
                wings.look(obstacles, place);
                place.z = wings.step(place.z, 1.0, now + frame(), &mut dice).height;
                flown.add(wings.direction(), frame());
            }
            flown
        })
    }

    /// Lets a bot fly in turns.
    fn turn(&self, swing: Swing, movement: &Movement) -> Vec<Flown> {
        let frame = PHYSICS.clock.frame;
        self.runs(AIMBEAST.flight_times.tries, |start, seed| {
            let mut dice = Dice(seed);
            let mut climb = Climb::new(Some(swing), &mut dice);
            let mut flown = Flown::default();
            for step in 0..(self.life / frame) as usize {
                let now = step as f64 * frame;
                flown.look(climb.height, now);
                climb.step(movement, None, None, start.room, now, &mut dice);
                flown.add(climb.upward.way(now), frame);
            }
            flown
        })
    }

    /// Returns the times with which a bot flies most like in these runs of the game, if they are better than those that it
    /// has.
    fn better(&self, swing: Swing, real: &[Flown], movement: &Movement) -> Option<Swing> {
        let goal = style(real);
        let like = |swing: Swing| likeness(goal, style(&self.turn(swing, movement)));
        let own = like(swing) + AIMBEAST.flight_times.better;
        let tried = times(swing, real)?.map(|swing| (swing, like(swing)));
        let best = tried.max_by(|one, other| one.1.total_cmp(&other.1));
        best.filter(|best| best.1 > own).map(|best| best.0)
    }
}

/// Gives each bot that flies in turns by its own times those with which it flies like in the game. Each kind has its own life
/// in seconds.
pub(crate) fn settle(scenario: &mut Scenario, lives: &[f64], files: &mut Files) {
    let Some(map) = scenario.geometry.as_ref().map(|map| &map.value) else {
        return;
    };
    let obstacles = Obstacles::of(map);
    let kinds = scenario.bots.value.kinds.iter_mut().zip(lives);
    for (kind, life) in kinds.filter(|(_, life)| **life >= AIMBEAST.flight_times.shortest) {
        let Some(profile) = &mut kind.profile else {
            continue;
        };
        let bot = &mut profile.value;
        let Some(swing) = swing(bot) else {
            continue;
        };
        let file = files.load(&BOT, &BOT_RECORDS, &bot.character.name);
        if !has_times(&file) {
            continue;
        }
        let hitbox = &bot.character.hitbox;
        let places = map.areas(&kind.name).iter().map(|area| area.position);
        let rooms = Rooms {
            starts: Start::all(places, &obstacles, hitbox.height / 2.0),
            life: *life,
        };
        let real = rooms.fly(&wings(&file, hitbox), &obstacles);
        let Some(better) = rooms.better(swing, &real, &bot.character.movement) else {
            continue;
        };
        for pattern in &mut bot.patterns {
            pattern.value.upward = pattern.value.upward.map(|_| better);
        }
        profile.caveats.push(ROOM);
    }
}

/// Returns how a bot flies up and down in turns, if it does.
fn swing(bot: &Bot) -> Option<Swing> {
    let mut swings = bot.patterns.iter().filter_map(|it| it.value.upward);
    swings.find(|swing| swing.there.max > 0.0 && swing.back.max > 0.0)
}

/// Returns the times to try, which are around the mean ones of some runs. There are none if the runs have too few ways.
fn times(swing: Swing, real: &[Flown]) -> Option<impl Iterator<Item = Swing>> {
    let numbers = &AIMBEAST.flight_times;
    let ways = [0, 1].map(|way| real.iter().map(|run| run.ways[way]).sum::<u32>());
    let sum = |part: usize| real.iter().map(|run| run.times[part]).sum::<f64>();
    let count = ways[0] + ways[1];
    let [up, down] = [0, 1].map(|way| sum(way) / f64::from(ways[way]));
    let rest = sum(2) / f64::from(count);
    let pause = if swing.pause.mean() > 0.0 {
        swing.pause.times(rest / swing.pause.mean())
    } else {
        Range::new(0.0, 2.0 * rest)
    };
    let around = |mean: f64, spread: f64| Range::new(mean * (1.0 - spread), mean * (1.0 + spread));
    let is_known = ways.into_iter().all(|count| count > 0) && count as usize >= numbers.fewest;
    let pairs = numbers.factors.iter().flat_map(|factor| {
        let spreads = numbers.spreads.iter();
        spreads.map(move |spread| (factor, spread))
    });
    is_known.then(|| {
        pairs.map(move |(factor, spread)| Swing {
            there: around(up * factor, *spread),
            back: around(down * factor, *spread),
            pause,
            ..swing
        })
    })
}
