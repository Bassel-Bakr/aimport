//! What a bot does by itself at certain moments, each thing with its own timer, chance and strength (docs/app.md).

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

use crate::SIMULATION;
use crate::zones::run::mended;
use contracts::scenario::profiles::Range;
use logic::beats::{Delay, Since, ending};
use physics::heights::dice::Dice;
use std::array::from_fn;

/// Something that a bot does by itself at certain moments.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Act {
    /// When it may do that.
    pub cue: Cue,
    /// How likely it does so then.
    pub chance: f64,
    /// What it does.
    pub deed: Deed,
    /// The time of its timer, which also counts if something else starts it, because a timer of an earlier life can still run.
    pub pause: Range,
}

/// Something that a bot has asked for.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Wish {
    /// What that is.
    pub ask: Ask,
    /// Its strength.
    pub power: f64,
    /// The number of the act whose timer has led to that, if one has.
    pub timer: Option<usize>,
}

/// What lets a bot do something.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Cue {
    /// Its timer, which takes another one of these times whenever it ends.
    Timer(Range),
    /// It appears.
    Spawn,
    /// A hit that does not kill it.
    Hit,
    /// It jumps by its keys.
    Jump,
    /// It lands on a floor.
    Land,
    /// One of its dashes ends.
    Dash,
    /// It leaps.
    Leap,
    /// It touches a wall or a ceiling.
    Touch,
    /// It changes between left, right and neither.
    Aside,
    /// It changes between ahead, back and neither.
    Along,
    /// It changes between up, down and neither.
    Upright,
    /// Its life time ends.
    Despawn,
    /// It dies or goes away.
    Death,
    /// Nothing, because its game does not bind the event. Only what the bot has answered to before can start it.
    Never,
}

/// What the game binds the events of a bot to. A new life without a death takes none of that away (AB_M_BOT 88404 to 95679).
const BOUND: [Cue; 11] = [
    Cue::Hit,
    Cue::Along,
    Cue::Upright,
    Cue::Death,
    Cue::Jump,
    Cue::Land,
    Cue::Dash,
    Cue::Leap,
    Cue::Touch,
    Cue::Aside,
    Cue::Despawn,
];

/// What the events of a bot go on answering to after a death (AB_M_BOT `Unbind All Events Bindings` 7827, which leaves these out).
const KEPT: [Cue; 4] = [Cue::Hit, Cue::Along, Cue::Upright, Cue::Death];

/// For each event of a bot, since which of its lives it answers to each of [`BOUND`], or 0 if it never does. The game tells those first that it has bound
/// first, and binds nothing twice (0x1414e1270, 0x140873730).
pub type Heard = [[u32; BOUND.len()]; MOST];

/// What a bot does, with the strengths between which chance decides.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Deed {
    /// It gets a speed up or down instead of its own.
    Push {
        /// The speed.
        speed: Range,
        /// Whether it does not have to stand for that.
        in_air: bool,
        /// Room above its body that it needs.
        room: f64,
    },
    /// Its target flies a way up or down.
    Glide(Range),
    /// It gets a multiple of its speed until something else changes that.
    Pace(Range),
    /// It gets a multiple of its speeds up and down.
    Lift(Range),
    /// It stops for a time, and then has its own speed again.
    Stop(Range),
    /// It takes the opposite direction.
    Turn(Axis),
    /// It asks for something that is no movement.
    Ask(Ask, Range),
    /// Nothing that its game knows.
    Nothing,
}

/// Something that a bot asks for that is no movement (AB_M_BOT 1762 to 1850).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ask {
    /// It goes away without a kill.
    Vanish,
    /// It gets some health.
    Mend,
    /// The run lasts some seconds longer.
    Bonus,
    /// The run is some seconds shorter.
    Penalty,
    /// The run ends.
    End,
    /// The player gets some points.
    Points,
    /// The player loses some points.
    Fine,
    /// The player loses some health.
    Hurt,
}

/// Two opposite directions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Axis {
    /// Left and right.
    Aside,
    /// Ahead and back.
    Along,
}

/// What a bot does now.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Done {
    /// It gets this speed up instead of its own.
    Push(f64),
    /// Its target flies this way up.
    Glide(f64),
    /// It takes the opposite direction.
    Turn(Axis),
    /// It gets this multiple of its speed.
    Pace(f64),
    /// It gets this multiple of its speeds up and down.
    Lift(f64),
    /// It stops for this time.
    Stop(f64),
    /// Nothing, because chance did not want it to, or because it was in the air or too close to the ceiling.
    Nothing,
}

/// The most acts that a bot has.
pub const MOST: usize = 5;

/// One of the acts of a bot.
#[derive(Debug)]
struct Due {
    /// The act.
    act: Act,
    /// When it is time for it.
    next: f64,
    /// The delay without a time after which it comes for the first time if it answers to a spawn (`InitEvents` 89248 in `AB_M_BOT`).
    spawn: Delay,
    /// The delay in which it does not come again after something that the bot has touched (`Event1ComponentHit` 28830 in `AB_M_BOT`).
    touch: Delay,
    /// The same delay if it still waits since the last life. It holds nothing back, but `Delay` begins no other one meanwhile.
    late: Delay,
    /// When the bot moves again after this has stopped it.
    resumes: f64,
    /// The delay until then.
    rest: Delay,
    /// To what it answers since earlier lives, and since which ones.
    heard: [u32; BOUND.len()],
    /// Since which life it answers to what has led to it now.
    turn: u32,
    /// When something of that lets it act.
    again: f64,
    /// Whether that is a touch, after which it does not come again for a time.
    is_touched: bool,
    /// When the timer ends that an earlier life has left to it.
    tick: f64,
    /// Its chance.
    dice: Dice,
    /// Seconds of a frame of the game.
    beat: f64,
}

impl Due {
    /// Begins with an act in a game with frames of some seconds.
    fn new(act: Act, mut dice: Dice, beat: f64) -> Self {
        let next = match act.cue {
            Cue::Timer(pause) => ending(dice.within(pause), beat),
            _ => f64::INFINITY,
        };
        let mut spawn = Delay::default();
        if act.cue == Cue::Spawn {
            spawn.begin(0.0);
        }
        Self {
            act,
            next,
            spawn,
            touch: Delay::default(),
            late: Delay::default(),
            resumes: f64::INFINITY,
            rest: Delay::default(),
            heard: [0; BOUND.len()],
            turn: 0,
            again: f64::INFINITY,
            is_touched: false,
            tick: f64::INFINITY,
            dice,
            beat,
        }
    }

    /// Tells whether it answers to something only since an earlier life. The same answer twice is only one.
    fn recalls(&self, cue: Cue) -> bool {
        let heard = BOUND.iter().zip(self.heard);
        self.act.cue != cue
            && heard
                .into_iter()
                .any(|(kept, since)| since > 0 && *kept == cue)
    }

    /// Returns when its timer ends, also one that runs on since an earlier life.
    fn end(&self) -> f64 {
        if matches!(self.act.cue, Cue::Timer(_)) {
            self.next.min(self.tick)
        } else {
            self.tick
        }
    }

    /// Tells whether it answers to a death.
    fn mourns(&self) -> bool {
        self.act.cue == Cue::Death || self.recalls(Cue::Death)
    }

    /// Hears that something has happened. It answers to that since a life, if it does so at all.
    fn hear(&mut self, cue: Cue, now: f64, since: u32) {
        let is_touch = cue == Cue::Touch;
        if is_touch && self.touch.waits() {
            return;
        }
        if self.act.cue == cue {
            (self.next, self.turn) = (self.next.min(now), since);
        } else if self.recalls(cue) {
            (self.again, self.turn) = (self.again.min(now), since);
            self.is_touched |= is_touch;
        }
    }

    /// Tells whether it never does anything.
    fn is_silent(&self) -> bool {
        self.act.deed == Deed::Nothing
            || self.act.cue == Cue::Never
                && self.heard == [0; BOUND.len()]
                && self.tick == f64::INFINITY
    }

    /// Returns since which life it answers to something, in one of the lives of a bot.
    fn since(&self, cue: Cue, life: u32) -> u32 {
        let place = BOUND.iter().position(|bound| *bound == cue);
        let since = place.map_or(0, |place| self.heard[place]);
        if since > 0 { since } else { life }
    }

    /// Tells whether something has led to it until a moment that is no timer. That counts from its moment on.
    fn is_called(&self, now: f64) -> bool {
        let is_own = !matches!(self.act.cue, Cue::Timer(_)) && self.next <= now;
        is_own || self.again <= now
    }

    /// Returns how likely it takes a bot away that is dead already and has no health, of which something can take some away or not.
    fn deadliness(&self, is_mortal: bool) -> f64 {
        let share = match self.act.deed {
            Deed::Ask(Ask::Vanish, _) => 1.0,
            Deed::Ask(Ask::Mend, Range { max, .. }) if is_mortal && max <= 0.0 => 1.0,
            Deed::Ask(Ask::Mend, Range { min, max }) if is_mortal && min < 0.0 => min / (min - max),
            _ => 0.0,
        };
        Dice::odds(self.act.chance) * share
    }

    /// Forgets what has just led to it, and decides when it comes again.
    fn go_on(&mut self, now: f64) {
        if self.again <= now {
            self.again = f64::INFINITY;
            if std::mem::take(&mut self.is_touched) {
                self.hold_back();
            }
        } else {
            self.renew(now);
        }
    }

    /// Does not answer to a touch again for a time.
    fn hold_back(&mut self) {
        self.touch = std::mem::take(&mut self.late);
        self.touch.begin(SIMULATION.zones_acts.touch_pause);
    }

    /// Begins its timer anew, which has just ended. That also only counts after its time (0x143079108).
    fn ring(&mut self, now: f64) {
        if self.tick < now {
            self.wind(now);
        } else {
            self.renew(now);
        }
    }

    /// Lets the timer of an earlier life begin anew.
    fn wind(&mut self, now: f64) {
        self.tick = now + ending(self.dice.within(self.act.pause), self.beat);
    }

    /// Decides when it comes again. Its timer begins anew at the moment that notices its end.
    fn renew(&mut self, now: f64) {
        if self.act.cue == Cue::Touch {
            self.hold_back();
        }
        self.next = match self.act.cue {
            Cue::Timer(pause) => now + ending(self.dice.within(pause), self.beat),
            _ => f64::INFINITY,
        };
    }
}

/// The acts of a bot during one of its lives, and what they have changed.
#[derive(Debug)]
pub struct Acts {
    /// The acts.
    all: [Option<Due>; MOST],
    /// Its speed as a multiple of its own.
    pub pace: f64,
    /// Whether this has changed since it last crouched or stood up.
    is_paced: bool,
    /// Its speeds up and down as multiples of its own.
    pub lift: f64,
    /// Until when a hit of the player has changed its speed.
    slowed: f64,
    /// The delay until then.
    slowness: Delay,
    /// What it has asked for, the last one first.
    asks: Vec<Wish>,
    /// How many lives the bot has had, with this one.
    life: u32,
    /// Whether the bot is dead.
    is_dead: bool,
    /// The number of the act that has just come.
    last: Option<usize>,
    /// Which of the acts wait until all has come of something else that one before them has led to.
    held: [bool; MOST],
}

impl Acts {
    /// Begins a life with some acts in a game with frames of some seconds.
    pub fn new(acts: &[Act], dice: &mut Dice, beat: f64) -> Self {
        assert!(acts.len() <= MOST, "a bot has too many acts");
        let mut begin = |act: &Act| Due::new(*act, Dice(dice.fine().to_bits()), beat);
        Self {
            all: from_fn(|number| acts.get(number).map(&mut begin)),
            pace: 1.0,
            is_paced: false,
            lift: 1.0,
            slowed: f64::INFINITY,
            slowness: Delay::default(),
            asks: Vec::new(),
            life: 1,
            is_dead: false,
            last: None,
            held: [false; MOST],
        }
    }

    /// Lets something happen because of an act, and returns which of the others have waited until now. All that something else has already led to come after what comes of this, because
    /// the game goes through the events for one thing after the other, and through those for the new one within that (0x140873730).
    pub(super) fn hear_within(&mut self, cue: Cue, now: f64) -> [bool; MOST] {
        let waits = from_fn(|number| {
            let due = self.all[number].as_ref().filter(|due| due.is_called(now));
            self.held[number] || due.is_some_and(|due| due.act.cue != cue && !due.recalls(cue))
        });
        self.hear(cue, now);
        std::mem::replace(&mut self.held, waits)
    }

    /// Lets the others go on that have waited since then.
    pub(super) fn let_go(&mut self, held: [bool; MOST]) {
        self.held = held;
    }

    /// Returns those that something other than a timer has led to until a moment and that do not wait for others, with their numbers.
    fn called(&self, now: f64) -> impl Iterator<Item = (usize, &Due)> {
        let all = self.all.iter().zip(self.held).enumerate();
        all.filter_map(move |(number, (due, is_held))| {
            let due = due.as_ref().filter(|due| !is_held && due.is_called(now))?;
            Some((number, due))
        })
    }

    /// Goes on answering to what the events with the same numbers have answered to in so many earlier lives.
    pub fn keep(&mut self, heard: Heard, lives: u32) {
        self.life = lives + 1;
        let all = self.all.iter_mut().zip(heard);
        for (due, heard) in all.filter_map(|(due, heard)| Some((due.as_mut()?, heard))) {
            due.heard = heard;
        }
    }

    /// Lets what its events have stopped before this life go on when the times for that are over.
    pub fn await_all(&mut self, resumes: [f64; MOST]) {
        for (due, resumes) in self.all.iter_mut().zip(resumes) {
            if let Some(due) = due {
                due.resumes = resumes;
                if resumes < f64::INFINITY {
                    due.rest.begin_anew(resumes);
                }
            }
        }
    }

    /// Lets the timers go on that run since an earlier life and end at these moments. A new timer of the same act takes the place of the old one
    /// (AB_M_BOT 88727).
    pub fn await_ticks(&mut self, ticks: [f64; MOST]) {
        for (due, tick) in self.all.iter_mut().zip(ticks) {
            if let Some(due) = due
                .as_mut()
                .filter(|due| !matches!(due.act.cue, Cue::Timer(_)))
            {
                due.tick = tick;
            }
        }
    }

    /// Lets it answer only to what earlier lives have bound, and lets their timers that still run end at these moments, because nothing has begun its events in this
    /// life.
    pub fn unbind(&mut self, ticks: [f64; MOST]) {
        for (due, tick) in self.all.iter_mut().zip(ticks) {
            if let Some(due) = due {
                (due.act.cue, due.next, due.tick) = (Cue::Never, f64::INFINITY, tick);
            }
        }
    }

    /// Returns when the timers end that run on after its death, or all of them if it still lives.
    pub fn ticks(&self) -> [f64; MOST] {
        let ends = |due: &Due| if self.is_dead { due.tick } else { due.end() };
        from_fn(|number| self.all[number].as_ref().map_or(f64::INFINITY, ends))
    }

    /// Lets the timer of one of its acts go on after that has ended the life. The game sets it only after all that the act does, so also after the
    /// death has ended all timers (AB_M_BOT 95747, 25173 and then 88667).
    pub fn wind(&mut self, number: usize, now: f64) {
        if let Some(due) = &mut self.all[number] {
            due.wind(now);
        }
    }

    /// Returns when the bot moves again after each of its events has stopped it.
    pub fn resumes(&self) -> [f64; MOST] {
        from_fn(|number| {
            self.all[number]
                .as_ref()
                .map_or(f64::INFINITY, |due| due.resumes)
        })
    }

    /// Returns its speed as a multiple of its own one if something has set it.
    pub fn paced(&self) -> Option<f64> {
        self.is_paced.then_some(self.pace)
    }

    /// Tells how often what it has asked for until now ends the life of a bot with so much health, of which something can take some away, and with so much of it at most.
    pub fn deaths(&self, is_mortal: bool, health: f64, most: f64) -> usize {
        let (mut left, mut count) = (health, 0);
        for wish in self.asks.iter().rev() {
            let ends = match wish.ask {
                Ask::Vanish => true,
                Ask::Mend if is_mortal => {
                    left = mended(left, wish.power, most);
                    left <= 0.0
                }
                _ => false,
            };
            count += usize::from(ends);
        }
        count
    }

    /// Falls because of the act with a number, if it is one of these, in the middle of what that does: it gets its own speed again, and all delays and timers end. The
    /// others that have heard of the same thing still come, and the delay after a touch only begins after that (`Disable Bot` 636 and 1431, 28830, 0x140873730).
    pub fn fall(&mut self, last: Option<usize>, now: f64) {
        self.is_dead = true;
        self.recover();
        (self.slowed, self.slowness) = (f64::INFINITY, Delay::default());
        for (number, due) in self.all.iter_mut().enumerate() {
            let Some(due) = due else { continue };
            (due.rest, due.spawn, due.late) =
                (Delay::default(), Delay::default(), Delay::default());
            if last != Some(number) {
                due.touch = Delay::default();
            }
            if matches!(due.act.cue, Cue::Timer(_)) || due.next > now {
                due.next = f64::INFINITY;
            }
            if due.again > now {
                due.again = f64::INFINITY;
            }
            (due.resumes, due.tick) = (f64::INFINITY, f64::INFINITY);
        }
    }

    /// Returns the number of the act that has just come, if one has.
    pub fn last(&self) -> Option<usize> {
        self.last
    }

    /// Returns the delays after a touch, which open the gate for the next one also in a later life.
    pub fn touches(&self) -> [Delay; MOST] {
        from_fn(|number| {
            self.all[number].as_ref().map_or(Delay::default(), |due| {
                if due.touch.waits() {
                    due.touch
                } else {
                    due.late
                }
            })
        })
    }

    /// Goes on with the delays after a touch of the last life. A new touch comes at once, but the gate that it closes opens with these (28830).
    pub fn await_touches(&mut self, touches: [Delay; MOST]) {
        for (due, touch) in self.all.iter_mut().zip(touches) {
            due.iter_mut().for_each(|due| due.late = touch);
        }
    }

    /// Dies: what its game has done in the middle of an event before counts, and else it falls now. After that come its events for that (`Disable Bot` 1510 in
    /// `AB_M_BOT`).
    pub fn die(&mut self) {
        for due in self.all.iter_mut().flatten() {
            (due.next, due.again) = (f64::INFINITY, f64::INFINITY);
        }
        self.asks.retain(|wish| wish.timer.is_none());
    }

    /// Returns what its events have answered to until now and go on answering to in its next life. A death takes away some of that.
    pub fn heard(&self) -> Heard {
        from_fn(|number| {
            let due = self.all[number].as_ref();
            from_fn(|place| {
                let cue = BOUND[place];
                let due = due.filter(|_| !self.is_dead || KEPT.contains(&cue));
                let due = due.filter(|due| due.heard[place] > 0 || due.act.cue == cue);
                due.map_or(0, |due| due.since(cue, self.life))
            })
        })
    }

    /// Returns how many lives the bot has had.
    pub fn lives(&self) -> u32 {
        self.life
    }

    /// Returns the next event after another one that notices a death: since which life it does that, and its number. The game has bound them in this order, those of
    /// the first life before the spawner, and all others after that (AB_M_BOT 5485, then `AI_Spawner_Manager` L172).
    pub fn mourner(&self, last: (u32, usize), is_early: bool) -> Option<(u32, usize)> {
        let all = self
            .all
            .iter()
            .enumerate()
            .filter_map(|(number, due)| Some((number, due.as_ref()?)));
        let mourners = all
            .filter(|(_, due)| due.mourns())
            .map(|(number, due)| (due.since(Cue::Death, self.life), number));
        mourners
            .filter(|next| (next.0 == 1) == is_early && *next > last)
            .min()
    }

    /// Tells the event with a number that it has died.
    pub fn mourn(&mut self, (since, number): (u32, usize), now: f64) {
        if let Some(due) = &mut self.all[number] {
            due.hear(Cue::Death, now, since);
        }
    }

    /// Tells whether the bot dies once more because of the event with a number for its death, which has just come and takes its life. That is always so if all deaths that come
    /// of one end sooner or later. If they need not, it is only so as often as in those that do, because the game does not get through the others: it has no limit for them, and
    /// closes (0x14151fbc0 and 0x14150d840 count no calls).
    pub fn dies_again(&mut self, number: usize, is_mortal: bool) -> bool {
        let ends = self.ending_deaths(is_mortal);
        let Some(due) = self.all[number].as_mut().filter(|_| ends > 0.0) else {
            return false;
        };
        let chance = due.deadliness(is_mortal);
        ends >= 1.0 || due.dice.fine() < ends / (1.0 - chance * (1.0 - ends))
    }

    /// Returns which share of all deaths ends sooner or later, although the events for a death can each lead to one more with all of these events. A death ends if each of them
    /// does not come, or leads to one that ends. So this is the least number that is the product of `1 - chance + chance * number` over all of them, which Newton's method
    /// comes to from below (docs/app.md).
    fn ending_deaths(&self, is_mortal: bool) -> f64 {
        let chances = || self.mourners().map(|due| due.deadliness(is_mortal));
        if chances().any(|chance| chance >= 1.0) {
            return 0.0;
        }
        if chances().sum::<f64>() <= 1.0 {
            return 1.0;
        }
        let mut share = 0.0;
        loop {
            let ends = |chance: f64| 1.0 - chance * (1.0 - share);
            let all: f64 = chances().map(ends).product();
            let slope = all * chances().map(|chance| chance / ends(chance)).sum::<f64>();
            let next = share + (all - share) / (1.0 - slope);
            if !(next > share && next < 1.0) {
                return share;
            }
            share = next;
        }
    }

    /// Tells whether one of its events for its death always ends the run, once the time of that is over (`T_HUD` 28127).
    pub fn always_ends(&self) -> bool {
        self.mourners().any(|due| match due.act.deed {
            Deed::Ask(Ask::End, _) => due.act.chance >= 1.0,
            Deed::Ask(Ask::Penalty, power) => {
                due.act.chance >= 1.0 && power.min.min(power.max) >= 0.0
            }
            _ => false,
        })
    }

    /// Returns its events for its death.
    fn mourners(&self) -> impl Iterator<Item = &Due> {
        self.all.iter().flatten().filter(|due| due.mourns())
    }

    /// Gets a multiple of its speed for a time after a hit. A new hit begins that time anew (AB_M_BOT `Apply Slow` 96809).
    pub fn slow(&mut self, [pace, time]: [f64; 2], now: f64) {
        self.go_at(pace);
        self.slowed = now + time;
        self.slowness.begin_anew(time);
    }

    /// Tells whether a hit still changes its speed.
    pub fn is_slowed(&self) -> bool {
        self.slowed < f64::INFINITY
    }

    /// Asks for something with a strength.
    pub fn ask(&mut self, ask: Ask, power: f64) {
        let wish = Wish {
            ask,
            power,
            timer: None,
        };
        self.asks.insert(0, wish);
    }

    /// Takes the first thing that it has asked for without a timer.
    pub fn asked(&mut self) -> Option<Wish> {
        let place = self.asks.iter().rposition(|wish| wish.timer.is_none())?;
        Some(self.asks.remove(place))
    }

    /// Returns for how many things it has asked that nobody has taken yet.
    pub fn asks(&self) -> usize {
        self.asks.len()
    }

    /// Takes the last thing for which it has asked, if there are more than so many.
    pub fn asked_after(&mut self, count: usize) -> Option<Wish> {
        (self.asks.len() > count).then(|| self.asks.remove(0))
    }

    /// Takes the first thing that it has asked for because of the timer of the act with a number.
    pub fn rung(&mut self, number: usize) -> Option<Wish> {
        let place = self
            .asks
            .iter()
            .rposition(|wish| wish.timer == Some(number))?;
        Some(self.asks.remove(place))
    }

    /// Tells whether something other than a timer has led to one of them until a moment.
    pub fn is_called(&self, now: f64) -> bool {
        self.called(now).next().is_some()
    }

    /// Tells whether there are none that ever do something.
    pub fn is_empty(&self) -> bool {
        self.all.iter().flatten().all(Due::is_silent)
    }

    /// Tells it that something has happened. A dead bot only hears what its game does not unbind at a death (`Unbind All Events Bindings` in `AB_M_BOT`).
    pub fn hear(&mut self, cue: Cue, now: f64) {
        if self.is_dead && !KEPT.contains(&cue) {
            return;
        }
        let life = self.life;
        for due in self.all.iter_mut().flatten() {
            due.hear(cue, now, due.since(cue, life));
        }
    }

    /// Returns when the timers of its acts end, also those that run on since earlier lives.
    pub fn ends(&self) -> [f64; MOST] {
        from_fn(|number| self.all[number].as_ref().map_or(f64::INFINITY, Due::end))
    }

    /// Tells which of its delays wait, and since when: those after which each of its acts lets the bot move again and that after a hit, those of a spawn, and those after a touch, also of
    /// the last life.
    pub(super) fn delayed(&self) -> ([Since; MOST + 1], [Since; MOST], [Since; MOST]) {
        let waits =
            |delay: fn(&Due) -> Since| from_fn(|number| self.all[number].as_ref().and_then(delay));
        let rests: [Since; MOST] = waits(|due| due.rest.since());
        let rests = from_fn(|number| {
            rests
                .get(number)
                .copied()
                .unwrap_or_else(|| self.slowness.since())
        });
        let touches = waits(|due| due.touch.since().or(due.late.since()));
        (rests, waits(|due| due.spawn.since()), touches)
    }

    /// Lets a frame pass for these delays, and tells which of them are over. Those after a touch only let the same event come again.
    pub(super) fn count_down(
        &mut self,
        frame: f64,
    ) -> ([bool; MOST + 1], [bool; MOST], [bool; MOST]) {
        let mut over = |delay: fn(&mut Due) -> &mut Delay| {
            from_fn(|number| {
                self.all[number]
                    .as_mut()
                    .is_some_and(|due| delay(due).pass(frame))
            })
        };
        let rests: [bool; MOST] = over(|due| &mut due.rest);
        let late: [bool; MOST] = over(|due| &mut due.late);
        let (spawns, touches): (_, [bool; MOST]) =
            (over(|due| &mut due.spawn), over(|due| &mut due.touch));
        let touches = from_fn(|number| touches[number] || late[number]);
        let rests = from_fn(|number| {
            rests
                .get(number)
                .copied()
                .unwrap_or_else(|| self.slowness.pass(frame))
        });
        (rests, spawns, touches)
    }

    /// Forgets some of these delays, as if they had never begun. What has stopped the bot does so for good then.
    pub(super) fn halt(
        &mut self,
        (rests, spawns, touches): ([bool; MOST + 1], [bool; MOST], [bool; MOST]),
    ) {
        for (number, due) in self.all.iter_mut().enumerate() {
            let Some(due) = due else { continue };
            if rests[number] {
                (due.rest, due.resumes) = (Delay::default(), f64::INFINITY);
            }
            if spawns[number] {
                due.spawn = Delay::default();
            }
            if touches[number] {
                due.touch = Delay::default();
            }
        }
        if rests[MOST] {
            (self.slowness, self.slowed) = (Delay::default(), f64::INFINITY);
        }
    }

    /// Lets the act with a number come at a moment that answers to a spawn.
    pub(super) fn begin(&mut self, number: usize, now: f64) {
        self.all[number].iter_mut().for_each(|due| due.next = now);
    }

    /// Lets the bot move with its own speed again after one of these delays.
    pub(super) fn go_on(&mut self, number: usize) {
        match self.all.get_mut(number) {
            Some(due) => due.iter_mut().for_each(|due| due.resumes = f64::INFINITY),
            None => self.slowed = f64::INFINITY,
        }
        self.go_at(1.0);
    }

    /// Takes the next thing that the bot does until a moment because of anything but a timer, if there is one. What is bound for longer comes first. It may stand on a
    /// floor, and has some room above its body.
    pub fn next(&mut self, now: f64, stands: bool, above: f64) -> Option<Done> {
        let (number, _) = self
            .called(now)
            .min_by_key(|(number, due)| (due.turn, *number))?;
        self.last = Some(number);
        let done = self.act(number, None, stands, above);
        self.all[number].iter_mut().for_each(|due| due.go_on(now));
        Some(self.note(number, done, now))
    }

    /// Does what the timer of the act with a number wants, if it has ended before a moment.
    pub fn ring(&mut self, number: usize, now: f64, stands: bool, above: f64) -> Option<Done> {
        self.all[number].as_ref().filter(|due| due.end() < now)?;
        self.last = Some(number);
        let done = self.act(number, Some(number), stands, above);
        self.all[number].iter_mut().for_each(|due| due.ring(now));
        Some(self.note(number, done, now))
    }

    /// Lets chance decide whether the act with a number does anything, and returns what that is. It asks because of the timer with a number, or of something else.
    fn act(&mut self, number: usize, timer: Option<usize>, stands: bool, above: f64) -> Done {
        let Some(due) = &mut self.all[number] else {
            return Done::Nothing;
        };
        let dice = &mut due.dice;
        let is_lucky = dice.chance(due.act.chance);
        match due.act.deed {
            _ if !is_lucky => Done::Nothing,
            Deed::Nothing => Done::Nothing,
            Deed::Push { in_air, .. } if !stands && !in_air => Done::Nothing,
            Deed::Push { room, .. } if above < room => Done::Nothing,
            Deed::Push { speed, .. } => Done::Push(dice.within(speed)),
            Deed::Glide(way) => Done::Glide(dice.within(way)),
            Deed::Turn(axis) => Done::Turn(axis),
            Deed::Pace(factor) => Done::Pace(dice.within(factor)),
            Deed::Lift(factor) => Done::Lift(dice.within(factor)),
            Deed::Stop(time) => Done::Stop(dice.within(time)),
            Deed::Ask(ask, power) => {
                let power = dice.within(power);
                self.asks.insert(0, Wish { ask, power, timer });
                Done::Nothing
            }
        }
    }

    /// Notes what the act with a number has done at a moment.
    fn note(&mut self, number: usize, done: Done, now: f64) -> Done {
        if let (Done::Stop(time), Some(due)) = (done, &mut self.all[number]) {
            due.resumes = now + time;
            due.rest.begin_anew(time);
        }
        self.is_paced |= matches!(done, Done::Pace(_) | Done::Stop(_));
        self.change(done);
        done
    }

    /// Changes the speeds of the bot if it does that now.
    fn change(&mut self, done: Done) {
        match done {
            Done::Pace(factor) => self.pace = factor,
            Done::Lift(factor) => self.lift = factor,
            Done::Stop(_) => self.pace = 0.0,
            Done::Push(_) | Done::Glide(_) | Done::Turn(_) | Done::Nothing => {}
        }
    }

    /// Gives the bot a multiple of its speed until something else changes that.
    pub fn go_at(&mut self, pace: f64) {
        self.pace = pace;
        self.is_paced = true;
    }

    /// Gives the bot its own speed again.
    pub fn recover(&mut self) {
        self.pace = 1.0;
        self.is_paced = false;
    }

    /// Returns its speed as a multiple of its own one, with that of the way in which it crouches or stands. The last change
    /// of both counts (docs/porting-followup.md, C-066). It can be below 0, which only a flight that takes a part of its speed changes.
    pub fn speed(&self, crouched: f64) -> f64 {
        if self.is_paced { self.pace } else { crouched }
    }
}

#[cfg(test)]
mod tests;
