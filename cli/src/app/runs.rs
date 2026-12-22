//! Runs a scenario that somebody plays in the page. A thread of its own holds it between two requests.

use std::sync::Mutex;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread;

use aimport_core::session::{Moment, Talk, Turn};
use serde::Serialize;

use super::server::Request;

/// What the page hears if its run is not there any more.
const OVER: &str = "this run is over";

/// The run that somebody plays. There is only one at a time.
#[derive(Default)]
pub struct Runs(Mutex<Current>);

/// The last run that began.
#[derive(Default)]
struct Current {
    /// Its number.
    number: u64,
    /// The way to it, if it is not over.
    line: Option<Line>,
}

/// The way to a run.
struct Line {
    /// Takes what the player does.
    turns: Sender<Turn>,
    /// Gives what happened, or what went wrong.
    answers: Receiver<Result<Vec<Moment>, String>>,
}

/// The begin of a run.
#[derive(Serialize)]
pub struct Start {
    /// Its number.
    number: u64,
    /// Where everything is at first.
    moments: Vec<Moment>,
}

impl Runs {
    /// Begins a run, which ends the one before it. The player of it gets something to talk with.
    pub fn start(
        &self,
        play: impl FnOnce(&mut Talk) -> Result<(), String> + Send + 'static,
    ) -> Result<Start, String> {
        let (turns, next) = channel();
        let (answer, answers) = channel();
        thread::spawn(move || {
            let mut talk = |moments| {
                answer.send(Ok(moments)).ok()?;
                next.recv().ok()
            };
            if let Err(message) = play(&mut talk) {
                _ = answer.send(Err(message));
            }
        });
        let moments = answers.recv().map_err(|_| OVER)??;
        let mut current = self.0.lock().map_err(|_| OVER)?;
        current.number += 1;
        current.line = Some(Line { turns, answers });
        Ok(Start {
            number: current.number,
            moments,
        })
    }

    /// Plays the next turn of the run with a number.
    pub fn turn(&self, request: &Request) -> Result<Vec<Moment>, String> {
        let turn = serde_json::from_slice(&request.content);
        let turn: Turn = turn.map_err(|error| error.to_string())?;
        let current = self.0.lock().map_err(|_| OVER)?;
        let is_last = request.number("run") == Some(current.number as f64);
        let line = current.line.as_ref().filter(|_| is_last).ok_or(OVER)?;
        line.turns.send(turn).map_err(|_| OVER)?;
        line.answers.recv().map_err(|_| OVER)?
    }
}
