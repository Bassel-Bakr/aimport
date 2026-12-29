//! Whom a bot looks at (0x14102f050, 0x14102ed00, 0x14103b710, 0x1433c31f0 and 0x141038ae0 in KovaaKs, docs/porting-followup.md,
//! C-108).
//!
//! What it decides is in `constants/kovaaks/targets.json`. The code goes over the characters, in the order in which they are in the
//! game.

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

use crate::zones::pilot::places;
use logic::{Ledger, Memory, Program, Rule};
use physics::heights::dice::Dice;
use serde::Deserialize;

/// The names of what a bot knows about itself, in the order of [`Own::values`].
const OWN: [&str; 4] = ["is_alive", "is_hidden", "has_team", "leads"];

/// The names of what it knows about its target.
const TARGET: [&str; 4] = [
    "has_target",
    "target.lives",
    "target.is_free",
    "target.is_mate",
];

/// The names of what it knows about somebody, in the order of [`Other::values`].
const OTHER: [&str; 7] = [
    "other.is_self",
    "other.is_mate",
    "other.lives",
    "other.is_hidden",
    "other.is_targetable",
    "other.away",
    "other.is_seen",
];

/// The rules by which bots of a game choose their targets, and the names in them that the simulation uses.
#[derive(Debug, Deserialize)]
#[serde(try_from = "Program")]
pub struct Choosing {
    /// All rules.
    program: Program,
    /// What other settings do, and what a new life does.
    begins: [Rule; 2],
    /// What says whether it sees somebody, and whether it wants somebody as its target.
    looks: [Rule; 2],
    /// What says whom it finds through walls, and whom it follows without any enemy.
    draws: [Rule; 2],
    /// What happens in each frame.
    frame: Rule,
    /// Where its settings are: whether it does not aim, and whether it looks through walls.
    settings: [usize; 2],
    /// Where the things are that it knows about itself.
    own: [usize; OWN.len()],
    /// Where the things are that it knows about its target.
    target: [usize; TARGET.len()],
    /// Where the things are that it knows about somebody.
    other: [usize; OTHER.len()],
    /// The numbers of what the rules tell: it looks at everybody, looks for somebody through walls or in its team, counts somebody for
    /// that, takes somebody, and loses its target.
    tells: [usize; 6],
}

/// See [`Choosing::tells`].
#[derive(Debug, Clone, Copy)]
enum Tell {
    /// It looks at everybody.
    Look,
    /// It looks for somebody through walls.
    Search,
    /// It looks for somebody in its team.
    Rally,
    /// Somebody is one of those that it looks for.
    Count,
    /// It takes somebody as its target.
    Take,
    /// It loses its target.
    Lose,
}

impl TryFrom<Program> for Choosing {
    type Error = String;

    /// Finds the names that the simulation uses.
    fn try_from(program: Program) -> Result<Self, String> {
        let rule = |name: &str| program.rule(name);
        let mut tells = [0; 6];
        for (tell, name) in tells
            .iter_mut()
            .zip(["look", "search", "rally", "count", "take", "lose"])
        {
            *tell = program.tell(name)?;
        }
        Ok(Self {
            begins: [rule("load")?, rule("begin")?],
            looks: [rule("notice")?, rule("meet")?],
            draws: [rule("find")?, rule("follow")?],
            frame: rule("frame")?,
            settings: places(&program, ["no_aiming", "sees_through"])?,
            own: places(&program, OWN)?,
            target: places(&program, TARGET)?,
            other: places(&program, OTHER)?,
            tells,
            program,
        })
    }
}

/// What a bot knows about itself when it chooses a target.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Own {
    /// Whether it lives.
    pub is_alive: bool,
    /// Whether nobody sees it.
    pub is_hidden: bool,
    /// Whether it is in a team.
    pub has_team: bool,
    /// Whether it has a waypoint and does not follow anybody instead.
    pub leads: bool,
}

impl Own {
    /// Returns the values with the names of [`OWN`].
    fn values(self) -> [f64; OWN.len()] {
        [self.is_alive, self.is_hidden, self.has_team, self.leads].map(f64::from)
    }
}

/// What a bot knows about somebody when it chooses a target.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Other {
    /// Whether that is itself.
    pub is_self: bool,
    /// Whether both are in the same team.
    pub is_mate: bool,
    /// Whether that one lives.
    pub lives: bool,
    /// Whether nobody sees that one.
    pub is_hidden: bool,
    /// Whether that one can be a target.
    pub is_targetable: bool,
    /// How far away that one is.
    pub away: f64,
    /// Whether the bot sees that one.
    pub is_seen: bool,
}

impl Other {
    /// Returns the values with the names of [`OTHER`].
    fn values(self) -> [f64; OTHER.len()] {
        let is = f64::from;
        [
            is(self.is_self),
            is(self.is_mate),
            is(self.lives),
            is(self.is_hidden),
            is(self.is_targetable),
            self.away,
            is(self.is_seen),
        ]
    }
}

/// The characters around a bot.
pub trait Company {
    /// Returns how many there are, with itself.
    fn count(&self) -> usize;

    /// Returns what it knows about itself.
    fn own(&self) -> Own;

    /// Returns what it knows about somebody.
    fn other(&self, index: usize) -> Other;

    /// Tells whether nothing is between its middle and that of its target.
    fn is_free(&self, index: usize) -> bool;

    /// Lets it aim at a new target, also if that is the same one again.
    fn take(&mut self, index: usize, dice: &mut Dice);
}

/// Who chooses the targets of a bot.
#[derive(Debug, Clone)]
pub struct Seeker {
    /// The rules.
    choosing: &'static Choosing,
    /// What it remembers for them.
    memory: Memory,
    /// Whether it looks around, which a new one does not do yet.
    looks: bool,
    /// Its target, if it has one.
    pub target: Option<usize>,
    /// Whose shots it hears, by the numbers of the characters. That is its target, and also each one that died as its target and has not
    /// been one again since (0x14102ed00).
    hears: Vec<bool>,
}

/// What a frame did with the target of a bot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// It has the same one as before, or none.
    Same,
    /// It has a new one.
    New,
    /// It has lost it, because it is dead.
    Lost,
}

impl Seeker {
    /// Returns who chooses the targets of a new bot among this many characters, and writes its timers down in a list.
    pub fn new(choosing: &'static Choosing, ledger: Ledger, count: usize) -> Self {
        let mut memory = choosing.program.memory();
        memory.write_to(ledger);
        let mut hears = Vec::new();
        hears.resize(count, false);
        Self {
            choosing,
            memory,
            looks: false,
            target: None,
            hears,
        }
    }

    /// Takes the settings of a bot: whether it does not aim, and whether it looks through walls (0x141032c70). What it looks at begins
    /// anew if it aims now, but did not before, or the other way around.
    pub fn load(
        &mut self,
        [no_aiming, sees_through]: [bool; 2],
        company: &mut impl Company,
        now: f64,
        dice: &mut Dice,
    ) {
        let [no_aim, through] = self.choosing.settings;
        let has_changed = self.looks == no_aiming;
        self.looks = !no_aiming;
        self.memory.set(no_aim, f64::from(no_aiming));
        self.memory.set(through, f64::from(sees_through));
        let [load, begin] = self.choosing.begins;
        self.run(load, company, now, dice);
        if has_changed {
            self.run(begin, company, now, dice);
        }
    }

    /// Begins to look around, as it does each time that it appears (0x140d3fd20).
    pub fn begin(&mut self, company: &mut impl Company, now: f64, dice: &mut Dice) {
        let [_, begin] = self.choosing.begins;
        self.run(begin, company, now, dice);
    }

    /// Runs one of its timers.
    pub fn wake(&mut self, timer: usize, company: &mut impl Company, now: f64, dice: &mut Dice) {
        self.know(company);
        let program = &self.choosing.program;
        program.wake_up(timer, &mut self.memory, now, &mut || dice.roll());
        self.settle(company, now, dice);
    }

    /// Meets somebody whom it could take as its target, such as one that has hit it (0x14102f050).
    pub fn meet(&mut self, index: usize, company: &mut impl Company, now: f64, dice: &mut Dice) {
        let [_, meet] = self.choosing.looks;
        self.ask(meet, index, company, now, dice);
    }

    /// Lives for a frame, in which it follows somebody of its team if it has no target.
    pub fn frame(&mut self, company: &mut impl Company, now: f64, dice: &mut Dice) -> Outcome {
        let had_target = self.target.is_some();
        self.run(self.choosing.frame, company, now, dice);
        match (had_target, self.target.is_some()) {
            (true, false) => Outcome::Lost,
            (false, true) => Outcome::New,
            _ => Outcome::Same,
        }
    }

    /// Takes what it knows about itself and its target.
    fn know(&mut self, company: &impl Company) {
        let target = self.target.map(|index| (index, company.other(index)));
        let is_mate = target.is_some_and(|(_, target)| target.is_mate);
        let values = [
            target.is_some(),
            target.is_some_and(|(_, target)| target.lives),
            target.is_some_and(|(index, _)| company.is_free(index)),
            is_mate,
        ];
        let own = self.choosing.own.into_iter().zip(company.own().values());
        let target = self.choosing.target.into_iter().zip(values.map(f64::from));
        for (place, value) in own.chain(target) {
            self.memory.set(place, value);
        }
    }

    /// Runs a rule and does what it tells.
    fn run(&mut self, rule: Rule, company: &mut impl Company, now: f64, dice: &mut Dice) {
        self.know(company);
        let program = &self.choosing.program;
        program.run(rule, &mut self.memory, now, &mut || dice.roll());
        self.settle(company, now, dice);
    }

    /// Tells whether the last run of the rules told something.
    fn has(&self, tell: Tell) -> bool {
        self.memory.has_told(self.choosing.tells[tell as usize])
    }

    /// Does what the last run of the rules told.
    fn settle(&mut self, company: &mut impl Company, now: f64, dice: &mut Dice) {
        let ([notice, meet], [find, follow]) = (self.choosing.looks, self.choosing.draws);
        if self.has(Tell::Lose) {
            self.target = None;
        } else if self.has(Tell::Look) {
            for index in 0..company.count() {
                self.ask(notice, index, company, now, dice);
            }
        } else if self.has(Tell::Search) {
            if let Some(index) = self.draw(find, company, now, dice) {
                self.ask(meet, index, company, now, dice);
            }
        } else if self.has(Tell::Rally)
            && let Some(index) = self.draw(follow, company, now, dice)
        {
            self.take(index, company, dice);
        }
    }

    /// Asks a rule about somebody, whom it takes as its target if the rule says so.
    fn ask(
        &mut self,
        rule: Rule,
        index: usize,
        company: &mut impl Company,
        now: f64,
        dice: &mut Dice,
    ) {
        self.know(company);
        self.look_at(rule, index, company, now, dice);
        if self.has(Tell::Take) {
            self.take(index, company, dice);
        }
    }

    /// Runs a rule about somebody.
    fn look_at(
        &mut self,
        rule: Rule,
        index: usize,
        company: &impl Company,
        now: f64,
        dice: &mut Dice,
    ) {
        let values = company.other(index).values();
        for (place, value) in self.choosing.other.into_iter().zip(values) {
            self.memory.set(place, value);
        }
        let program = &self.choosing.program;
        program.run(rule, &mut self.memory, now, &mut || dice.roll());
    }

    /// Forgets its target and does not hear its shots any more, as it does when it appears (0x14102b3b0).
    pub fn forget(&mut self) {
        if let Some(target) = self.target.take() {
            self.hears[target] = false;
        }
    }

    /// Tells whether it hears the shots of somebody.
    pub fn hears(&self, index: usize) -> bool {
        self.hears[index]
    }

    /// Takes a target, whose shots it hears from now on instead of those of the last one.
    fn take(&mut self, index: usize, company: &mut impl Company, dice: &mut Dice) {
        self.forget();
        self.target = Some(index);
        self.hears[index] = true;
        company.take(index, dice);
    }

    /// Returns one of those that a rule counts, each with the same chance.
    fn draw(
        &mut self,
        rule: Rule,
        company: &impl Company,
        now: f64,
        dice: &mut Dice,
    ) -> Option<usize> {
        let count = (0..company.count())
            .filter(|index| self.counts(rule, *index, company, now, dice))
            .count();
        let drawn = (count > 0).then(|| dice.pick(count))?;
        (0..company.count())
            .filter(|index| self.counts(rule, *index, company, now, dice))
            .nth(drawn)
    }

    /// Tells whether a rule counts somebody.
    fn counts(
        &mut self,
        rule: Rule,
        index: usize,
        company: &impl Company,
        now: f64,
        dice: &mut Dice,
    ) -> bool {
        self.look_at(rule, index, company, now, dice);
        self.has(Tell::Count)
    }
}
