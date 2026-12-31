//! What somebody can say about a run before it is played.

use crate::story::{RATE, Run, is_over};
use contracts::run::Moment;
use serde::Deserialize;

/// Three numbers, of which only those count that are there.
type Three = [Option<f64>; 3];

/// Something that has to come out. All moments are in seconds.
#[derive(Debug, Deserialize)]
#[serde(untagged, deny_unknown_fields)]
pub enum Claim {
    /// The lives of a bot begin in these pictures.
    Lives {
        /// The pictures.
        lives: Vec<usize>,
        /// The place of the bot in the list.
        bot: usize,
    },
    /// So many bots are there.
    There {
        /// How many.
        there: usize,
        /// When.
        at: f64,
    },
    /// A bot is at a place.
    Place {
        /// The middle of the bot.
        place: Three,
        /// The place of the bot in the list.
        bot: usize,
        /// When.
        at: f64,
        /// How far it may be away along each axis.
        within: f64,
    },
    /// A bot goes some way.
    Way {
        /// How far along each axis.
        way: Three,
        /// The place of the bot in the list.
        bot: usize,
        /// Since when.
        from: f64,
        /// Until when.
        to: f64,
        /// How much more or less it may be along each axis.
        within: f64,
    },
    /// The eyes of the player go some way.
    Walk {
        /// How far along each axis.
        walks: Three,
        /// Since when.
        from: f64,
        /// Until when.
        to: f64,
        /// How much more or less it may be along each axis.
        within: f64,
    },
    /// The middle of a bot gets this high, and no higher.
    Peak {
        /// How high.
        peak: f64,
        /// The place of the bot in the list.
        bot: usize,
        /// How far that may be off.
        within: f64,
    },
    /// The bots are at these places, whichever of them is where.
    Spots {
        /// The places from above, along the x and the y axis.
        spots: Vec<[f64; 2]>,
        /// When.
        at: f64,
    },
    /// The lives of a bot are of these kinds, one after the other.
    Kinds {
        /// The numbers of the kinds.
        kinds: Vec<usize>,
        /// The place of the bot in the list.
        bot: usize,
    },
    /// A bot has so much health left.
    Health {
        /// How much.
        health: f32,
        /// The place of the bot in the list.
        bot: usize,
        /// When.
        at: f64,
    },
    /// The run is over in one of these pictures, if the game asks a clock for that which does not count its frames.
    Over {
        /// The first and the last of them.
        over: [usize; 2],
    },
    /// The run is over in this picture.
    Ends {
        /// The picture.
        ends: usize,
    },
    /// The run goes on until the last picture.
    GoesOn {
        /// Whether that is so.
        goes_on: bool,
    },
    /// The player has so many points.
    Points {
        /// How many.
        points: f64,
        /// When.
        at: f64,
        /// How many more or fewer there may be, if a clock decides about a part of them.
        #[serde(default)]
        within: f64,
    },
    /// The player has died so many times.
    Deaths {
        /// How many.
        deaths: u32,
        /// When.
        at: f64,
    },
    /// So many shots have come until the end.
    Shots {
        /// How many of the bots.
        shots: usize,
    },
    /// So many bullets of the player have been shot until the end.
    Fired {
        /// How many.
        fired: usize,
    },
    /// The game does not load such a file.
    Fails {
        /// Whether that is so.
        fails: bool,
    },
}

/// Returns the moment at a time, or the last one.
fn moment(moments: &[Moment], at: f64) -> Result<&Moment, String> {
    let mut later = moments.iter().filter(|it| it.time > at - 0.5 / RATE);
    let found = later.next().or(moments.last());
    found.ok_or("nothing is told".to_owned())
}

/// Returns where a bot is.
fn place(moments: &[Moment], bot: usize, at: f64) -> Result<[f32; 3], String> {
    let bots = &moment(moments, at)?.bots;
    let bot_there = bots.get(bot).and_then(Option::as_ref);
    let bot_there = bot_there.ok_or(format!("bot {bot} is not there at {at} s"))?;
    Ok(bot_there.place)
}

/// Compares three numbers with those that should come out.
fn near(what: &str, wanted: &Three, found: [f64; 3], within: f64) -> Result<(), String> {
    let mut pairs = wanted.iter().zip(found);
    let is_near = |(wanted, found): (&Option<f64>, f64)| {
        wanted.is_none_or(|wanted| (wanted - found).abs() <= within)
    };
    if pairs.all(is_near) {
        return Ok(());
    }
    Err(format!("{what} should be {wanted:?} and is {found:?}"))
}

/// Compares two numbers of a kind.
fn same<T: PartialEq + std::fmt::Debug>(what: &str, wanted: &T, found: &T) -> Result<(), String> {
    if wanted == found {
        return Ok(());
    }
    Err(format!("{what} should be {wanted:?} and is {found:?}"))
}

/// Returns the pictures in which the lives of a bot begin.
fn lives(moments: &[Moment], bot: usize) -> Vec<usize> {
    let number = |moment: &Moment| Some(moment.bots.get(bot)?.as_ref()?.number);
    let mut last = None;
    let begins = moments.iter().enumerate().filter(|(_, moment)| {
        let now = number(moment);
        let is_new = now.is_some() && now != last;
        last = now;
        is_new
    });
    begins.map(|(picture, _)| picture).collect()
}

/// Checks something about a run.
fn check(claim: &Claim, moments: &[Moment]) -> Result<(), String> {
    match claim {
        Claim::Lives { lives: all, bot } => {
            let what = format!("the pictures in which lives of bot {bot} begin");
            same(&what, all, &lives(moments, *bot))
        }
        Claim::There { there, at } => {
            let found = moment(moments, *at)?.bots.iter().flatten().count();
            same(&format!("the number of bots at {at} s"), there, &found)
        }
        Claim::Place {
            place: wanted,
            bot,
            at,
            within,
        } => {
            let found = place(moments, *bot, *at)?.map(f64::from);
            near(
                &format!("the place of bot {bot} at {at} s"),
                wanted,
                found,
                *within,
            )
        }
        Claim::Way {
            way,
            bot,
            from,
            to,
            within,
        } => {
            let [old, new] = [place(moments, *bot, *from)?, place(moments, *bot, *to)?];
            let found = [0, 1, 2].map(|axis| f64::from(new[axis] - old[axis]));
            let what = format!("the way of bot {bot} from {from} s to {to} s");
            near(&what, way, found, *within)
        }
        Claim::Walk {
            walks,
            from,
            to,
            within,
        } => {
            let eyes = |at| {
                moment(moments, at)?
                    .eyes
                    .ok_or("the player is not there".to_owned())
            };
            let [old, new] = [eyes(*from)?, eyes(*to)?];
            let found = [0, 1, 2].map(|axis| f64::from(new[axis] - old[axis]));
            let what = format!("the way of the player from {from} s to {to} s");
            near(&what, walks, found, *within)
        }
        Claim::Peak { peak, bot, within } => {
            let places = moments.iter().filter_map(|it| it.bots.get(*bot)?.as_ref());
            let heights = places.map(|it| f64::from(it.place[2]));
            let found = heights.fold(f64::NEG_INFINITY, f64::max);
            let text = format!("bot {bot} should get {peak} high and gets {found}");
            ((found - peak).abs() <= *within).then_some(()).ok_or(text)
        }
        Claim::Spots { spots, at } => {
            let bots = moment(moments, *at)?.bots.iter().flatten();
            let found = bots.map(|bot| [0, 1].map(|axis| f64::from(bot.place[axis])));
            let sorted = |mut all: Vec<[f64; 2]>| {
                all.sort_by(|one, other| one.partial_cmp(other).expect("they are numbers"));
                all
            };
            let what = format!("the places of all bots at {at} s");
            same(&what, &sorted(spots.clone()), &sorted(found.collect()))
        }
        Claim::Kinds { kinds, bot } => {
            let begins = lives(moments, *bot).into_iter();
            let kind = |picture: usize| Some(moments[picture].bots.get(*bot)?.as_ref()?.kind);
            let found = begins.filter_map(kind).collect();
            same(
                &format!("the kinds of the lives of bot {bot}"),
                kinds,
                &found,
            )
        }
        Claim::Health { health, bot, at } => {
            let bots = &moment(moments, *at)?.bots;
            let found = bots.get(*bot).and_then(|it| Some(it.as_ref()?.health));
            same(
                &format!("the health of bot {bot} at {at} s"),
                &Some(*health),
                &found,
            )
        }
        Claim::Over {
            over: [first, last],
        } => {
            let end = moments.iter().position(is_over);
            let is_right = end.is_some_and(|end| (*first..=*last).contains(&end));
            let text =
                format!("the run should end in the pictures {first} to {last} and does in {end:?}");
            is_right.then_some(()).ok_or(text)
        }
        Claim::Ends { ends } => {
            let end = moments.iter().position(is_over);
            same("the picture in which the run ends", &Some(*ends), &end)
        }
        Claim::GoesOn { goes_on } => same(
            "whether the run goes on",
            goes_on,
            &!moments.iter().any(is_over),
        ),
        Claim::Points { points, at, within } => {
            let found = moment(moments, *at)?.score;
            let is_right = found.is_some_and(|found| (found - points).abs() <= *within);
            let text = format!("the points at {at} s should be {points} and are {found:?}");
            is_right.then_some(()).ok_or(text)
        }
        Claim::Deaths { deaths, at } => {
            let found = moment(moments, *at)?.deaths;
            same(&format!("the deaths at {at} s"), deaths, &found)
        }
        Claim::Shots { shots } => {
            let found = moments.iter().map(|moment| moment.shots.len()).sum();
            same("the number of shots of the bots", shots, &found)
        }
        Claim::Fired { fired } => {
            let found = moments.iter().map(|moment| moment.volleys.len()).sum();
            same("the number of bullets of the player", fired, &found)
        }
        Claim::Fails { fails } => same("whether the file is refused", fails, &false),
    }
}

/// Returns everything that does not come out as it should.
pub fn broken(claims: &[Claim], run: &Run) -> Vec<String> {
    let result = |claim: &Claim| match run {
        Ok(moments) => check(claim, moments).err(),
        Err(_) if matches!(claim, Claim::Fails { fails: true }) => None,
        Err(error) => Some(format!("it cannot be played: {error}")),
    };
    claims.iter().filter_map(result).collect()
}
