//! The level speed of a bot that moves up and down, which counts for the limit of its whole speed (docs/porting-followup.md, C-103).

#[cfg(test)]
mod tests;

use super::dice::Dice;
use super::pushed::{Braked, Lift};
use crate::drag::reined;
use crate::obstacles::Outline;
use crate::walking::{Body, Own, Stance, Walls, facing, renew};
use contracts::scenario::profiles::{Drag, Movement, Pattern};
use geometry::maths::Maths;
use geometry::space::Rotation;

/// How a bot moves on the level while something limits its whole speed.
#[derive(Debug)]
pub(super) struct Pace<'a> {
    /// What brakes it.
    drag: Drag,
    /// How it moves.
    movement: &'a Movement,
    /// Share of its acceleration that it has in the air while its jetpack is on.
    control: Option<f64>,
    /// Time since it appeared.
    now: f64,
    /// How many patterns it has taken since the first one.
    taken: usize,
    /// Its movement to the sides, and ahead and back.
    keys: [Own; 2],
    /// Its body, which nothing solid stops.
    body: Body,
}

impl<'a> Pace<'a> {
    /// Begins with the first pattern of a bot.
    pub(super) fn new(braked: Braked<'a>, pattern: Option<&Pattern>, dice: &mut Dice) -> Self {
        let first = pattern.map(|it| it.first).unwrap_or_default();
        let draws = pattern.map_or([None; 2], |it| it.draws);
        let mut sides = Own::new(pattern.and_then(|it| it.sideways), first.sideways, dice);
        let mut ahead = Own::new(pattern.and_then(|it| it.forward), first.forward, dice);
        sides.begin(draws[0], dice);
        ahead.begin(draws[1], dice);
        if let Some(time) = pattern.and_then(|it| it.detour) {
            sides.detour(time, dice);
        }
        let control = match braked.lift {
            Lift::Jetpack(jetpack) => Some(jetpack.air_control),
            Lift::Jumps { jetpack, .. } => jetpack.map(|jetpack| jetpack.air_control),
        };
        Self {
            drag: braked.drag,
            movement: braked.movement,
            control,
            now: 0.0,
            taken: 0,
            keys: [sides, ahead],
            body: Body::new([0.0; 2]),
        }
    }

    /// Goes on with the pattern that the bot has now, which it has taken after so many others.
    pub(super) fn follow(&mut self, (taken, pattern): (usize, Option<&Pattern>), dice: &mut Dice) {
        if self.taken == taken {
            return;
        }
        self.taken = taken;
        let draws = pattern.map_or([None; 2], |it| it.draws);
        let [sides, ahead] = &mut self.keys;
        sides.change(pattern.and_then(|it| it.sideways), draws[0]);
        ahead.change(pattern.and_then(|it| it.forward), draws[1]);
        let Some((pattern, renewal)) = pattern.and_then(|it| Some((it, it.renewal?))) else {
            return;
        };
        let [aside, along] = renewal.returns;
        renew(sides, pattern.first.sideways, aside, true, self.now, dice);
        renew(ahead, pattern.first.forward, along, false, self.now, dice);
    }

    /// Lets time pass while it looks in one direction and moves up with a speed, with its jetpack on or off, and stands or not. Returns the share of that speed that it keeps.
    pub(super) fn pass(
        &mut self,
        (time, up): (f64, f64),
        is_on: bool,
        stands: bool,
        dice: &mut Dice,
    ) -> f64 {
        self.now += time;
        self.keys
            .iter_mut()
            .for_each(|own| own.pass(self.now, dice));
        let [aside, along] = self.keys.map(|own| own.way(self.now));
        let stance = Stance {
            control: self.control.filter(|_| is_on),
            ..Stance::from(stands)
        };
        let view = facing(Rotation::default());
        self.body.frame = time;
        self.body
            .go(self.movement, [along, aside], view, stance, NOTHING);
        let [x, y] = self.body.speed;
        let share = reined(self.drag, x.hypotenuse(y).hypotenuse(up), time);
        self.body.speed = [x * share, y * share];
        share
    }
}

/// Nothing solid. No way is longer than the radius, so that nobody divides one into steps that could not miss a wall.
const NOTHING: Walls<&Outline> = Walls {
    near: &[],
    others: &[],
    radius: f64::INFINITY,
    reach: 0.0,
};
