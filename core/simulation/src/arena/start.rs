//! The start of a run (0x1411e9170, 0x1411df3c0 and 0x1410374f0 in KovaaKs, docs/porting-followup.md, C-107).

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

use super::Arena;
use super::being::Being;
use super::recorders::Recorders;
use super::role::Prelude;
use crate::SIMULATION;
use crate::clocks::Clock;
use crate::zones::figure::Mind;
use geometry::space::Point;
use logic::Ledger;

/// Gives places to a bot of free play, out of the character that takes its place in the run. One of a rotation gets its first profile twice (0x1410322c0).
fn make_earlier(recorders: &mut Recorders, ledger: &Ledger, (index, being): (usize, &Being)) {
    let [earlier, first] = recorders.earlier(index);
    if being.begins_twice() && !being.member.keeps {
        recorders.make([earlier, first], being);
        recorders.renew(earlier, being);
        Clock::Leave
            .list(first, ledger)
            .set(0, SIMULATION.arena_lives.relics);
    } else {
        recorders.make([earlier; 2], being);
    }
    if being.is_gone {
        recorders.end(earlier);
        Clock::Leave.list(earlier, ledger).soon(0);
    }
}

impl Arena<'_> {
    /// Starts the run at time 0, with the player first and then all bots in the order of the list, all at once (0x1411df3c0). The game makes
    /// each bot wholly before the next one (0x1410374f0), so that none of them knows one that comes later.
    ///
    /// Before that, the level opens with its menu, which pauses the game, and loads the last scenario for free play (0x1411f27f0). The run begins out of
    /// that. So the player is there from the start on, because the game puts him into his place without any bots. Bots only appear by a timer that starts
    /// with them (offset 2036 of the Blueprint `FPSCharacter`), so that they are not there in the first frames.
    pub(super) fn begin(&mut self) {
        self.open();
        self.leave_free_play();
        for index in 0..self.all.len() {
            if self.all[index].wits.is_some() {
                self.lead_in(index);
            }
        }
        self.begin_score();
    }

    /// Opens the level and loads the scenario for free play: first the player's character without any profile, then with that of the scenario (0x1411ed180 and
    /// 0x14106d8b0), which loads his weapons first because their holder has signed up last for it (0x14107e2b0), then all bots, which still wait for their
    /// first place as the run begins, and at last the map, on which the player gets a place at once (0x1411eb010 and 0x14106ce30).
    fn open(&mut self) {
        if let Some(player) = self.player {
            self.recorders.open(player);
            self.make_at(player, SIMULATION.arena_lives.start.into());
            self.all[player].lives.retry(0.0);
            self.begin_times(player);
            self.recorders.load(player, &self.all[player]);
            self.recorders.renew(player, &self.all[player]);
        }
        match self.stage.prelude {
            Prelude::Whole => {
                for index in 0..self.all.len() {
                    let being = &self.all[index];
                    if being.wits.is_some() {
                        make_earlier(&mut self.recorders, &self.ledger, (index, being));
                    }
                }
                self.lay_map();
                if let Some(player) = self.player {
                    self.settle_in(player);
                }
            }
            Prelude::Lone(Some(slot)) => {
                let being = Being::new(&self.stage, (0, slot), 0, [&Ledger::new(), &Ledger::new()]);
                make_earlier(&mut self.recorders, &self.ledger, (0, &being));
            }
            Prelude::Lone(None) => {}
        }
    }

    /// Begins the run out of free play (0x1411f2d90). As the way of playing changes, the bots of free play go, the player gets another place, and the game
    /// builds the map once more, on which he gets a third one (0x1411df0b0, 0x1410a7cd0 and 0x14109f700). The life that begins there is one with a delay, and
    /// goes on beside the last one. That begins right after it, in the place in which he is as the run begins (0x14106bb50). A scenario that is no challenge gets
    /// its map only now, so his first search finds nothing, and the next one is his first life, which has no delay.
    fn leave_free_play(&mut self) {
        for index in 0..self.all.len() {
            let [earlier, _] = self.recorders.earlier(index);
            if self.recorders.is_there(earlier) {
                self.recorders.end(earlier);
                let leaves = Clock::Leave.list(earlier, &self.ledger);
                leaves.set(0, f64::INFINITY);
                leaves.soon(0);
            }
        }
        let had_map = matches!(self.stage.prelude, Prelude::Whole);
        if let Some(player) = self.player {
            if had_map {
                self.settle_in(player);
            } else {
                self.all[player].lives.forget();
                self.all[player].lives.seek();
            }
        }
        self.lay_map();
        if let Some(player) = self.player {
            if self.settle_in(player) && had_map {
                self.all[player].lives.linger();
            }
            self.respawn(player);
        }
    }

    /// Gives the objects of the map that have a step their places in the queue.
    fn lay_map(&mut self) {
        let objects = self.objects.iter().enumerate();
        self.recorders.lay(
            objects
                .filter(|(_, object)| object.has_step())
                .map(|(index, _)| index),
        );
    }

    /// Puts the player to a place that he gets before the run, and tells whether there was one. He counts himself where he is as he looks for the next one
    /// (0x141068ac0). Without a place he looks again with the next timers.
    fn settle_in(&mut self, index: usize) -> bool {
        self.all[index].lives.forget();
        let place = self.find_place(index);
        if let Some((_, middle)) = place {
            self.make_at(index, middle);
        } else {
            self.all[index].lives.seek();
        }
        place.is_some()
    }

    /// Puts a character somewhere before its first life, which is no way for the physics.
    fn make_at(&mut self, index: usize, place: Point) {
        let being = &mut self.all[index];
        being.figure.be_made(place);
        being.hear_put();
        self.refresh(index);
    }

    /// Begins the timers that each character has by itself: after that for appearing, the one for the highest speed of its keys (offset 1664 of the
    /// Blueprint `FPSCharacter`), then the pause of the health of a bot that its controller takes now (offset 6819), and then those of its abilities
    /// (offset 3881, 0x141053330 and 0x14103f8b0). The timers of the player have begun with the level, but while its menu is open, no time passes for
    /// them.
    fn begin_times(&mut self, index: usize) {
        let being = &mut self.all[index];
        Clock::Pace
            .list(index, &self.ledger)
            .set(0, being.member.kind.character().movement.pace);
        being.be_led();
        being.arm_up();
        being.figure.begin_skills(0.0);
        being.trails.start(0.0);
    }

    /// Gives a new bot its places in the queue, and lets one of a rotation get its first profile once more (0x1410322c0). It loses nothing by that, because it has no health yet.
    fn load_again(&mut self, index: usize) {
        let being = &mut self.all[index];
        self.recorders.make([index; 2], being);
        if being.begins_twice() {
            being.load_again(&Clock::Relic.list(index, &self.ledger));
        }
        if being.begins_twice() && !being.member.keeps {
            self.recorders.renew(index, being);
        }
        self.refresh(index);
    }

    /// Puts a new bot far above the map, or to a free spot near there if something solid is in its way. If there is none, it stays where it is. Those that wait
    /// for their first place do not count, because nothing can touch them yet (0x142a03020 and 0x142d45350).
    fn bear(&mut self, index: usize) {
        let birth = SIMULATION.arena_lives.birth.into();
        self.all[index].figure.be_made(birth);
        self.show_others(index);
        let figure = &mut self.all[index].figure;
        let step = figure.free_step(&figure.capsule(), true);
        figure.be_made(birth + step.unwrap_or_default());
        self.all[index].hear_put();
    }

    /// Makes a bot far above the map, and lets its controller begin. If the scenario lacks something of it, it goes at once and only leaves its places
    /// in the queue (0x1410294b0, 0x141034450 and 0x141032c70). It
    /// counts itself where it is as it looks for a place (0x141068ac0). Its habit
    /// and its keys come first, with the recording that this begins and a place for that, then its weapons, its targets and whether it wants to use its abilities. After that, it begins to notice what is
    /// in its way, and the time in which it uses no abilities.
    fn lead_in(&mut self, index: usize) {
        let being = &mut self.all[index];
        being.has_left = being.is_gone;
        if being.is_gone {
            self.recorders.make([index; 2], being);
            self.recorders.end(index);
            return Clock::Leave.list(index, &self.ledger).soon(0);
        }
        self.bear(index);
        self.all[index].lives.retry(0.0);
        self.refresh(index);
        self.begin_times(index);
        self.load_again(index);
        let being = &mut self.all[index];
        if let Mind::Pilot(pilot) = &mut being.figure.mind {
            pilot.begin(&mut being.dice);
        }
        self.obey_track(index);
        self.plan_changes(index);
        if let Some(brain) = &self.all[index].member.brain {
            let ways = [brain.is_aimless, brain.sees_through];
            self.think(index, |wits, around, now, dice| {
                wits.load(ways, around, now, dice)
            });
        }
        let being = &mut self.all[index];
        being.figure.wish(0.0);
        if let Mind::Pilot(pilot) = &mut being.figure.mind {
            pilot.begin_to_notice(&mut being.dice);
        }
        being.figure.block_skills(0.0);
    }
}
