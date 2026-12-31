//! The timers of KovaaKs, in the order in which it runs them (0x143051140, 0x1430496d0, 0x1430495b0 and 0x14303e380). All characters and
//! projectiles share some, and each character has others of its own.
//!
//! They are in heaps. Of some with the same time, the first one runs first, and then the last one, the one before that, and so on.

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

use super::Arena;
use super::being::Being;
use logic::{Entry, When};

/// The number of a clock, and that of its timer.
pub(crate) type Name = [usize; 2];

/// A timer in a heap.
#[derive(Debug, Clone, Copy)]
struct Timer {
    /// When it runs.
    due: f64,
    /// Whose it is.
    name: Name,
    /// Whether somebody has stopped it. It stays where it is until it is the first one.
    is_off: bool,
}

/// All timers of a heap that are set.
#[derive(Debug, Clone, Default)]
pub struct Timers {
    /// The heap.
    heap: Vec<Timer>,
    /// Those that were set in this frame, before the timers ran. They come into the heap after that.
    news: Vec<Option<Timer>>,
    /// The places among these that are free again. The last one gets the next timer.
    holes: Vec<usize>,
    /// Whether the timers have run in this frame.
    has_run: bool,
    /// The end of the frame in which they run or have run, from which the times count.
    time: f64,
    /// What their clock shows now. It only moves to the end of a frame as the timers of that run, so one that runs with the next tick does so in the same frame if somebody sets it
    /// before that (0x143049b40).
    shown: f64,
    /// The one that runs now, as long as nobody stops it or sets it anew.
    running: Option<Name>,
    /// When that one runs again, if it does.
    again: Option<f64>,
}

impl Timers {
    /// Learns what somebody has done with a timer.
    pub(crate) fn note(&mut self, Entry { name, when }: Entry) {
        match when {
            When::At(due) => self.set(name, due),
            When::Soon => self.push(Timer {
                due: self.shown,
                name,
                is_off: false,
            }),
            When::Again(due) if self.running == Some(name) => self.again = Some(due),
            When::Again(_) => {}
            When::Passed(part) => self.pass(name, [part, name[1]]),
        }
    }

    /// Returns what somebody has done with a timer of KovaaKs, which keeps with 32 bits how long it takes from the end of the frame on (0x1430496d0).
    fn rounded(&self, Entry { name, when }: Entry) -> Entry {
        let when = match when {
            When::At(due) if due < f64::INFINITY => {
                When::At(self.time + f64::from((due - self.time) as f32))
            }
            other => other,
        };
        Entry { name, when }
    }

    /// Gives a timer another name. It stays where it is.
    fn pass(&mut self, name: Name, new: Name) {
        let own = |timer: &&mut Timer| timer.name == name && !timer.is_off;
        self.heap
            .iter_mut()
            .chain(self.news.iter_mut().flatten())
            .filter(own)
            .for_each(|timer| timer.name = new);
        self.running
            .iter_mut()
            .filter(|running| **running == name)
            .for_each(|running| *running = new);
    }

    /// Sets a timer to a time, or stops it if that never comes (0x1430496d0).
    fn set(&mut self, name: Name, due: f64) {
        self.stop(name);
        if due == f64::INFINITY {
            return;
        }
        let timer = Timer {
            due,
            name,
            is_off: false,
        };
        if self.has_run {
            self.push(timer);
        } else if let Some(place) = self.holes.pop() {
            self.news[place] = Some(timer);
        } else {
            self.news.extend([Some(timer)]);
        }
    }

    /// Stops a timer (0x1430495b0).
    fn stop(&mut self, name: Name) {
        self.running.take_if(|running| *running == name);
        let own = |timer: &&mut Timer| timer.name == name && !timer.is_off;
        if let Some(timer) = self.heap.iter_mut().find(own) {
            timer.is_off = true;
        }
        let is_own = |timer: &Option<Timer>| timer.is_some_and(|timer| timer.name == name);
        if let Some(place) = self.news.iter().position(is_own) {
            self.news[place] = None;
            self.holes.extend([place]);
        }
    }

    /// Tells whether the timer that has just run does so once more at once, because its next time is not later than another one. The game counts
    /// here how often it fits, so unlike for the first time, now is not too late (0x143051140). If it runs again later, it comes back into the heap.
    pub(crate) fn repeats(&mut self, latest: f64) -> bool {
        let again = self.again.take();
        let Some((name, due)) = self.running.zip(again) else {
            self.running = None;
            return false;
        };
        if due > latest {
            self.running = None;
            self.push(Timer {
                due,
                name,
                is_off: false,
            });
        }
        due <= latest
    }

    /// Takes the first timer out of the heap whose time is over at a moment, and returns its name. One whose time ends at that moment has to wait (0x143051140).
    pub(crate) fn next(&mut self, now: f64) -> Option<Name> {
        loop {
            let first = *self.heap.first()?;
            if !first.is_off && first.due >= now {
                return None;
            }
            self.pop();
            if !first.is_off {
                self.running = Some(first.name);
                return self.running;
            }
        }
    }

    /// Adds a timer at the end of the heap, and moves it up as long as the one above it is later.
    fn push(&mut self, timer: Timer) {
        let mut place = self.heap.len();
        self.heap.extend([timer]);
        while place > 0 {
            let above = (place - 1) / 2;
            if self.heap[above].due <= self.heap[place].due {
                return;
            }
            self.heap.swap(above, place);
            place = above;
        }
    }

    /// Takes the first timer away. The last one takes its place, and moves down as long as one below it is earlier. Of two below it with
    /// the same time, the second one counts.
    fn pop(&mut self) {
        self.heap.swap_remove(0);
        let mut place = 0;
        while let Some(left) = self.heap.get(2 * place + 1) {
            let right = self
                .heap
                .get(2 * place + 2)
                .filter(|right| right.due <= left.due);
            let below = 2 * place + 1 + usize::from(right.is_some());
            if self.heap[place].due <= self.heap[below].due {
                return;
            }
            self.heap.swap(place, below);
            place = below;
        }
    }

    /// Notices that the timers have run in this frame, and puts those into the heap that were set before that.
    pub(crate) fn settle(&mut self) {
        self.has_run = true;
        for place in 0..self.news.len() {
            if let Some(timer) = self.news[place] {
                self.push(timer);
            }
        }
        self.news.clear();
        self.holes.clear();
    }

    /// Notices that a frame begins.
    pub(crate) fn begin(&mut self) {
        self.has_run = false;
    }
}

impl Arena<'_> {
    /// Returns the heap of a character, or that which all share.
    fn heap(&mut self, owner: Option<usize>) -> &mut Timers {
        match owner {
            Some(index) => &mut self.all[index].timers,
            None => &mut self.timers,
        }
    }

    /// Puts into a heap what the clocks of a character have written down, or those that all share.
    fn take_notes(&mut self, owner: Option<usize>) {
        let (timers, ledger) = match owner {
            Some(index) => {
                let Being { timers, ledger, .. } = &mut self.all[index];
                (timers, &*ledger)
            }
            None => (&mut self.timers, &self.ledger),
        };
        ledger.take(|entry| timers.note(timers.rounded(entry)));
    }

    /// Notices that a frame begins, in which no timers have run yet.
    pub(super) fn begin_timers(&mut self) {
        for owner in (0..self.all.len()).map(Some).chain([None]) {
            self.take_notes(owner);
            self.heap(owner).begin();
        }
    }

    /// Runs the timers of a character whose time is over, or those that all share (0x143051140). One that runs again and again catches up at once.
    pub(super) fn run_timers(&mut self, owner: Option<usize>) {
        let time = owner.map_or(self.time, |index| self.time_of(index));
        self.heap(owner).time = time;
        self.take_notes(owner);
        self.heap(owner).shown = time;
        while let Some(name) = self.heap(owner).next(time) {
            self.run_timer(owner, name);
            while self.heap(owner).repeats(time) {
                self.run_timer(owner, name);
            }
        }
        self.heap(owner).settle();
    }

    /// Runs a timer of a heap, and learns what that has done with others.
    fn run_timer(&mut self, owner: Option<usize>, name: Name) {
        self.wake(owner, name);
        self.take_notes(owner);
    }
}

#[cfg(test)]
mod tests;
