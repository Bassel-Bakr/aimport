//! The moments of a run of the arena, as whoever watches or plays it gets them (docs/app.md).
//!
//! Whoever asks for a moment keeps it, so its lists are new each time and belong to it. That is once for each picture, and not in each frame of the game.
//! So this is no part of the arena, whose files do not allocate.

use crate::SIMULATION;
use crate::arena::Arena;
use crate::arena::being::Being;
use crate::stage::numbers;
use contracts::run::{Moment, Shot};

impl Arena<'_> {
    /// Writes down where everything is, and what the player has done since the last time. His screen shows so many degrees without sights.
    pub(crate) fn moment(&mut self, time: f64, field: f64) -> Moment {
        let moment = self.still(time, field);
        self.tale.clear();
        moment
    }

    /// Writes down where everything is, and what the player has done.
    fn still(&self, time: f64, field: f64) -> Moment {
        let index = self.player;
        let player = index.map(|player| &self.all[player]);
        let rays = self.tale.rays.iter().map(|ray| ray.map(numbers));
        let radius = SIMULATION.arena_darts.radius as f32;
        let darts = self
            .darts
            .iter()
            .filter(|dart| index.is_some_and(|player| dart.is_from(player)));
        Moment {
            time,
            blocks: Vec::new(),
            eyes: player.map(|player| numbers(player.figure.eyes())),
            ends: Some(if self.is_over { time } else { time + self.left }),
            ahead: None,
            deaths: player.map_or(0, |player| player.lives.deaths),
            health: player.map_or(1.0, |player| {
                (player.health.left / player.member.vigor.most.max(f64::MIN_POSITIVE)) as f32
            }),
            arm: 0,
            score: self.points(),
            shots: Vec::new(),
            bots: self.bots().map(Being::seen_by_player).collect(),
            view: index.map(|player| self.shown(player, field)),
            volleys: rays.map(|[from, to]| Shot { from, to }).collect(),
            strikes: self
                .tale
                .strikes
                .iter()
                .filter_map(|strike| self.told(strike))
                .collect(),
            counted: player.map_or([0; 2], |player| player.arms.counted()),
            sums: player.map(|_| self.all_sums()),
            ammo: player
                .and_then(|player| player.arms.bullets())
                .map(|bullets| bullets.map(|count| count as i32)),
            balls: darts
                .map(|dart| numbers(dart.place))
                .map(|[x, y, z]| [x, y, z, radius])
                .collect(),
        }
    }
}
