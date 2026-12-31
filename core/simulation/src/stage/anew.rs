//! Begins a run again, with all that the game keeps of the last one (`RestartSession` 7080 to 8482 in `T_HUD`, docs/app.md).

#[cfg(test)]
mod tests;

use super::chain::Task;
use super::gates::Lock;
use super::{Choice, Shell, Stage};
use physics::walls::Rule;

impl<R: Rule> Stage<'_, R> {
    /// Forgets what the player did in the last run and puts all containers back, before the player gets a new place, at a moment at which the frame of the new begin ends. Tells whether the end of that run has
    /// stopped the weapon and nobody has heard of that yet (7286 to 7567).
    pub(crate) fn forget(&mut self, now: f64) -> bool {
        self.containers.begin(self.changing(), now);
        (self.kills, self.deaths, self.mark, self.arm) = (0, 0, None, 0);
        self.halted.take().is_some()
    }

    /// Lets the spawner begin again after the clock (`Start Spawning AI` 5971 to 6663). If nothing has ended the last run, its bots go away now. Then as many are left as the scenario asks for at first, all spawn
    /// points open, and the bots are chosen as in a first run. The list of those that wait stays as it is, with its empty places and with those that still live, and so do all bots.
    pub(crate) fn restart(&mut self, now: f64) {
        self.stop_spawning();
        self.run(Task::Reset(0, self.leaving.len()), now);
        self.slots
            .iter_mut()
            .filter(|slot| slot.is_lost)
            .for_each(|slot| slot.dismiss());
        let (asked, most) = self.initial;
        if self.asked != asked {
            self.limit(asked, now);
        }
        self.most = most;
        self.locks.fill(Lock::default());
        self.search.begin_anew();
        self.choice = Choice::new(self.bots);
        let beat = self.beat;
        self.spawner = self
            .spawner
            .take()
            .map(|spawner| spawner.begin_anew(now, beat));
    }

    /// Ends the life of a bot from the run before that still goes on, because chance has taken it out of the pool for another one. It does not die, so nobody hears of that, and all that it waits
    /// for goes on (AB_M_BOT `Respawn Bot At Location & Initiate`, which never calls `Disable Bot`). It has already taken its steps in this frame.
    pub(super) fn leave_life(&mut self, index: usize, now: f64) {
        let (grave, turn) = (self.grave(index), self.turn);
        let slot = &mut self.slots[index];
        let Some(mut living) = slot.bot.take() else {
            return;
        };
        let age = now - living.born;
        let kind = if living.shell.is_blank {
            usize::MAX
        } else {
            living.kind
        };
        slot.carried = living.actor.carried(kind, [age, now]);
        slot.carried
            .iter_mut()
            .for_each(|carried| carried.frame = turn);
        let past = living.actor.past(age, 0.0);
        slot.past = past.map(|past| (living.kind, past));
        (slot.grave, slot.lying) = (grave, living.actor.standing());
        (slot.ways, slot.was_used) = (living.actor.ways(), true);
        slot.ghost = Some(living);
        self.vanish(index);
    }

    /// Notes that a bot has found no room at a spawn point for a new life as a kind, or without a file, and how large it was drawn for that. A dead one stays dead. One that still lives goes on where it is, with the
    /// body that it has just read and without a file, and from then on nothing touches or stops it (AB_M_BOT `Respawn Bot At Location & Initiate` 1034 and 1626 to 2691).
    pub(super) fn strand(
        &mut self,
        index: usize,
        gate: usize,
        (kind, build): (Option<usize>, Option<[f64; 2]>),
        now: f64,
    ) {
        let slot = &mut self.slots[index];
        let Some(living) = &mut slot.bot else {
            return slot.fail(gate, kind);
        };
        let last = living.shell;
        let guise = kind.or(last.is_blank.then(|| living.dress()));
        let build = build.filter(|_| kind.is_some() || guise == Some(living.kind));
        if let Some(role) = guise.and_then(|kind| self.roles[kind].as_ref()) {
            living.actor.dress_as(role, build, now - living.born);
        }
        living.shell = Shell {
            is_blank: true,
            is_hidden: kind.is_none() && (last.is_hidden || !last.is_blank),
            guise: guise.or(last.guise),
        };
        living.actor.come_loose(&mut self.doors);
        (slot.gate, slot.shell, slot.bulk.file) = (Some(gate), living.shell, None);
        self.vanish(index);
    }
}
