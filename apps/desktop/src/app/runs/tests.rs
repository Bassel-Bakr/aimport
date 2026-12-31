//! Tests for runs that somebody begins again.

use super::*;
use simulation::session::finish;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

/// Returns a moment at some time.
fn moment(time: f64) -> Moment {
    Moment {
        time,
        blocks: Vec::new(),
        eyes: None,
        ends: None,
        ahead: None,
        deaths: 0,
        health: 1.0,
        arm: 0,
        score: None,
        shots: Vec::new(),
        bots: Vec::new(),
        view: None,
        volleys: Vec::new(),
        strikes: Vec::new(),
        counted: [0; 2],
        sums: None,
        ammo: None,
        balls: Vec::new(),
    }
}

/// Begins a run whose game keeps something or not, and counts how many first runs there were. The time of each moment says how many turns the game has heard.
fn start(runs: &Runs, wish: &str, keeps: bool, firsts: &Arc<AtomicUsize>) -> Start {
    let firsts = Arc::clone(firsts);
    let play = move |talk: &mut Talk| {
        firsts.fetch_add(1, Ordering::SeqCst);
        let mut turns = 0.0;
        while let Some(Some(turn)) = finish(talk(vec![moment(turns)])) {
            if turn.restarts && !keeps {
                break;
            }
            turns += 1.0;
        }
        Ok(())
    };
    let request = Request::for_page(&format!("/api/start?{wish}"), b"");
    runs.start(&request, play).expect("it begins")
}

/// The same run begins again in its game. Another one is a first run, and so is one after the page has loaded a scenario.
#[test]
fn the_same_run_begins_again() {
    let (runs, firsts) = (Runs::default(), Arc::default());
    let begin = |wish| {
        let begun = start(&runs, wish, true, &firsts);
        (
            begun.number,
            begun.moments[0].time,
            firsts.load(Ordering::SeqCst),
        )
    };
    assert_eq!(begin("id=0&side=0"), (1, 0.0, 1));
    assert_eq!(begin("id=0&side=0"), (2, 1.0, 1));
    assert_eq!(begin("id=0&side=1"), (3, 0.0, 2));
    assert_eq!(begin("id=0&side=0"), (4, 0.0, 3));
    runs.forget();
    assert_eq!(begin("id=0&side=0"), (5, 0.0, 4));
}

/// If a game keeps nothing, each run is a first one.
#[test]
fn games_that_keep_nothing_begin_like_the_first_time() {
    let (runs, firsts) = (Runs::default(), Arc::default());
    for number in 1..4 {
        let begun = start(&runs, "id=0&side=0", false, &firsts);
        assert_eq!((begun.number, begun.moments[0].time), (number, 0.0));
        assert_eq!(firsts.load(Ordering::SeqCst), number as usize);
    }
}
