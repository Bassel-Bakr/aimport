//! Lets a player touch bots whom the own weapon hits at the place of the player (docs/porting-followup.md, C-118).
//!
//! The camera hangs above such a player and looks straight down, and the weapon shoots by itself. So walking into somebody is all that the player does.

#[cfg(test)]
mod tests;

use crate::numbers::CONVERT;
use crate::rebounds::Played;
use contracts::scenario::map::Mover;
use contracts::scenario::profiles::{Bot, Touch};
use contracts::scenario::{BotKind, Order, Scenario};
use contracts::scene::{Scene, Show, Wish};
use geometry::maths::Maths;
use geometry::space::{Point, Rotation};
use physics::obstacles::Obstacles;
use simulation::session::finish;

/// Reason for a bot that moves slowly in the source and stands still.
const STILL: &str = "it stands still, because it is gone as soon as it touches anything, and that could be a wall as well";

/// Returns how near the axis of the player comes to the middle of a bot that ends the run at a touch, if the player only touches bots.
pub(crate) fn contact(scenario: &Scenario) -> Option<f64> {
    if !is_by_touch(scenario) {
        return None;
    }
    let map = &scenario.geometry.as_ref()?.value;
    let kinds = scenario.bots.value.kinds.iter();
    let reaches = kinds.filter_map(|kind| {
        let bot = &kind.profile.as_ref()?.value;
        let area = map.areas(&kind.name).first()?;
        let is_deadly = moves(bot) && is_deadly(scenario, bot);
        is_deadly.then(|| touch(scenario, bot, area.position, area.rotation).1)
    });
    reaches.reduce(f64::max)
}

/// Changes a scenario in which the player only touches bots: those that end the run become things that go back and forth, and all others wait for a touch. Nothing changes if one of them moves in another way in a run of the source.
pub(crate) fn settle(source: Played, scenario: &mut Scenario) {
    if !is_by_touch(scenario) {
        return;
    }
    let Some(scene) = play(source, scenario) else {
        return;
    };
    let Some(movers) = movers(scenario, &scene) else {
        return;
    };
    change(scenario, movers);
}

/// Tells whether the player walks below a camera that looks straight down, and whether each bot stands still, is much slower than the player or ends the run.
fn is_by_touch(scenario: &Scenario) -> bool {
    let walks = scenario.player.as_ref().is_some_and(|player| {
        let player = &player.value;
        player.above.is_some() && player.character.movement.speed > 0.0
    });
    let is_known = scenario
        .bots
        .value
        .kinds
        .iter()
        .all(|it| it.profile.is_some());
    let player = scenario.player.as_ref();
    let speed = player.map_or(0.0, |it| it.value.character.movement.speed);
    let is_slow = |bot: &Bot| bot.character.movement.speed <= speed * CONVERT.touches.slow;
    let fits = |bot: &Bot| !moves(bot) || is_deadly(scenario, bot) || is_slow(bot);
    walks && is_known && scenario.geometry.is_some() && bots(scenario).all(fits)
}

/// Returns the bots of a scenario.
fn bots(scenario: &Scenario) -> impl Iterator<Item = &Bot> {
    let kinds = scenario.bots.value.kinds.iter();
    kinds.filter_map(|kind| Some(&kind.profile.as_ref()?.value))
}

/// Tells whether a bot can move.
fn moves(bot: &Bot) -> bool {
    let movement = &bot.character.movement;
    !bot.patterns.is_empty() && movement.speed > 0.0 && movement.acceleration > 0.0
}

/// Tells whether a hit on a bot does as much damage as ends the run.
fn ends_run(scenario: &Scenario) -> bool {
    let weapon = scenario
        .player
        .as_ref()
        .and_then(|it| it.value.weapons.first());
    let damage = weapon.map_or(0.0, |weapon| weapon.value.damage.body);
    let limit = scenario.damage_limit.value;
    limit.is_some_and(|limit| damage > 0.0 && damage >= limit)
}

/// Tells whether the bite of a bot takes the only life of the player.
fn takes_life(scenario: &Scenario, bot: &Bot) -> bool {
    let is_last = scenario
        .player_lives
        .value
        .is_some_and(|lives| lives <= 1.0);
    let player = scenario.player.as_ref();
    let health = player.map_or(f64::INFINITY, |it| it.value.character.health);
    is_last && bot.bite >= health.max(f64::MIN_POSITIVE)
}

/// Tells whether a touch of a bot ends the run.
fn is_deadly(scenario: &Scenario, bot: &Bot) -> bool {
    ends_run(scenario) || takes_life(scenario, bot)
}

/// Returns how far beside a bot at a place the middle is of where it is touched, and how near the axis of the player comes to that. A shot or its explosion has to meet the bot. A bite only reaches a ball right in front of the bot, where it looks.
fn touch(scenario: &Scenario, bot: &Bot, place: Point, view: Rotation) -> (Point, f64) {
    let own = bot.character.hitbox.radius;
    let Some(player) = scenario.player.as_ref().map(|player| &player.value) else {
        return (Point::default(), own);
    };
    if takes_life(scenario, bot) {
        let body = &player.character.hitbox;
        let [front, ..] = view.axes();
        let ball = front * (own + bot.jaw);
        let straight = body.height / 2.0 - body.radius;
        let above = (place.z + ball.z - middle(scenario)).abs() - straight.max(0.0);
        let far = bot.jaw + body.radius;
        let reach = (far * far - above.max(0.0) * above.max(0.0))
            .max(0.0)
            .sqrt();
        return (Point::new(ball.x, ball.y, 0.0), reach);
    }
    let weapon = player.weapons.first();
    let shot = weapon.and_then(|weapon| weapon.value.projectile.as_ref());
    let shot = shot.map_or(0.0, |shot| shot.radius.max(shot.explosion_radius));
    (Point::default(), own + shot)
}

/// Returns how high the middle of the player is who stands where a run begins.
fn middle(scenario: &Scenario) -> f64 {
    let map = scenario.geometry.as_ref().map(|map| &map.value);
    let start = map.and_then(|map| map.player_spawns.first());
    let (Some(map), Some(start), Some(player)) = (map, start, &scenario.player) else {
        return 0.0;
    };
    let start = start.position;
    let column = Obstacles::of(map).column(start.x, start.y);
    let floors = column.iter().map(|solid| solid.max);
    let floor = floors.filter(|top| *top <= start.z).reduce(f64::max);
    let half = player.value.character.hitbox.height / 2.0;
    floor.map_or(start.z, |floor| floor + half)
}

/// Plays a run of the source in which the player stands still, because its recordings are missing.
fn play(source: Played, scenario: &Scenario) -> Option<Scene> {
    let numbers = &CONVERT.touches;
    let wish = Wish {
        time: scenario.time_limit.value.min(numbers.longest),
        life: None,
        seed: numbers.seed,
        frames: None,
    };
    let Played {
        game, file, name, ..
    } = source;
    let played = finish(game.play(file, name, &|_| None, Show::Watch(wish)));
    played.and_then(Result::ok)
}

/// Returns how each bot moves that ends the run, if all of them go back and forth.
fn movers(scenario: &Scenario, scene: &Scene) -> Option<Vec<Mover>> {
    let mut movers = Vec::new();
    let map = &scenario.geometry.as_ref()?.value;
    for track in &scene.tracks {
        let moments = track.as_chunks::<6>().0;
        let first = moments.iter().position(|moment| moment[0] >= 0.0)?;
        let number = moments[first][0];
        let name = &scene.bots.get(number as usize)?.name;
        let kinds = &mut scenario.bots.value.kinds.iter();
        let kind = kinds.find(|kind| kind.name == *name)?;
        let bot = &kind.profile.as_ref()?.value;
        if !(moves(bot) && is_deadly(scenario, bot)) {
            continue;
        }
        let there = moments[first..].iter();
        let there = there.take_while(|moment| moment[0] == number);
        let places = there.map(|moment| Point::from([1, 2, 3].map(|it| f64::from(moment[it]))));
        let places: Vec<_> = places.collect();
        let late = first as f64 / scene.rate;
        let areas = map.areas(name).iter();
        let area = areas.min_by(|one, other| {
            let [one, other] = [one, other].map(|area| (area.position - places[0]).length());
            one.total_cmp(&other)
        })?;
        let (beside, reach) = touch(scenario, bot, places[0], area.rotation);
        let mover = mover(&places, late, scene.rate)?;
        let mover = Mover {
            ends: mover.ends.map(|end| end + beside),
            reach,
            look: bot.character.hitbox.radius,
            ..mover
        };
        movers.push(begun(slowed(mover, scenario.time_scale.value)));
    }
    Some(movers)
}

/// Returns how something moves that was at these places, so many in a second, the first one after some seconds, if it goes back and forth on a straight line. It waits at the first end until it turns there. The times are counted from where it passes the middle between both ends.
fn mover(places: &[Point], late: f64, rate: f64) -> Option<Mover> {
    let far = |from: Point| {
        let places = places.iter().copied();
        places.max_by(|one, other| (*one - from).length().total_cmp(&(*other - from).length()))
    };
    let low = far(*places.first()?)?;
    let high = far(low)?;
    let way = high - low;
    let length = way.length();
    let numbers = &CONVERT.touches;
    let is_beside = |place: &Point| {
        let along = way * ((*place - low).dot(way) / (length * length));
        (*place - low - along).length() > numbers.straight * length
    };
    if length <= 0.0 || places.iter().any(is_beside) {
        return None;
    }
    let parts = places
        .iter()
        .map(|it| (*it - low).dot(way) / (length * length));
    let parts: Vec<_> = parts.collect();
    let passes = passes(&parts, late, rate);
    let ([(begin, rises), .., (end, _)], true) = (passes.as_slice(), turns_at_ends(&parts)) else {
        return None;
    };
    let time = (end - begin) / (passes.len() - 1) as f64;
    let begins_there = begin - time / 2.0 >= late;
    let wait = begin
        + if begins_there {
            -time / 2.0
        } else {
            time / 2.0
        };
    let is_low = *rises == begins_there;
    let ends = if is_low { [low, high] } else { [high, low] };
    let eased = parts.iter().enumerate().filter_map(|(index, part)| {
        let ways = (late + index as f64 / rate - wait) / time;
        let part = if is_low { *part } else { 1.0 - part };
        let is_back = ways.rem_euclid(2.0) >= 1.0;
        let part = if is_back { 1.0 - part } else { part };
        (ways >= 0.0).then_some([ways.fract(), part])
    });
    let eased: Vec<_> = eased.collect();
    Some(Mover {
        ends,
        wait,
        time,
        reach: 0.0,
        look: 0.0,
        power: power(&eased),
    })
}

/// Returns when something passes the middle between two ends, and whether it goes to the second one then. Its places are parts of the way between these.
fn passes(parts: &[f64], late: f64, rate: f64) -> Vec<(f64, bool)> {
    let pairs = parts.windows(2).enumerate();
    let passes = pairs.filter(|(_, pair)| (pair[0] < 0.5) != (pair[1] < 0.5));
    let passes = passes.map(|(index, pair)| {
        let part = (0.5 - pair[0]) / (pair[1] - pair[0]);
        (late + (index as f64 + part) / rate, pair[1] > pair[0])
    });
    passes.collect()
}

/// Tells whether something only turns near both ends of its way. Where it is twice at the same place in a row, it can turn as well.
fn turns_at_ends(parts: &[f64]) -> bool {
    let near = CONVERT.touches.near;
    let steps = parts.windows(2).map(|pair| (pair[0], pair[1] - pair[0]));
    let mut steps = steps.filter(|(_, step)| *step != 0.0);
    let Some((_, mut last)) = steps.next() else {
        return false;
    };
    steps.all(|(place, step)| {
        let turns = step * last < 0.0;
        last = step;
        !turns || place <= near || place >= 1.0 - near
    })
}

/// Returns the power of the time with which a movement begins and ends each way, from parts of the time with the parts of the way that it has gone then.
fn power(eased: &[[f64; 2]]) -> f64 {
    let numbers = &CONVERT.touches;
    let error = |power: f64| -> f64 {
        let errors = eased.iter().map(|[time, part]| {
            let half = (2.0 * time.min(1.0 - time)).power(power) / 2.0;
            let own = if *time < 0.5 { half } else { 1.0 - half };
            (own - part) * (own - part)
        });
        errors.sum()
    };
    let powers = (0..=numbers.powers).map(|step| 1.0 + f64::from(step) * numbers.finer);
    let best = powers.min_by(|one, other| error(*one).total_cmp(&error(*other)));
    best.unwrap_or(1.0)
}

/// Returns the same movement in seconds of the game, which can go faster than those of a run.
fn slowed(mover: Mover, time_scale: f64) -> Mover {
    Mover {
        wait: mover.wait * time_scale,
        time: mover.time * time_scale,
        ..mover
    }
}

/// Lets something begin at its other end at once if it would have to wait for long at the first one. Everything moves from the begin on in the source, but here nothing can begin in the middle of its way.
fn begun(mover: Mover) -> Mover {
    if mover.wait <= CONVERT.touches.patience {
        return mover;
    }
    let [first, second] = mover.ends;
    Mover {
        ends: [second, first],
        wait: 0.0,
        ..mover
    }
}

/// Returns a kind of bot that stands still and waits for a touch. It has no speed either, because a bot without a pattern that has one creeps to the middle of the map in the new game.
pub(crate) fn waiting(mut kind: BotKind, touch: Touch) -> BotKind {
    kind.places = Vec::new();
    if let Some(bot) = &mut kind.profile {
        if moves(&bot.value) {
            bot.caveats.push(STILL);
        }
        bot.value.touch = Some(touch);
        bot.value.patterns = Vec::new();
        let movement = &mut bot.value.character.movement;
        (movement.speed, movement.crouch_speed, movement.acceleration) = (0.0, 0.0, 0.0);
    }
    kind
}

/// Puts the movers into the map and lets all other bots wait for a touch. The run ends when as many of them are gone as may die in the source.
fn change(scenario: &mut Scenario, movers: Vec<Mover>) {
    let is_over = ends_run(scenario);
    let has_end = !is_over && scenario.kills_to_end().is_some();
    let points = scenario.points.per_kill.value;
    let deadly: Vec<_> = bots(scenario)
        .map(|bot| moves(bot) && is_deadly(scenario, bot))
        .collect();
    let bots = &mut scenario.bots.value;
    bots.count -= movers.len() as i32;
    let kinds = std::mem::take(&mut bots.kinds).into_iter().zip(deadly);
    let mut left: Vec<BotKind> = Vec::new();
    let touch = Touch {
        points,
        ends: is_over,
    };
    for (kind, _) in kinds.filter(|(_, is_deadly)| !is_deadly) {
        left.push(waiting(kind, touch));
    }
    if let ([only], true) = (left.as_slice(), has_end) {
        left = vec![only.clone(); bots.count.max(1) as usize];
        bots.order = Order::Rounds;
    }
    bots.kinds = left;
    if let Some(map) = &mut scenario.geometry {
        map.value.movers = movers;
    }
    if let Some(player) = &mut scenario.player {
        player.value.touches = true;
        for weapon in &mut player.value.weapons {
            (weapon.value.damage.body, weapon.value.damage.head) = (0.0, 0.0);
        }
    }
}
