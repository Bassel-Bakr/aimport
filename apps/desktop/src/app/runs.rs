//! Runs a scenario that somebody plays in the page. A thread of its own holds it between two requests.

use std::future::ready;
use std::sync::Mutex;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread;

use super::server::Request;
use contracts::run::{Later, Moment, Start, Talk, Turn};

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
    /// What the page asked for as it began, unless the page has loaded a scenario since then.
    wish: Option<Request>,
}

/// The way to a run.
struct Line {
    /// Takes what the player does.
    turns: Sender<Turn>,
    /// Gives what happened, or what went wrong.
    answers: Receiver<Result<Vec<Moment>, String>>,
}

impl Runs {
    /// Begins a run, which ends the one before it. The player of it gets something to talk with. If the page wants the same run once more, that one begins again, as long as its game keeps something of
    /// it for the next one.
    pub fn start(
        &self,
        request: &Request,
        play: impl FnOnce(&mut Talk) -> Result<(), String> + Send + 'static,
    ) -> Result<Start, String> {
        if let Some(start) = self.again(request) {
            return Ok(start);
        }
        let (turns, next) = channel();
        let (answer, answers) = channel();
        thread::spawn(move || {
            let mut talk = |moments| -> Later<_> {
                let sent = answer.send(Ok(moments)).ok();
                Box::pin(ready(sent.and_then(|()| next.recv().ok())))
            };
            if let Err(message) = play(&mut talk) {
                _ = answer.send(Err(message));
            }
        });
        let moments = answers.recv().map_err(|_| OVER)??;
        let mut current = self.0.lock().map_err(|_| OVER)?;
        current.number += 1;
        current.line = Some(Line { turns, answers });
        current.wish = Some(request.clone());
        Ok(Start {
            number: current.number,
            moments,
        })
    }

    /// Begins the last run again if the page wants the same one, and if there is still something of it.
    fn again(&self, request: &Request) -> Option<Start> {
        let mut current = self.0.lock().ok()?;
        let line = current.line.as_ref()?;
        if current.wish.as_ref() != Some(request) {
            return None;
        }
        let turn = Turn {
            restarts: true,
            ..Turn::default()
        };
        line.turns.send(turn).ok()?;
        let moments = line.answers.recv().ok()?.ok()?;
        current.number += 1;
        Some(Start {
            number: current.number,
            moments,
        })
    }

    /// Lets the next run be a first one, because the page has loaded a scenario.
    pub fn forget(&self) {
        if let Ok(mut current) = self.0.lock() {
            current.wish = None;
        }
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

#[cfg(test)]
mod tests;
