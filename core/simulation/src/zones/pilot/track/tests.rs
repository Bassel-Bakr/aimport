//! Tests of the order in which recordings use the keys of a character and switch their own step, against the code of the game.

use super::*;

/// Returns all that a deck has done with the keys and with its step since the last time.
fn holds(deck: &mut Deck) -> Vec<Hold> {
    std::iter::from_fn(|| deck.next_hold()).collect()
}

/// Returns a recording with a number of moments that uses the weapons of its character.
fn track(count: usize) -> Arc<Track> {
    Arc::new(Track {
        frames: vec![Frame::default(); count],
        plan: Plan {
            fights: true,
            ..Plan::default()
        },
    })
}

/// A recording lets go of the trigger and the sights first, and only then its step goes on (0x141048a40 and 0x141048c90).
#[test]
fn recordings_let_go_before_their_step_begins() {
    let mut deck = Deck::default();
    deck.play(track(1), false, 0.0);
    let releases = [Grip::Attack, Grip::Sights].map(Hold::Release);
    assert_eq!(holds(&mut deck), [&releases[..], &[Hold::Begin]].concat());
}

/// One that somebody stops gives the keys back first, and only then its step goes off (0x141049250).
#[test]
fn recordings_give_the_keys_back_before_their_step_ends() {
    let mut deck = Deck::default();
    deck.play(track(1), false, 0.0);
    holds(&mut deck);
    deck.end();
    deck.turn_off();
    assert_eq!(holds(&mut deck), [Hold::Return, Hold::Stop]);
}

/// One that ends by itself keeps its step (0x141049590 and 0x141049300), and an empty one never gets any (0x141048c90).
#[test]
fn recordings_that_end_keep_their_step() {
    let mut deck = Deck::default();
    deck.play(track(1), false, 0.0);
    holds(&mut deck);
    assert!(deck.step(1.0, 0.0, Point::default(), false).is_over);
    assert_eq!(holds(&mut deck), [Hold::Return]);
    deck.play(track(0), false, 0.0);
    assert_eq!(holds(&mut deck), []);
}
