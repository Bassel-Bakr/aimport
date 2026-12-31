//! Recorded movement of bots with a list for each direction of the player, step by step as in the game (`UpdateMovementTDS` in
//! `AB_M_BOT`).

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

use contracts::scenario::profiles::Step;
use logic::beats::{Delay, Since};
use physics::heights::dice::Dice;

/// All steps of a list in their order. One whose action has no direction that the game knows ends the recording.
pub type List = Box<[Option<Step>]>;

/// What a person recorded.
#[derive(Debug, Clone, PartialEq)]
pub struct Takes {
    /// The list that does not depend on the player.
    pub usual: List,
    /// Those for the directions of the player, if there are some: right, left, ahead, back, right and ahead, left and ahead, right and
    /// back, left and back.
    pub led: Option<[List; 8]>,
    /// How many steps follow each other from a drawn place.
    pub run: usize,
}

/// How many lists a recording can have: the usual one, and one for each direction of the player.
pub(super) const LISTS: usize = 9;

/// Where a bot is in its recording. Each of its lists has a delay of its own, which waits only once at a time (`Delay`, 0x1431c4600 in the program of
/// Aimbeast). So a new pattern, which draws another place at once, does not end the delay that already runs.
#[derive(Debug, Clone, Copy)]
pub struct Take {
    /// The number of the step now (`Current Array Index`).
    index: usize,
    /// The number of the last step until it draws another place (`Current Chunk End Index`).
    end: usize,
    /// The delay of each list.
    delays: [Delay; LISTS],
}

impl Default for Take {
    fn default() -> Self {
        Self {
            index: 0,
            end: 0,
            delays: [Delay::default(); LISTS],
        }
    }
}

impl Take {
    /// Draws a place in its recording and begins the step there, with the keys that the player holds: ahead, back, left and right. Without a list for
    /// them it does nothing (`UpdateMovementTDS`, 79599 in `AB_M_BOT`).
    pub fn draw(&mut self, takes: &Takes, player: [bool; 4], dice: &mut Dice) -> Option<Step> {
        let list = match takes.led {
            Some(_) => 1 + place(player)?,
            None => 0,
        };
        let places = takes.list(list).len().saturating_sub(takes.run).max(1);
        self.index = dice.pick(places);
        self.end = self.index + takes.run - 1;
        self.begin(takes, list)
    }

    /// Begins the step at its place in a list. One whose action the game does not know ends that list.
    fn begin(&mut self, takes: &Takes, list: usize) -> Option<Step> {
        let step = takes.list(list).get(self.index).copied().flatten()?;
        self.delays[list].begin(step.time);
        Some(step)
    }

    /// Lets a frame pass for its delays, and tells which of them are over.
    pub(super) fn count_down(&mut self, frame: f64) -> [bool; LISTS] {
        self.delays.each_mut().map(|delay| delay.pass(frame))
    }

    /// Forgets some of its delays, as if they had never begun.
    pub(super) fn halt(&mut self, which: [bool; LISTS]) {
        self.delays
            .iter_mut()
            .zip(which)
            .filter(|it| it.1)
            .for_each(|(delay, _)| *delay = Delay::default());
    }

    /// Tells which of its delays wait, and since when.
    pub(super) fn delayed(&self) -> [Since; LISTS] {
        self.delays.map(|delay| delay.since())
    }

    /// Tells whether one of them waits.
    pub(super) fn is_waiting(&self) -> bool {
        self.delayed().iter().any(Option::is_some)
    }

    /// Goes on in a list whose delay is over, and returns the next step if there is one.
    pub fn go_on(
        &mut self,
        list: usize,
        takes: &Takes,
        player: [bool; 4],
        dice: &mut Dice,
    ) -> Option<Step> {
        if self.index == self.end {
            return self.draw(takes, player, dice);
        }
        self.index += 1;
        self.begin(takes, list)
    }
}

impl Takes {
    /// Returns one of its lists: the usual one, and then those for the directions of the player.
    fn list(&self, list: usize) -> &List {
        let led = self.led.as_ref().zip(list.checked_sub(1));
        led.map_or(&self.usual, |(led, place)| &led[place])
    }
}

/// Returns the place of the list for the keys ahead, back, left and right that the player holds. The player stands without a key or
/// if both keys of an axis are held and those of the other one alike, and otherwise the right one and the one ahead win (`CheckIfIdle` in
/// `AB_C_Trainer`).
fn place([ahead, back, left, right]: [bool; 4]) -> Option<usize> {
    if ahead == back && left == right {
        return None;
    }
    let across = if ahead { 0 } else { 2 };
    Some(match (right, left, ahead || back) {
        (true, _, true) => 4 + across,
        (true, _, false) => 0,
        (_, true, true) => 5 + across,
        (_, true, false) => 1,
        _ => 2 + across / 2,
    })
}
