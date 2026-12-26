//! Checks the pieces of recorded movement.

use super::*;
use contracts::scenario::Sourced;
use contracts::scenario::profiles::Swing;
use physics::heights::pushed::samples::sphere;

/// Returns a recording whose steps go to the left and to the right in turns, and last 1 s, 2 s, 3 s and so on.
fn recording(count: usize) -> Recording {
    let halves = [Half::There, Half::Back].into_iter().cycle();
    let steps = halves.zip(1..=count).map(|(half, time)| Step {
        sideways: Some(half),
        forward: None,
        time: time as f64,
    });
    Recording {
        steps: steps.collect(),
        run: 2,
    }
}

/// Returns a bot with such recordings, of which each lasts for some time and has a weight.
fn bot(counts: &[usize], time: f64, weights: &[f64]) -> Bot {
    let patterns = counts.iter().zip(weights).map(|(count, weight)| Pattern {
        weight: *weight,
        recording: Some(recording(*count)),
        ..Pattern::default()
    });
    Bot {
        patterns: patterns.map(Sourced::unsourced).collect(),
        pattern_time: Range::new(time, time),
        ..sphere()
    }
}

/// Returns the pieces of a bot that has some.
fn pieces(bot: &Bot) -> Vec<Vec<Piece>> {
    cut(bot).expect("the bot can repeat its recordings")
}

/// Returns the lengths of the steps of a piece.
fn times(piece: &Piece) -> Vec<f64> {
    piece.steps.iter().map(|step| step.time).collect()
}

/// A single recording has a piece for each place, with the steps from there.
#[test]
fn each_place_becomes_a_piece() {
    let found = pieces(&bot(&[4], 0.0, &[1.0]));
    let mut found: Vec<_> = found[0].iter().map(times).collect();
    found.sort_by(|one, other| one[0].total_cmp(&other[0]));
    assert_eq!(found, [[1.0, 2.0], [2.0, 3.0], [3.0, 4.0]]);
}

/// With several recordings, a piece lasts until the bot changes to another one, and the pieces of a recording
/// have its weight together.
#[test]
fn pieces_end_with_a_change() {
    let found = pieces(&bot(&[4, 3], 2.5, &[3.0, 1.0]));
    assert_eq!(found.len(), 2);
    for (pieces, weight) in found.iter().zip([3.0, 1.0]) {
        let weights: f64 = pieces.iter().map(|piece| piece.weight).sum();
        assert!((weights - weight).abs() < 1e-9, "{pieces:?}");
        for piece in pieces {
            assert!((piece.time() - 2.5).abs() < 1e-9, "{piece:?}");
        }
    }
}

/// Recordings in their order become pieces with all of them, which start in the first one.
#[test]
fn pieces_have_a_whole_round() {
    let bot = Bot {
        patterns_in_order: true,
        ..bot(&[4, 3], 1.0, &[1.0, 1.0])
    };
    let found = pieces(&bot);
    assert_eq!(found.len(), 1);
    assert!(found[0].len() >= 3);
    for piece in &found[0] {
        assert!((piece.time() - 2.0).abs() < 1e-9, "{piece:?}");
    }
}

/// A flying bot goes on for a while, because it turns around at each new piece.
#[test]
fn pieces_of_flying_bots_are_long() {
    let mut bot = bot(&[6], 0.0, &[1.0]);
    let time = Range::new(1.0, 3.0);
    bot.patterns[0].value.upward = Some(Swing {
        there: time,
        back: time,
        pause: Range::default(),
    });
    for piece in &pieces(&bot)[0] {
        assert!(piece.time() >= 20.0, "{piece:?}");
        assert_eq!(piece.steps.len() % 2, 0, "{piece:?}");
    }
}

/// Long pieces share the places among them, so each place is used, and none much more often than another one.
#[test]
fn places_are_used_equally_often() {
    let mut bot = bot(&[40], 0.0, &[1.0]);
    let time = Range::new(10.0, 10.0);
    bot.patterns[0].value.upward = Some(Swing {
        there: time,
        back: time,
        pause: Range::default(),
    });
    let mut counts = [0; 39];
    for piece in &pieces(&bot)[0] {
        for steps in piece.steps.chunks(2) {
            counts[steps[0].time as usize - 1] += 1;
        }
    }
    assert!(
        counts.iter().all(|count| [1, 2].contains(count)),
        "{counts:?}"
    );
}

/// The same bot always gets the same pieces.
#[test]
fn pieces_do_not_change() {
    let bot = bot(&[9, 7], 12.5, &[2.0, 1.0]);
    assert_eq!(cut(&bot), cut(&bot));
}

/// A bot that keeps a distance, or that also has another pattern, has no pieces.
#[test]
fn some_bots_have_no_pieces() {
    let mut keeping = bot(&[4], 0.0, &[1.0]);
    keeping.patterns[0].value.distance = Some(Range::new(100.0, 200.0));
    let mut mixed = bot(&[4, 4], 1.0, &[1.0, 1.0]);
    mixed.patterns[1].value.recording = None;
    let endless = bot(&[4, 4], 0.0, &[1.0, 1.0]);
    for bot in [keeping, mixed, endless, bot(&[], 0.0, &[])] {
        assert_eq!(cut(&bot), None);
    }
}

/// Steps with the same directions become one, and the last one goes on after the end.
#[test]
fn equal_steps_become_one() {
    let step = |sideways, forward, time| Step {
        sideways,
        forward,
        time,
    };
    let left = Some(Half::There);
    let steps = vec![
        step(left, None, 1.0),
        step(left, None, 0.5),
        step(None, Some(Half::Back), 2.0),
    ];
    let piece = Piece { weight: 1.0, steps };
    let found: Vec<_> = piece
        .recorded()
        .iter()
        .map(|step| [step.time, step.forward, step.right])
        .collect();
    assert_eq!(
        found,
        [[0.0, 0.0, -1.0], [1.5, -1.0, 0.0], [4.5, -1.0, 0.0]]
    );
}

/// A player uses each place of a recording once, and stays near the start. The last step of a file only tells where it
/// ends.
#[test]
fn players_stay_near_their_start() {
    let recording = Recording {
        steps: (0..200)
            .map(|index| Step {
                time: 0.3,
                ..recording(200).steps[index / 3]
            })
            .collect(),
        run: 5,
    };
    let steps = stay(&recording);
    assert_eq!(steps.len(), 196 * 5);
    assert_eq!(steps, stay(&recording));
    let mut place = [0.0; 2];
    for part in steps.chunks(5) {
        place = end(part, place);
        assert!(place[1].abs() < 3.0, "{place:?}");
    }
    let file = recorded(&steps, 0.0);
    let last = file.last().map(|step| f64::from(step.time));
    assert!(
        last.is_some_and(|time| (time - 294.0).abs() < 0.01),
        "{last:?}"
    );
}
