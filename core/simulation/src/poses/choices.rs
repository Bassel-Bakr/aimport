//! One of several poses, chosen by a number, with a soft change (`BlendListByEnum` and `BlendListByBool`).

use super::easing::{Easing, Fade};
use super::mixing;
use crate::SIMULATION;
use crate::arena::skins::Bone;

/// A pose that can be chosen.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Offer {
    /// How many seconds a change to it takes.
    length: f64,
    /// How much of it there is, on the way to all or nothing.
    fade: Fade,
    /// How much of it there is, compared to all of them.
    weight: f64,
}

/// Chooses one of several poses.
#[derive(Debug, Clone, PartialEq)]
pub struct Choice {
    /// The shape of a change.
    easing: Easing,
    /// All poses.
    offers: Vec<Offer>,
    /// The number of the pose that it goes to, once there was one.
    now: Option<usize>,
}

impl Choice {
    /// Builds one, from the seconds that a change to each pose takes.
    pub fn new(easing: Easing, lengths: impl Iterator<Item = f64>) -> Self {
        let mut offers = Vec::new();
        offers.extend(lengths.map(|length| Offer {
            length,
            fade: Fade::default(),
            weight: 0.0,
        }));
        Self {
            easing,
            offers,
            now: None,
        }
    }

    /// Begins anew. The next pose that is wanted is there at once.
    pub fn restart(&mut self) {
        self.now = None;
        for offer in &mut self.offers {
            (offer.fade, offer.weight) = (Fade::default(), 0.0);
        }
    }

    /// Lets some time pass, with the number of the pose that is wanted now (0x14268c960).
    pub fn step(&mut self, wanted: usize, time: f64) {
        if self.now != Some(wanted) {
            self.turn_to(wanted);
        }
        for offer in &mut self.offers {
            offer.fade.step(time);
            offer.weight = offer.fade.value();
        }
        let total: f64 = self.offers.iter().map(|offer| offer.weight).sum();
        let nothing = SIMULATION.poses.nothing;
        if total > nothing && (total - 1.0).abs() > nothing {
            for offer in &mut self.offers {
                offer.weight /= total;
            }
        }
    }

    /// Starts the change to a pose. The first one is there at once, and a pose that is still partly there comes back faster.
    fn turn_to(&mut self, wanted: usize) {
        let offer = &self.offers[wanted];
        let missing = (1.0 - offer.weight).abs().min(1.0);
        let length = self.now.map_or(0.0, |_| missing * offer.length);
        for (index, offer) in self.offers.iter_mut().enumerate() {
            let end = if index == wanted { 1.0 } else { 0.0 };
            offer.fade = Fade::new(self.easing, [offer.weight, end], offer.weight, length);
        }
        self.now = Some(wanted);
    }

    /// Returns how much of a pose there is. Those with nothing are not needed.
    pub fn weight(&self, index: usize) -> Option<f64> {
        let weight = self.offers[index].weight;
        (weight > SIMULATION.poses.nothing).then_some(weight)
    }

    /// Mixes the poses (0x142668020 and 0x142a173e0).
    pub fn mix(&self, poses: &[Vec<Bone>], pose: &mut Vec<Bone>) {
        let parts = poses.iter().enumerate();
        let parts = parts.filter_map(|(index, part)| Some((part.as_slice(), self.weight(index)?)));
        mixing::mix(parts, pose);
    }
}
