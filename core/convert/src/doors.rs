//! Turns bots that stand in doorways until another bot takes them away into doors (docs/porting-followup.md, C-120).
//!
//! No setting says that. So the source is played, every bot is shot as soon as it appears, and whoever nobody can kill and is gone at the same moment as another
//! one is a door.

mod bars;
#[cfg(test)]
mod tests;

use crate::numbers::CONVERT;
use crate::reach::{Ground, Reach};
use crate::rebounds::Played;
use contracts::NewScenario;
use contracts::choices::{Choice, Choices};
use contracts::report::Report;
use contracts::run::{Hit, Later, Moment, Talk, Turn};
use contracts::scenario::map::{Area, Door, Effect, Map, Passage, SpawnGroup, Way};
use contracts::scenario::profiles::Bot;
use contracts::scenario::{BotKind, Order, Scenario};
use contracts::scene::{Scene, Show, Wish};
use contracts::trainer::{FileName, Trainer};
use geometry::maths::Maths;
use geometry::space::Point;
use physics::obstacles::Obstacles;
use simulation::session::finish;
use std::cell::RefCell;
use std::rc::Rc;
use support::parallel::in_parallel;

/// Reason for a bot that is a door.
const DOOR: &str = "nobody can kill it, so a block takes its place that is gone as soon as all bots in front of it are dead";

/// Reason for a bot that opens a door or a way out.
const OPENER: &str = "nothing reacts to a certain bot in the new game, so what it does happens when all bots before it are dead";

/// Reason for doors, and for what opens them, if somebody wants all of them to be open.
const OPEN: &str = "all doors and ways back are open from the begin, as chosen";

/// Reason for a bot that would fall or be gone without a kill.
const STILL: &str =
    "it stands still, because it would fall and be gone without a kill, and the doors count kills";

/// The end of the name of a bot that stands still.
const ALONE: &str = " (still)";

/// A life of a bot in a run.
#[derive(Debug, Clone, PartialEq)]
struct Life {
    /// Its place in the list.
    slot: usize,
    /// Its number among all lives there.
    number: u64,
    /// The name of its kind.
    name: String,
    /// Where its middle was at first.
    place: Point,
    /// When it began.
    begin: f64,
    /// When it ended, if it did.
    end: Option<f64>,
    /// Whether shots did that.
    is_shot: bool,
}

/// Something that opens at the death of some bots.
#[derive(Debug, Clone)]
struct Lock {
    /// The doors that are gone then, by their places in the list of lives.
    doors: Vec<usize>,
    /// The way out that opens then, if that is what it does.
    way: Option<Passage>,
    /// The bot that does it.
    opener: usize,
    /// The lives before it at the same place in the list, which have to end first.
    needs: Vec<usize>,
    /// The number of kills after which it is open, once that is known.
    kills: Option<u32>,
}

/// Changes a scenario in which bots are doors. Nothing changes if it has none, or if one of them never opens.
pub(crate) fn settle(
    source: Played,
    scenario: &mut Scenario,
    choices: Choices,
    report: &mut Report,
) {
    if !has_doors(scenario) {
        return;
    }
    let Some(lives) = play(source, scenario) else {
        return;
    };
    let Some(locks) = locks(scenario, &lives) else {
        return;
    };
    let Some((locks, reach)) = counted(scenario, &lives, locks) else {
        return;
    };
    let Some(mut new) = changed(scenario, &lives, &locks, &reach) else {
        return;
    };
    let is_shut = choices.has(Choice::Doors);
    report.offer(Choice::Doors);
    tell(scenario, &lives, &locks, is_shut, report);
    if !is_shut {
        open(&mut new);
    }
    *scenario = new;
}

/// Opens all doors and ways back from the begin on.
fn open(scenario: &mut Scenario) {
    if let Some(map) = &mut scenario.geometry {
        map.value.doors.iter_mut().for_each(|door| door.kills = 0);
        map.value.ways.iter_mut().for_each(|way| way.kills = 0);
    }
}

/// Tells whether some bots of a scenario may be doors: nobody can kill them, they stand still, and no bot comes back for ever except a few.
fn has_doors(scenario: &Scenario) -> bool {
    let limited = scenario
        .bot_lives
        .value
        .iter()
        .filter(|lives| **lives > 0.0);
    let is_limited = 2 * limited.count() > scenario.bot_lives.value.len();
    let walks = scenario
        .player
        .as_ref()
        .is_some_and(|player| player.value.character.movement.speed > 0.0);
    let mut kinds = scenario.bots.value.kinds.iter();
    is_limited && walks && scenario.geometry.is_some() && kinds.any(|kind| guards(scenario, kind))
}

/// Tells whether a kind of bot could be a door.
fn guards(scenario: &Scenario, kind: &BotKind) -> bool {
    profile(kind).is_some_and(|bot| is_guard(scenario, bot))
}

/// Returns the settings of a kind of bot, if they are known.
fn profile(kind: &BotKind) -> Option<&Bot> {
    kind.profile.as_ref().map(|bot| &bot.value)
}

/// Returns the damage of a shot of the player.
fn damage(scenario: &Scenario) -> f64 {
    let player = scenario.player.as_ref();
    let weapon = player.and_then(|player| player.value.weapons.first());
    weapon.map_or(0.0, |weapon| weapon.value.damage.body)
}

/// Tells whether nobody can kill a bot that stands still, because it survives a shot and heals wholly within a second.
fn is_guard(scenario: &Scenario, bot: &Bot) -> bool {
    let body = &bot.character;
    let heals = body.regeneration >= body.health && body.health > damage(scenario);
    heals && (bot.patterns.is_empty() || body.movement.speed <= 0.0)
}

/// Plays a run of the source in which each bot is shot that is there for some time and has a successor, but for those that nobody can kill. If all were shot, a number of kills could end the run. Bots that do something and die by themselves are gone before that. Returns all lives.
fn play(source: Played, scenario: &Scenario) -> Option<Vec<Life>> {
    let numbers = &CONVERT.doors;
    let lives: Rc<RefCell<Vec<Life>>> = Rc::default();
    let kinds = &scenario.bots.value.kinds;
    let names: Vec<_> = kinds.iter().map(|kind| kind.name.clone()).collect();
    let guards: Vec<_> = kinds.iter().map(|kind| guards(scenario, kind)).collect();
    let limits = scenario.bot_lives.value.iter();
    let followed: Vec<_> = limits.map(|limit| *limit > 1.0).collect();
    let (own, mut now) = (lives.clone(), 0.0);
    let mut talk = move |moments: Vec<Moment>| {
        let mut lives = own.borrow_mut();
        moments
            .iter()
            .for_each(|moment| note(&mut lives, moment, &names));
        now += numbers.beat;
        let hits = moments.last().map_or_else(Vec::new, |moment| {
            shots(&mut lives, moment, [&guards, &followed])
        });
        let turn = (now <= numbers.time).then(|| Turn {
            until: now,
            hits,
            ..Turn::default()
        });
        Box::pin(async move { turn }) as Later<'static, Option<Turn>>
    };
    let talk: &mut Talk = &mut talk;
    let Played {
        game,
        file,
        name,
        find_file,
    } = source;
    let show = Show::Play {
        seed: numbers.seed,
        talk,
    };
    finish(game.play(file, name, find_file, show))?.ok()?;
    Some(lives.take())
}

/// Returns a deadly hit on each bot that is there for long enough, is no door and has a successor, and writes that down. Two lists say so for each kind of bot and for each place in the list of bots.
fn shots(lives: &mut [Life], moment: &Moment, [guards, followed]: [&[bool]; 2]) -> Vec<Hit> {
    let open = lives.iter_mut().filter(|life| {
        let is_followed = followed.get(life.slot).copied().unwrap_or(false);
        let time = moment.time - life.begin;
        is_followed && life.end.is_none() && time >= CONVERT.doors.patience
    });
    let hits = open.filter_map(|life| {
        let bot = moment.bots.get(life.slot)?.as_ref()?;
        let is_guard = guards.get(bot.kind).copied().unwrap_or(true);
        (!is_guard && bot.number == life.number).then(|| {
            life.is_shot = true;
            Hit {
                slot: life.slot,
                number: life.number,
                damage: f64::from(bot.health) + 1.0,
                time: moment.time,
            }
        })
    });
    hits.collect()
}

/// Writes down which lives begin and end at a moment.
fn note(lives: &mut Vec<Life>, moment: &Moment, names: &[String]) {
    for life in lives.iter_mut().filter(|life| life.end.is_none()) {
        let there = moment.bots.get(life.slot).and_then(Option::as_ref);
        if there.is_none_or(|bot| bot.number != life.number) {
            life.end = Some(moment.time);
        }
    }
    for (slot, bot) in moment.bots.iter().enumerate() {
        let Some(bot) = bot else { continue };
        let is_known = |life: &Life| life.slot == slot && life.number == bot.number;
        if let Some(name) = names.get(bot.kind).filter(|_| !lives.iter().any(is_known)) {
            lives.push(Life {
                slot,
                number: bot.number,
                name: name.clone(),
                place: Point::from(bot.place.map(f64::from)),
                begin: moment.time,
                end: None,
                is_shot: false,
            });
        }
    }
}

/// Returns everything that opens in a run with these lives, if each door does.
fn locks(scenario: &Scenario, lives: &[Life]) -> Option<Vec<Lock>> {
    let kind = |life: &Life| {
        let mut kinds = scenario.bots.value.kinds.iter();
        kinds.find(|kind| kind.name == life.name)
    };
    let is_door = |life: &Life| kind(life).is_some_and(|kind| guards(scenario, kind));
    let mut locks: Vec<Lock> = Vec::new();
    let lock = |opener: usize| {
        let own = &lives[opener];
        let before = lives.iter().enumerate();
        let before = before.filter(|(_, it)| it.slot == own.slot && it.number < own.number);
        Lock {
            doors: Vec::new(),
            way: None,
            opener,
            needs: before.filter(|(_, it)| it.is_shot).map(|it| it.0).collect(),
            kills: None,
        }
    };
    for (index, life) in lives.iter().enumerate().filter(|it| is_door(it.1)) {
        let end = life.end?;
        let gone = lives.iter().enumerate().filter(|(_, other)| {
            let is_then = |time: f64| (time - end).abs() <= CONVERT.doors.moment;
            other.number > 0 && !other.is_shot && other.end.is_some_and(is_then)
        });
        let far = |other: &Life| (other.place - life.place).length();
        let (opener, _) = gone.min_by(|one, other| far(one.1).total_cmp(&far(other.1)))?;
        match locks.iter_mut().find(|lock| lock.opener == opener) {
            Some(lock) => lock.doors.push(index),
            None => locks.push(Lock {
                doors: vec![index],
                ..lock(opener)
            }),
        }
    }
    let throws = |life: &Life| {
        let shove = kind(life).and_then(profile).and_then(|bot| bot.shove);
        !life.is_shot && life.end.is_some() && shove.is_some_and(|shove| shove.up.min > 0.0)
    };
    let throwers = lives.iter().enumerate().filter(|it| throws(it.1));
    let map = scenario.geometry.as_ref().map(|map| &map.value)?;
    let throwers = throwers.map(|(index, life)| Lock {
        way: above(map, life.place),
        ..lock(index)
    });
    let ways: Vec<_> = throwers
        .filter(|way| locks.iter().all(|lock| lock.opener != way.opener))
        .collect();
    if ways.iter().any(|lock| lock.way.is_none()) {
        return None;
    }
    locks.extend(ways);
    (!locks.is_empty() && locks.iter().all(|lock| !lock.needs.is_empty())).then_some(locks)
}

/// Lists the lives whose end is a kill, by their places: those that were shot, and all others that have no successor and are no doors. Of a bot that comes back for ever, only the first one counts.
fn kills(scenario: &Scenario, lives: &[Life]) -> Vec<usize> {
    let limits = &scenario.bot_lives.value;
    let is_door = |life: &Life| {
        let mut kinds = scenario.bots.value.kinds.iter();
        kinds.any(|kind| kind.name == life.name && guards(scenario, kind))
    };
    let is_only = |life: &Life| {
        let limit = limits.get(life.slot).copied().unwrap_or_default();
        limit <= 1.0 && life.number == 0 && !is_door(life)
    };
    let all = lives.iter().enumerate();
    let all = all.filter(|(_, life)| life.is_shot || is_only(life));
    all.map(|(index, _)| index).collect()
}

/// Finds after how many kills each lock opens: as soon as all bots are dead that belong to a place that somebody can get to before. Returns also all places at the end.
fn counted(
    scenario: &Scenario,
    lives: &[Life],
    mut locks: Vec<Lock>,
) -> Option<(Vec<Lock>, Reach)> {
    let mut ground = Ground::new(scenario)?;
    let ends = |locks: &[Lock], is_open: fn(&Lock) -> bool| -> Vec<Point> {
        let locks = locks.iter().filter(|lock| is_open(lock));
        let ways = locks.filter_map(|lock| lock.way);
        ways.map(|way| way.place).collect()
    };
    let whole = ground.flood(&ends(&locks, |_| true), &[]);
    let kills = kills(scenario, lives);
    let homes: Vec<_> = kills
        .iter()
        .map(|life| Some((*life, whole.nearest(lives[*life].place)?)))
        .collect::<Option<_>>()?;
    let radius = |life: &Life| {
        let mut kinds = scenario.bots.value.kinds.iter();
        let kind = kinds.find(|kind| kind.name == life.name);
        kind.and_then(profile)
            .map_or(0.0, |bot| bot.character.hitbox.radius)
    };
    while locks.iter().any(|lock| lock.kills.is_none()) {
        let closed = locks.iter().filter(|lock| lock.kills.is_none());
        let closed = closed.flat_map(|lock| &lock.doors);
        let closed: Vec<_> = closed
            .map(|life| (lives[*life].place, radius(&lives[*life])))
            .collect();
        let more = ends(&locks, |lock| lock.kills.is_some());
        let open = ground.flood(&more, &closed);
        let inside = homes.iter().filter(|(_, home)| open.has(*home));
        let inside: Vec<_> = inside.map(|(life, _)| *life).collect();
        let is_ready = |lock: &Lock| lock.needs.iter().all(|life| inside.contains(life));
        let ready = locks.iter_mut().filter(|lock| lock.kills.is_none());
        let mut ready = ready.filter(|lock| is_ready(lock)).peekable();
        ready.peek()?;
        ready.for_each(|lock| lock.kills = Some(inside.len() as u32));
    }
    Some((locks, whole))
}

/// Returns where the lowest teleporter leads that is above a place.
fn above(map: &Map, place: Point) -> Option<Passage> {
    let moves = map.zones.iter().filter_map(|zone| match zone.effect {
        Effect::Move(passage) => Some((zone, passage)),
        _ => None,
    });
    let above = moves.filter(|(zone, _)| {
        let way = zone.rotation.inverse().apply(place - zone.position);
        let half = zone.size * 0.5;
        way.x.abs() <= half.x && way.y.abs() <= half.y && zone.position.z > place.z
    });
    let lowest = above.min_by(|one, other| one.0.position.z.total_cmp(&other.0.position.z));
    lowest.map(|(_, passage)| passage)
}

/// Returns a way out where the player gets to the part of the map in which a bot is that throws them into a teleporter.
fn way(map: &Map, opener: Point, (passage, kills): (Passage, u32), reach: &Reach) -> Option<Way> {
    let arrivals = map.zones.iter().filter_map(|zone| match zone.effect {
        Effect::Move(passage) => Some(passage),
        _ => None,
    });
    let far = |passage: &Passage| (passage.place - opener).length();
    let arrival = arrivals.min_by(|one, other| far(one).total_cmp(&far(other)))?;
    Some(Way {
        place: reach.middle(reach.nearest(arrival.place)?),
        rotation: arrival.rotation,
        passage,
        kills,
    })
}

/// Returns the scenario with doors and ways out instead of the bots that did that, and with all others once.
fn changed(scenario: &Scenario, lives: &[Life], locks: &[Lock], reach: &Reach) -> Option<Scenario> {
    let mut new = scenario.clone();
    let map = &mut new.geometry.as_mut()?.value;
    let obstacles = Obstacles::of(map);
    let wide = 2.0 * scenario.player.as_ref()?.value.character.hitbox.radius;
    let find = |name: &str| {
        let mut kinds = scenario.bots.value.kinds.iter();
        kinds.find(|kind| kind.name == name)
    };
    for lock in locks {
        let kills = lock.kills?;
        if let Some(passage) = lock.way {
            let way = way(map, lives[lock.opener].place, (passage, kills), reach)?;
            map.ways.push(way);
        }
        let bars = lock.doors.iter().map(|door| {
            let hitbox = &profile(find(&lives[*door].name)?)?.character.hitbox;
            let half = Point::new(hitbox.radius, hitbox.radius, hitbox.height * 0.5);
            Some([lives[*door].place - half, lives[*door].place + half])
        });
        let bars = bars::filled(bars.collect::<Option<_>>()?, &obstacles, wide);
        let doors = bars.into_iter().map(|[low, high]| Door {
            place: (low + high) * 0.5,
            size: high - low,
            kills,
        });
        map.doors.extend(doors);
    }
    let mut order = kills(scenario, lives);
    order.sort_by_key(|life| (lives[*life].number, lives[*life].slot));
    let mut groups: Vec<SpawnGroup> = Vec::new();
    let mut taken: Vec<Point> = Vec::new();
    let mut kinds = Vec::new();
    for life in order.into_iter().map(|life| &lives[life]) {
        let kind = find(&life.name)?;
        let apart = CONVERT.doors.apart * profile(kind)?.character.hitbox.radius;
        let is_free = |place: Point| taken.iter().all(|other| (*other - place).length() >= apart);
        let far = |area: &&Area| (area.position - life.place).length();
        let own = map.areas(&life.name).iter();
        let own = own.filter(|area| area.size != Point::default() || is_free(area.position));
        let own = own.min_by(|one, other| far(one).total_cmp(&far(other)));
        let area = own.filter(|area| far(area) <= apart).copied();
        let area = area.or_else(|| {
            Some(Area {
                position: reach.free(life.place, is_free)?,
                ..Area::default()
            })
        })?;
        taken.push(area.position);
        match groups.iter_mut().find(|group| group.bots[0] == life.name) {
            Some(group) => group.areas.push(area),
            None => groups.push(SpawnGroup {
                bots: vec![life.name.clone()],
                areas: vec![area],
                path: None,
            }),
        }
        kinds.push(BotKind {
            weight: 1.0,
            places: Vec::new(),
            ..kind.clone()
        });
    }
    map.spawn_groups = groups;
    let bots = &mut new.bots.value;
    bots.count = kinds.len() as i32;
    bots.turns = Vec::new();
    bots.order = Order::Rounds;
    new.bot_lives.value = vec![1.0; kinds.len()];
    bots.kinds = kinds;
    Some(new)
}

/// Says what became of the bots that were doors or opened one.
fn tell(scenario: &Scenario, lives: &[Life], locks: &[Lock], is_shut: bool, report: &mut Report) {
    let mut told: Vec<&str> = Vec::new();
    let doors = locks.iter().flat_map(|lock| &lock.doors);
    let [door, opener] = if is_shut {
        [(DOOR, "a block"), (OPENER, "nothing")]
    } else {
        [(OPEN, "nothing"); 2]
    };
    let doors = doors.map(|life| (life, door.0, door.1));
    let openers = locks.iter().map(|lock| (&lock.opener, opener.0, opener.1));
    for (life, reason, target) in doors.chain(openers) {
        let name = lives[*life].name.as_str();
        let mut kinds = scenario.bots.value.kinds.iter();
        let kind = kinds.find(|kind| kind.name == name);
        if let Some(bot) = kind.and_then(|kind| kind.profile.as_ref())
            && !told.contains(&name)
        {
            report.add_bot(bot, Some(target.to_owned()), &[reason]);
            told.push(name);
        }
    }
}

/// Returns a scenario with doors in which each bot stands still that falls or is gone without a kill in the new game, if there is one.
pub(crate) fn steadied(
    game: &dyn Trainer,
    scenario: &Scenario,
    write: impl Fn(&Scenario) -> Option<NewScenario>,
) -> Option<Scenario> {
    let numbers = &CONVERT.doors;
    let has_doors = |scenario: &Scenario| {
        let map = scenario.geometry.as_ref();
        map.is_some_and(|map| !map.value.doors.is_empty())
    };
    let mut new = has_doors(scenario).then(|| scenario.clone())?;
    let files = write(&new)?;
    let seeds: Vec<_> = (0..numbers.seeds).collect();
    let places = in_parallel(&seeds, |seed| {
        lost(game, &files, &scenario.name.value, *seed)
    });
    let mut is_changed = false;
    for place in places.into_iter().flatten().flatten() {
        is_changed |= steady(&mut new, place);
    }
    is_changed.then_some(new)
}

/// Returns where the bots began that fell or were gone in a run of new files with a player who does nothing.
fn lost(game: &dyn Trainer, files: &NewScenario, name: &str, seed: u64) -> Option<Vec<Point>> {
    let find = |wanted: &FileName| {
        let mut parts = files.parts.iter();
        let wanted = wanted.to_string().to_lowercase();
        let part = parts.find(|part| part.file_name().to_lowercase() == wanted);
        part.map(|part| part.content.clone())
    };
    let wish = Wish {
        time: CONVERT.doors.watched,
        life: None,
        seed,
        frames: Some(CONVERT.doors.frames),
    };
    let scene = finish(game.play(&files.content, name, &find, Show::Watch(wish)))?.ok()?;
    Some(fallen(&scene))
}

/// Returns where the bots began that fell or were gone in a run.
fn fallen(scene: &Scene) -> Vec<Point> {
    let mut places = Vec::new();
    for track in &scene.tracks {
        let moments = track.as_chunks::<6>().0;
        let Some(first) = moments.iter().position(|moment| moment[0] >= 0.0) else {
            continue;
        };
        let begin = moments[first];
        let is_lost = |moment: &[f32; 6]| {
            moment[0] < 0.0 || f64::from(begin[3] - moment[3]) > CONVERT.doors.drop
        };
        if moments[first..].iter().any(is_lost) {
            places.push(Point::from([1, 2, 3].map(|part| f64::from(begin[part]))));
        }
    }
    places
}

/// Lets the bot stand still that begins nearest to a place, and tells whether it moved before. It becomes a kind of its own.
fn steady(scenario: &mut Scenario, place: Point) -> bool {
    let Some(map) = &mut scenario.geometry else {
        return false;
    };
    let level = |area: &Area| {
        (area.position - place)
            .x
            .hypotenuse((area.position - place).y)
    };
    let groups = map.value.spawn_groups.iter().enumerate();
    let areas = groups.flat_map(|(group, own)| {
        let areas = own.areas.iter().enumerate();
        areas.map(move |(area, own)| (group, area, own))
    });
    let nearest = areas.min_by(|one, other| level(one.2).total_cmp(&level(other.2)));
    let Some((group, area, _)) = nearest else {
        return false;
    };
    let name = map.value.spawn_groups[group].bots[0].clone();
    let kinds = &mut scenario.bots.value.kinds;
    let Some(kind) = kinds.iter_mut().find(|kind| kind.name == name) else {
        return false;
    };
    let Some(bot) = kind
        .profile
        .as_mut()
        .filter(|bot| !bot.value.patterns.is_empty())
    else {
        return false;
    };
    bot.value.patterns = Vec::new();
    bot.caveats.push(STILL);
    let new = format!("{name}{ALONE}");
    bot.value.character.name.push_str(ALONE);
    kind.name.clone_from(&new);
    let area = map.value.spawn_groups[group].areas.remove(area);
    let groups = &mut map.value.spawn_groups;
    match groups.iter_mut().find(|group| group.bots[0] == new) {
        Some(group) => group.areas.push(area),
        None => groups.push(SpawnGroup {
            bots: vec![new],
            areas: vec![area],
            path: None,
        }),
    }
    groups.retain(|group| !group.areas.is_empty());
    true
}
