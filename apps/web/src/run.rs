//! Runs a scenario that somebody plays in the page. It waits between two questions of the page.

use std::cell::RefCell;
use std::future::poll_fn;
use std::rc::Rc;
use std::task::{Context, Poll, Waker};

use crate::shelf::Shelf;
use contracts::choices::Choices;
use contracts::run::{Later, Moment, Turn};
use desk::Choice;

/// What the page hears if its run is not there any more.
const OVER: &str = "this run is over";

/// What a run and the page leave for each other.
#[derive(Default)]
struct Shared {
    /// What happened.
    moments: Vec<Moment>,
    /// What the player does next.
    turn: Option<Turn>,
}

/// A run that somebody plays.
pub struct Run {
    /// The rest of it, unless it is over.
    rest: Option<Later<'static, Result<(), String>>>,
    /// What it and the page leave for each other.
    shared: Rc<RefCell<Shared>>,
}

impl Run {
    /// Begins a run of the scenario that has a number, and returns where everything is at first.
    pub fn start(
        shelf: Shelf,
        id: Option<f64>,
        choices: Choices,
        choice: Choice,
    ) -> Result<(Self, Vec<Moment>), String> {
        let shared = Rc::default();
        let mut run = Self {
            rest: Some(Box::pin(play(
                shelf,
                id,
                choices,
                choice,
                Rc::clone(&shared),
            ))),
            shared,
        };
        let moments = run.go_on()?;
        Ok((run, moments))
    }

    /// Begins it again, and returns where everything is at first. There is nothing if its game keeps nothing of it for the next one.
    pub fn again(&mut self) -> Option<Vec<Moment>> {
        let turn = Turn {
            restarts: true,
            ..Turn::default()
        };
        self.turn(turn).ok()
    }

    /// Plays a turn, and returns what happened.
    pub fn turn(&mut self, turn: Turn) -> Result<Vec<Moment>, String> {
        self.shared.borrow_mut().turn = Some(turn);
        self.go_on()
    }

    /// Goes on until the run waits for the player again.
    fn go_on(&mut self) -> Result<Vec<Moment>, String> {
        let rest = self.rest.as_mut().ok_or(OVER)?;
        let mut context = Context::from_waker(Waker::noop());
        if let Poll::Ready(end) = rest.as_mut().poll(&mut context) {
            self.rest = None;
            end?;
            return Err(OVER.to_owned());
        }
        Ok(std::mem::take(&mut self.shared.borrow_mut().moments))
    }
}

/// Plays a version of a scenario, and waits for the page before each turn.
async fn play(
    shelf: Shelf,
    id: Option<f64>,
    choices: Choices,
    choice: Choice,
    shared: Rc<RefCell<Shared>>,
) -> Result<(), String> {
    let mut talk = move |moments| -> Later<'static, _> {
        shared.borrow_mut().moments = moments;
        let shared = Rc::clone(&shared);
        Box::pin(poll_fn(move |_| {
            let turn = shared.borrow_mut().turn.take();
            turn.map_or(Poll::Pending, |turn| Poll::Ready(Some(turn)))
        }))
    };
    let find = |wanted: &_| shelf.find_for_run(wanted);
    let installed = |_, wanted: &_| shelf.find_for_run(wanted);
    let old = shelf.old(id, choices, &find, &installed)?;
    old.play(choice, &mut talk).await
}
