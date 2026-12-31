//! Decides when a run ends whose game lets bots change that (`T_HUD` 4753, 26349, 27472).

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

use super::Stage;
use super::chain::Task;
use super::customs::End;
use super::events::News;
use super::tally::Tally;
use crate::SIMULATION;
use crate::zones::acts::Ask;
use logic::beats::lasting;
use physics::walls::Rule;

/// When a run ends. All its times are real seconds.
#[derive(Debug, Clone, Copy)]
pub(super) struct Clock {
    /// The rules for that.
    rules: End,
    /// How fast the time of the game goes.
    speed: f64,
    /// Seconds of a frame of the game.
    beat: f64,
    /// When the run began, by the clock of the world. All that follows counts from there, but for the timer.
    begun: f64,
    /// When the time is over. A run without a limit has such a moment too, but nobody looks at it there (`ResetTimer` 14212).
    ends: f64,
    /// When something has ended the run.
    over: Option<f64>,
    /// Whether something has just ended it, maybe once more, and the game has not done yet what comes with that.
    is_ending: bool,
    /// When the timer for the next look at the time ends, in the time of the game. Each look sets it anew, so the next one counts from the end of that frame
    /// (`T_HUD` 10810 and 12231, 0x143071620 and 0x143078ec0).
    rings: f64,
    /// Real seconds from one look to the next.
    look: f64,
    /// When the last look was.
    seen: f64,
    /// The whole seconds that were left then.
    left: f64,
    /// How many shots of the player have missed.
    misses: u32,
    /// How many deaths of the player by a hit it has seen.
    deaths: u32,
    /// Whether there have been exactly enough kills, which ends the run with the next delays (`UpdateScoreKill` L31 to L33).
    is_full: bool,
}

impl Clock {
    /// Begins a run of a game with its own speed and with frames of some seconds, at a moment in the time of the game.
    fn new(rules: End, speed: f64, beat: f64, now: f64) -> Self {
        let every = (lasting(SIMULATION.stage.look, beat) / beat).floor() as u32 + 1;
        Self {
            rules,
            speed,
            beat,
            begun: now / speed,
            ends: rules.whole,
            over: None,
            is_ending: false,
            rings: now + lasting(SIMULATION.stage.look, beat),
            look: f64::from(every) * beat / speed,
            seen: 0.0,
            left: rules.length.trunc(),
            misses: 0,
            deaths: 0,
            is_full: false,
        }
    }

    /// Returns when a moment of the game is, since the run began.
    fn at(&self, now: f64) -> f64 {
        now / self.speed - self.begun
    }

    /// Returns the seconds that are left at a moment. The game reads them from the clock of the computer, which has gone on a bit meanwhile.
    fn rest(&self, now: f64) -> f64 {
        self.ends - now - SIMULATION.stage.late
    }

    /// Returns when the run ends, if anything ends it. The game only notices at its next look that the time is over (`T_HUD`
    /// `UpdateTimer`).
    fn ends(&self) -> Option<f64> {
        let looks = (self.rest(self.seen) / self.look).ceil().max(1.0);
        let late = self.rules.limit.map(|_| self.seen + looks * self.look);
        self.over.or(late)
    }

    /// Returns which part of the time is left, compared to the time limit as it is written. Bots that bring more time can make it larger than 1
    /// (AB_M_BOT `Get Session Time Left Alpha` 7910, `T_HUD` 2870).
    fn share(&self, now: f64) -> f64 {
        let whole = self.rules.length;
        self.rules.limit.map_or(1.0, |_| {
            if whole == 0.0 {
                0.0
            } else {
                (self.ends - now) / whole
            }
        })
    }

    /// Looks at the time, and returns the whole seconds that are left if there is a limit and they have changed since the last look (12681 to 13464).
    fn check(&mut self, now: f64) -> Option<f64> {
        let pause = lasting(SIMULATION.stage.look, self.beat);
        (self.rings, self.seen) = ((now + self.begun) * self.speed + pause, now);
        self.rules.limit?;
        let left = self.rest(now).trunc();
        let last = std::mem::replace(&mut self.left, left);
        (left != last).then_some(left)
    }

    /// Ends the run if its time is over (13464 to 13695).
    fn expire(&mut self, now: f64) {
        if self.rules.limit.is_some() && self.rest(now) <= 0.0 {
            self.stop(now);
        }
    }

    /// Ends the run if the player has missed often enough (AB_C_Trainer 33928 to 34185).
    fn look_at_misses(&mut self, now: f64) {
        let most = self.rules.misses;
        if most.is_some_and(|most| f64::from(self.misses) >= most) {
            self.stop(now);
        }
    }

    /// Lets a bonus or a penalty change the end of the time, also without a time limit: a penalty can end such a run too (`TimeBonus` 26349, `TimePenalty`
    /// 27472).
    fn change(&mut self, (ask, power): (Ask, f64), now: f64) {
        match ask {
            Ask::Bonus => {
                let cap = self
                    .rules
                    .cap
                    .filter(|cap| self.rest(now) + power >= cap.most);
                self.ends = cap.map_or(self.ends + power, |cap| now + cap.whole);
            }
            Ask::Penalty => {
                let left = self.shorten(power, now);
                if left <= 0.0 {
                    self.stop(now);
                }
            }
            Ask::End => self.stop(now),
            _ => {}
        }
    }

    /// Lets the time end earlier, by no more than what is left at a moment, and returns how many ticks are left after that. The game reads the clock of the computer in
    /// whole milliseconds (0x1413327b0). It takes the rest as seconds in 32 bits (0x143198700) and rounds them to ticks (0x142d37493 to 0x142d374de), so some
    /// ticks can be left of a long rest. Then only the next look at the time ends the run (`T_HUD` 27702 to 28171).
    fn shorten(&mut self, power: f64, now: f64) -> f64 {
        let [steps, ticks] = SIMULATION.stage.clock;
        let read = ((now + SIMULATION.stage.late) * steps).floor() * (ticks / steps);
        let end = (self.ends * ticks).round();
        let rest = ((end - read) / ticks) as f32;
        let taken = (f64::from(rest.min(power as f32)) * ticks).round();
        self.ends = (end - taken) / ticks;
        end - taken - read
    }

    /// Counts the deaths of the player, and ends the run at each new one.
    fn mourn(&mut self, deaths: u32, now: f64) {
        if deaths > self.deaths {
            self.deaths = deaths;
            self.stop(now);
        }
    }

    /// Ends the run now. If it is already over, the game only does once more what comes with that.
    fn stop(&mut self, now: f64) {
        self.over = self.over.or(Some(now));
        self.is_ending = true;
    }
}

impl<R: Rule> Stage<'_, R> {
    /// Begins the clock of a run of a game with its own speed, and the timers for the score, before any bot or event begins (`T_HUD` 6621 to 6663). The first look at
    /// the clock comes after these (6822).
    pub(crate) fn begin_clock(&mut self, speed: f64) {
        let rules = self.customs.map(|customs| customs.end).unwrap_or_default();
        self.clock = Some(Clock::new(rules, speed, self.beat, self.until));
        self.tally = Tally::default();
        if let Some(pace) = self.pace() {
            self.tally.begin(pace, self.beat);
        }
    }

    /// Returns when the run began, in the time of the game.
    pub(super) fn begun(&self) -> f64 {
        self.clock.map_or(0.0, |clock| clock.begun * clock.speed)
    }

    /// Returns when the timer for the next look at the clock ends. The end of the run stops it.
    pub(super) fn clock_ends(&self) -> f64 {
        self.clock
            .filter(|clock| clock.over.is_none())
            .map_or(f64::INFINITY, |clock| clock.rings)
    }

    /// Returns when the run ends in real seconds since its begin, if anything ends it.
    pub(crate) fn ends(&self) -> Option<f64> {
        self.clock.as_ref()?.ends()
    }

    /// Tells whether something has ended the run.
    pub(crate) fn is_over(&self) -> bool {
        self.clock.is_some_and(|clock| clock.over.is_some())
    }

    /// Returns the real time of the last look at the clock since the begin of the run (`T_HUD` 10833, 11761).
    pub(crate) fn looked(&self) -> f64 {
        self.clock.map_or(0.0, |clock| clock.seen)
    }

    /// Notes for the bots which part of the time is left at a moment of the game.
    pub(crate) fn hurry(&mut self, now: f64) {
        if let Some(clock) = &self.clock {
            self.left = clock.share(clock.at(now));
        }
    }

    /// Lets something change the clock in this frame, and tells whether that ends the run.
    fn turns(&mut self, change: impl FnOnce(&mut Clock, f64)) -> bool {
        let Some(clock) = &mut self.clock else {
            return false;
        };
        let now = clock.at(self.until);
        change(clock, now);
        std::mem::take(&mut clock.is_ending)
    }

    /// Does the same, and then all that the end of the run brings if that ends it.
    fn wind(&mut self, change: impl FnOnce(&mut Clock, f64)) {
        if self.turns(change) {
            self.run(Task::End, self.until);
        }
    }

    /// Ends the run at once.
    pub(super) fn end_run(&mut self) {
        self.wind(Clock::stop);
    }

    /// Does at once what an event of the scenario or of a bot asks of the run. All of these ask the player for that, so nothing happens once the game has
    /// destroyed the player (`Execute Event` L989 and L997, `Spawn AI` L139, AB_M_BOT L1108, L1120, L1132 and `Update Points` L8460).
    pub(super) fn answer(&mut self, ask: Ask, power: f64) {
        if self.asks_end(ask, power) {
            self.run(Task::End, self.until);
        }
    }

    /// Does the same, but only tells whether that ends the run.
    pub(super) fn asks_end(&mut self, ask: Ask, power: f64) -> bool {
        match ask {
            _ if self.is_deserted => false,
            Ask::Points | Ask::Fine => {
                self.tally.heed((ask, power));
                false
            }
            _ => self.turns(|clock, now| clock.change((ask, power), now)),
        }
    }

    /// Counts a miss of the player, and tells the events of it (`Miss` 33554).
    pub(crate) fn miss(&mut self, now: f64) {
        self.tally.miss();
        self.clock.iter_mut().for_each(|clock| clock.misses += 1);
        self.notice(News::Miss, now);
    }

    /// Ends the run if there have been enough misses, after these events (`Miss` 33928).
    pub(crate) fn look_at_misses(&mut self) {
        self.wind(Clock::look_at_misses);
    }

    /// Notes that the run ends if there are exactly enough kills now (`UpdateScoreKill` 2592).
    pub(crate) fn look_at_kills(&mut self) {
        let kills = f64::from(self.kills);
        if let Some(clock) = &mut self.clock {
            clock.is_full |= clock.rules.kills == Some(kills);
        }
    }

    /// Tells whether a death of the player by a hit ends the run (`On Player Death` in `AB_C_Trainer`).
    pub(crate) fn dies_once(&self) -> bool {
        self.clock.is_some_and(|clock| clock.rules.dies_once)
    }

    /// Ends the run if the player has died by a hit and that is enough (`AB_C_Trainer` L2325 and L2334).
    pub(crate) fn look_at_deaths(&mut self, deaths: u32) {
        if self.dies_once() {
            self.wind(|clock, now| clock.mourn(deaths, now));
        }
    }

    /// Ends the run with the delays of a frame if there have been enough kills, also if it is over already. The score knows everything until then (`T_HUD` L7 and
    /// L8).
    pub(crate) fn end_by_kills(&mut self, deaths: u32) {
        let is_full = self
            .clock
            .as_mut()
            .is_some_and(|clock| std::mem::take(&mut clock.is_full));
        if is_full {
            self.tally.tell(deaths);
            self.end_run();
        }
    }

    /// Looks at the clock. The events for the seconds that are left come before the time can be over, and can still change that (12231 to 13695).
    pub(crate) fn look_at_clock(&mut self) {
        self.tell_clock();
        self.look_at_end();
    }

    /// Tells the events how many seconds are left, if that has changed.
    pub(super) fn tell_clock(&mut self) {
        let now = self.until;
        let left = self
            .clock
            .as_mut()
            .and_then(|clock| clock.check(clock.at(now)));
        if let Some(left) = left {
            self.notice(News::Left(left), now);
        }
    }

    /// Ends the run if its time is over.
    pub(super) fn look_at_end(&mut self) {
        self.wind(Clock::expire);
    }
}
