//! Lets a player touch bots whom the own weapon hits at the place of the player (docs/porting-followup.md, C-118).
//!
//! The camera hangs above such a player and looks straight down, and the weapon shoots by itself. So walking into somebody is all that the player does.

#[cfg(test)]
mod tests;

use crate::courses::{bends, straight};
use crate::numbers::CONVERT;
use crate::rebounds::Played;
use contracts::scenario::map::Mover;
use contracts::scenario::profiles::{Bend, Bot, Touch};
use contracts::scenario::{BotKind, Order, Scenario};
use contracts::scene::{Scene, Show, Wish};
use geometry::maths::Maths;
use geometry::space::Point;
use simulation::session::finish;

/// Returns how near the axis of the player comes to the middle of a bot that ends the run at a touch, if the player only touches bots.
pub(crate) fn contact(scenario: &Scenario) -> Option<f64> {
    if !is_by_touch(scenario) {
        return None;
    }
    let mut bots = bots(scenario);
    let deadly = bots.find(|bot| moves(bot) && is_deadly(scenario, bot))?;
    Some(reach(scenario, deadly))
}

/// Changes a scenario in which the player only touches bots: those that end the run become things that go back and forth, and all others wait for a touch. Nothing changes if one of them moves in another way in a run of the source.
pub(crate) fn settle(source: Played, scenario: &mut Scenario) {
    if contact(scenario).is_none() {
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

/// Tells whether the player walks below a camera that looks straight down, and whether each bot stands still or ends the run.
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
    let fits = |bot: &Bot| !moves(bot) || is_deadly(scenario, bot);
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

/// Returns how near the axis of the player comes to the middle of a bot at a touch: both bodies for a bite, and else the bot and the shot or its explosion.
fn reach(scenario: &Scenario, bot: &Bot) -> f64 {
    let own = bot.character.hitbox.radius;
    let Some(player) = scenario.player.as_ref().map(|player| &player.value) else {
        return own;
    };
    if takes_life(scenario, bot) {
        return own + player.character.hitbox.radius;
    }
    let weapon = player.weapons.first();
    let shot = weapon.and_then(|weapon| weapon.value.projectile.as_ref());
    own + shot.map_or(0.0, |shot| shot.radius.max(shot.explosion_radius))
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
    let spawns = &scenario.geometry.as_ref()?.value.player_spawns;
    let start = spawns.first()?.position;
    let player = &scenario.player.as_ref()?.value;
    let speed = player.character.movement.speed;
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
        let steps = places.windows(2).map(|pair| (pair[1] - pair[0]).length());
        let fastest = steps.fold(0.0, f64::max) * scene.rate;
        let bends = bends(&places, scene.rate, CONVERT.touches.same * fastest);
        let late = first as f64 / scene.rate;
        let mover = mover(&bends, late, reach(scenario, bot))?;
        let mover = timed(mover, &places, late, scene.rate);
        movers.push(aside(
            slowed(mover, scenario.time_scale.value),
            start,
            speed,
        ));
    }
    Some(movers)
}

/// Returns the same movement with the times of a run, in which a bot also needs time to turn. They are counted from where it passes the middle between both ends.
fn timed(mover: Mover, places: &[Point], late: f64, rate: f64) -> Mover {
    let [first, second] = mover.ends;
    let middle = (first + second) * 0.5;
    let way = second - first;
    let ahead: Vec<_> = places.iter().map(|it| (*it - middle).dot(way)).collect();
    let pairs = ahead.windows(2).enumerate();
    let passes = pairs.filter(|(_, pair)| (pair[0] < 0.0) != (pair[1] < 0.0));
    let passes = passes.map(|(index, pair)| {
        let part = pair[0] / (pair[0] - pair[1]);
        let time = late + (index as f64 + part) / rate;
        (time, pair[1] > pair[0])
    });
    let passes: Vec<_> = passes.collect();
    let ([(begin, leaves), ..], Some((end, _))) = (passes.as_slice(), passes.last()) else {
        return mover;
    };
    if passes.len() < 2 {
        return mover;
    }
    let time = (end - begin) / (passes.len() - 1) as f64;
    let half = if *leaves { -time / 2.0 } else { time / 2.0 };
    Mover {
        wait: (begin + half).max(0.0),
        time,
        ..mover
    }
}

/// Returns the same movement in seconds of the game, which can go faster than those of a run.
fn slowed(mover: Mover, time_scale: f64) -> Mover {
    Mover {
        wait: mover.wait * time_scale,
        time: mover.time * time_scale,
        ..mover
    }
}

/// Lets something wait at its other end, and one way longer, if the player, who starts somewhere and has a speed, could run into it before it leaves the first one, where it is not yet in the source. So it joins the same rhythm there.
fn aside(mover: Mover, start: Point, speed: f64) -> Mover {
    let [near, far] = mover.ends.map(|end| {
        let way = end - start;
        way.x.hypotenuse(way.y)
    });
    if near - mover.reach >= speed * mover.wait || far <= near {
        return mover;
    }
    let [first, second] = mover.ends;
    Mover {
        ends: [second, first],
        wait: mover.wait + mover.time,
        ..mover
    }
}

/// Returns how something moves whose way has these bends, if all of them but the first one are at two places. These are where it turns on average. It waits at the first place where it turns until it does so in the source.
fn mover(bends: &[Bend], late: f64, reach: f64) -> Option<Mover> {
    let numbers = &CONVERT.touches;
    let [begin, first, _, ..] = bends else {
        return None;
    };
    let mean = |end: usize| {
        let turns = bends[1..].iter().skip(end).step_by(2);
        let count = turns.clone().count() as f64;
        turns.fold(Point::default(), |sum, bend| sum + bend.place) * (1.0 / count)
    };
    let ends = [mean(0), mean(1)];
    let mut turns = bends[1..].iter().zip([0, 1].into_iter().cycle());
    let speed = first.speed.length();
    let is_even = turns.all(|(bend, end)| {
        let way = (bend.place - ends[end]).length();
        let is_same = (bend.speed.length() - speed).abs() <= numbers.same * speed;
        way <= numbers.near * speed && is_same
    });
    is_even.then(|| Mover {
        ends,
        wait: late + straight(begin, ends[0]),
        time: (ends[1] - ends[0]).length() / speed,
        reach,
    })
}

/// Puts the movers into the map and lets all other bots wait for a touch. The run ends when as many of them are gone as may die in the source.
fn change(scenario: &mut Scenario, movers: Vec<Mover>) {
    let is_over = ends_run(scenario);
    let points = scenario.points.per_kill.value;
    let deadly: Vec<_> = bots(scenario)
        .map(|bot| moves(bot) && is_deadly(scenario, bot))
        .collect();
    let radii: Vec<_> = bots(scenario).map(|bot| reach(scenario, bot)).collect();
    let bots = &mut scenario.bots.value;
    bots.count -= movers.len() as i32;
    let kinds = std::mem::take(&mut bots.kinds)
        .into_iter()
        .zip(deadly)
        .zip(radii);
    let mut left: Vec<BotKind> = Vec::new();
    for ((mut kind, _), radius) in kinds.filter(|((_, is_deadly), _)| !is_deadly) {
        kind.places = Vec::new();
        if let Some(bot) = &mut kind.profile {
            bot.value.touch = Some(Touch {
                points,
                ends: is_over,
            });
            bot.value.character.hitbox.radius = radius;
            bot.value.patterns = Vec::new();
        }
        left.push(kind);
    }
    if let ([only], false) = (left.as_slice(), is_over) {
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
