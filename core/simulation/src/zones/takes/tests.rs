//! Tests for recorded movement with a list for each direction of the player.

use super::*;
use contracts::scenario::profiles::Half;

/// The keys of a player who goes to the right.
const RIGHT: Option<[bool; 4]> = Some([false, false, false, true]);

/// The place of the list for that.
const RIGHT_LIST: usize = 1;

/// Returns a list with so many steps of a second that all lead to one side, or nowhere.
fn list(count: usize, sideways: Option<Half>) -> List {
    let step = Step {
        sideways,
        forward: None,
        time: 1.0,
    };
    List {
        steps: vec![Some(step); count].into(),
        times: count,
    }
}

/// Returns a recording whose usual list leads nowhere and whose list for the right leads there with so many steps, of which the player may choose one.
fn takes(right: usize, is_led: bool) -> Takes {
    let mut lists: [List; LISTS] = Default::default();
    lists[0] = list(10, None);
    lists[RIGHT_LIST] = list(right, Some(Half::Back));
    Takes {
        lists,
        is_led,
        run: 6,
    }
}

/// A step goes on in its own list of a new recording. Without anything in that, the recording ends, and it does not go on in the usual list (`AB_M_BOT` 20578 to 21258).
#[test]
fn steps_go_on_in_their_own_list() {
    let next = |right| {
        let mut dice = Dice(1);
        let mut take = Take::default();
        let first = take.draw(&takes(10, true), RIGHT, &mut dice);
        assert_eq!(first.and_then(|step| step.sideways), Some(Half::Back));
        take.go_on(RIGHT_LIST, &takes(right, false), RIGHT, &mut dice)
    };
    assert_eq!(next(0), None);
    let step = next(10).expect("its own list still has steps");
    assert_eq!(step.sideways, Some(Half::Back));
}

/// While the player is gone, a bot takes the usual list. A player who stands still has none (`AB_M_BOT` 79690 and 80426).
#[test]
fn bots_without_a_player_take_the_usual_list() {
    let draw = |player| Take::default().draw(&takes(10, true), player, &mut Dice(1));
    let step = draw(None).expect("there is a usual list");
    assert_eq!(step.sideways, None);
    assert_eq!(draw(Some([false; 4])), None);
}
