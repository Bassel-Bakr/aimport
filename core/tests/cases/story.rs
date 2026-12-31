//! Plays a case, and writes down what happens in its run.

use crate::case::{Act, Case};
use crate::files::Files;
use contracts::run::{Hit, Later, Moment, Talk, Turn};
use contracts::scene::Show;
use contracts::trainer::{FileName, Trainer};
use simulation::session::finish;
use std::fmt::Write;
use std::future::ready;

/// How many pictures there are in a second.
pub const RATE: f64 = 60.0;

/// After how many pictures the places of everybody are written down again.
const EVERY: usize = 15;

/// The damage of a hit that kills.
const DEADLY: f64 = 1e9;

/// How many bots are written down.
const MOST: usize = 12;

/// What a run told, or why it cannot be played.
pub type Run = Result<Vec<Moment>, String>;

/// Returns what the player does until the end of a picture, after what the last moment has shown.
fn turn(acts: &[Act], picture: usize, last: Option<&Moment>) -> Turn {
    let now = (picture - 1) as f64 / RATE;
    let mut turn = Turn {
        until: (picture as f64 - 0.5) / RATE,
        ..Turn::default()
    };
    let half = 0.5 / RATE;
    let begins = |act: &&Act| (act.at - now).abs() < half;
    let lasts = |act: &&Act| act.at <= now + half && act.until.is_some_and(|end| now + half < end);
    for act in acts.iter().filter(|act| begins(act) || lasts(act)) {
        for (slot, damage) in [(act.kills, DEADLY), (act.scratches, 1.0)] {
            let bots = last.map(|moment| &moment.bots[..]).unwrap_or_default();
            let bot = slot.and_then(|slot| Some((slot, bots.get(slot)?.as_ref()?)));
            turn.hits.extend(bot.map(|(slot, bot)| Hit {
                slot,
                number: bot.number,
                damage,
                time: now,
            }));
        }
        turn.keys = [0, 1].map(|axis| turn.keys[axis] + act.keys[axis]);
        if let Some([yaw, pitch]) = act.looks {
            [turn.yaw, turn.pitch] = [yaw, pitch].map(f64::to_radians);
        }
        turn.jumps |= act.jumps;
        turn.crouches |= act.crouches;
        turn.fires |= act.fires;
        turn.reloads |= act.reloads;
        turn.blinks |= act.blinks;
        turn.skills |= act.skills;
    }
    let [ahead, right] = turn.keys;
    turn.held = Some([ahead > 0.0, ahead < 0.0, right < 0.0, right > 0.0]);
    turn
}

/// Tells whether a run is over at a moment.
pub fn is_over(moment: &Moment) -> bool {
    moment.ends.is_some_and(|end| end <= moment.time)
}

/// Plays files like a case says.
pub fn play(game: &dyn Trainer, files: &Files, case: &Case) -> Run {
    play_again(game, files, case, case.seed)
}

/// Plays files like a case says, but with other random numbers.
pub fn play_again(game: &dyn Trainer, files: &Files, case: &Case, seed: u64) -> Run {
    let pictures = (case.seconds * RATE).round() as usize;
    let mut all: Vec<Moment> = Vec::new();
    let mut picture = 0;
    let mut talk = |moments: Vec<Moment>| -> Later<'static, Option<Turn>> {
        let is_on = picture <= pictures && !moments.iter().any(is_over);
        all.extend(moments);
        picture += 1;
        let next = (is_on && picture <= pictures).then(|| turn(&case.player, picture, all.last()));
        Box::pin(ready(next))
    };
    let talk: &mut Talk = &mut talk;
    let find = |name: &FileName| files.parts.get(&name.to_string().to_lowercase()).cloned();
    let show = Show::Play { seed, talk };
    let scene = finish(game.play(&files.scenario, "File", &find, show));
    scene
        .expect("no turn has to wait")
        .map_err(|error| error.to_string())?;
    end_early(&mut all, case.seconds);
    Ok(all)
}

/// Marks the last moment as the end of a run that tells nothing more although it should have gone on. A game at half its speed has 30 moments in a second.
fn end_early(moments: &mut [Moment], seconds: f64) {
    let Some(last) = moments.last_mut() else {
        return;
    };
    if last.time + 3.0 / RATE < seconds {
        last.ends = Some(last.time);
    }
}

/// Writes down three numbers, to the last digit.
fn three([x, y, z]: [f32; 3]) -> String {
    format!("{x} {y} {z}")
}

/// Writes down what is new about the bots since the moment before.
fn bots(story: &mut String, picture: usize, moment: &Moment, before: Option<&Moment>) {
    for (slot, bot) in moment.bots.iter().enumerate().take(MOST) {
        let old = before.and_then(|it| it.bots.get(slot)?.as_ref());
        let line = match (old, bot) {
            (Some(old), Some(bot)) if old.number == bot.number => {
                let is_due = picture.is_multiple_of(EVERY) || old.health != bot.health;
                is_due.then(|| format!("at {}, health {}", three(bot.place), bot.health))
            }
            (_, Some(bot)) => Some(format!(
                "life {} of kind {} begins at {}, health {}, size {} {}",
                bot.number,
                bot.kind,
                three(bot.place),
                bot.health,
                bot.size[0],
                bot.size[1]
            )),
            (Some(_), None) => Some("is gone".to_owned()),
            (None, None) => None,
        };
        if let Some(line) = line {
            writeln!(story, "picture {picture}: bot {slot} {line}").expect("it is text");
        }
    }
}

/// Writes down what is new about the player since the moment before.
fn player(story: &mut String, picture: usize, moment: &Moment, before: Option<&Moment>) {
    let mut line = |text: String| {
        writeln!(story, "picture {picture}: {text}").expect("it is text");
    };
    let is_same = |same: fn(&Moment, &Moment) -> bool| before.is_some_and(|it| same(it, moment));
    if picture.is_multiple_of(EVERY) || !is_same(|old, new| old.deaths == new.deaths) {
        let eyes = moment.eyes.map_or("nowhere".to_owned(), three);
        line(format!(
            "the eyes of the player are at {eyes}, health {}, deaths {}",
            moment.health, moment.deaths
        ));
    }
    if !is_same(|old, new| old.score == new.score) {
        let points = moment.score.map_or("none".to_owned(), |it| it.to_string());
        line(format!("the points are {points}"));
    }
    if !is_same(|old, new| old.ammo == new.ammo) {
        line(format!("the bullets are {:?}", moment.ammo));
    }
    for (whose, shots) in [("a bot", &moment.shots), ("the player", &moment.volleys)] {
        if !shots.is_empty() {
            line(format!("{whose} shoots {} times", shots.len()));
        }
    }
    if !is_same(|old, new| old.balls.len() == new.balls.len()) && before.is_some() {
        line(format!("{} balls of the player fly", moment.balls.len()));
    }
    if !moment.blocks.is_empty() {
        line(format!("{} blocks have changed", moment.blocks.len()));
    }
}

/// Writes down what happens in a run.
pub fn tell(run: &Run) -> String {
    let mut story = String::new();
    let moments = match run {
        Ok(moments) => moments,
        Err(error) => return format!("it cannot be played: {error}\n"),
    };
    for (picture, moment) in moments.iter().enumerate() {
        let before = picture.checked_sub(1).map(|last| &moments[last]);
        bots(&mut story, picture, moment, before);
        player(&mut story, picture, moment, before);
    }
    if let Some(last) = moments.last().filter(|it| is_over(it)) {
        let text = format!("picture {}: the run is over\n", moments.len() - 1);
        story.push_str(&text);
        story.push_str(&format!("the last moment is {}\n", last.time));
    }
    story
}
