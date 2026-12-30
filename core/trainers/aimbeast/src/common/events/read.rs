//! Reads the events of a bot. Each feature takes those out of the list that it knows.

use crate::common::events::write::NewEvent;
use crate::file::files::Profile;
use contracts::scenario::Sourced;
use contracts::scenario::profiles::Range;

/// Most events that a bot has.
const MOST: usize = 5;

/// What starts an event at the end of each blink.
pub(crate) const ON_BLINK: &str = "ON BLINK";

/// Something that happens to a bot.
pub(crate) struct Event {
    /// What starts it.
    pub(crate) trigger: String,
    /// What it does.
    pub(crate) effect: String,
    /// Whether the file has both of these in capitals, as the game does.
    pub(crate) is_exact: [bool; 2],
    /// Time between two decisions of a timer.
    pub(crate) interval: Range,
    /// Chance of each decision.
    pub chance: f64,
    /// Strength, which may be negative. Every value between both is equally
    /// likely.
    pub(crate) power: Range,
}

impl Event {
    /// Reads the event with a number.
    fn read(bot: &Profile, number: usize) -> Self {
        let key = |name: &str| format!("Event{name}_{number}");
        let power = bot.signed(&key("PowerMin"));
        let is_random = bot.flag(&format!("{}?", key("IsRandomized")));
        let written = ["Trigger", "Triggered"].map(|name| bot.text(&key(name)));
        let [trigger, effect] = [0, 1].map(|place| written[place].to_ascii_uppercase());
        Self {
            is_exact: [*written[0] == *trigger, *written[1] == *effect],
            trigger,
            effect,
            interval: bot.switched_range(
                &format!("{}?", key("RandomizeInterval")),
                &key("Interval"),
                &key("IntervalMax"),
            ),
            chance: bot.number(&key("Chance")).min(1.0),
            power: if !is_random {
                Range::new(power, power)
            } else if bot.is_exact() {
                bot.signed_range(&key("PowerMin"), &key("PowerMax"))
            } else {
                Range::new(power, bot.signed(&key("PowerMax")))
            },
        }
    }

    /// Tells whether an event has these names for what starts it and what it does.
    pub fn is(&self, [trigger, effect]: [&str; 2]) -> bool {
        self.trigger == trigger && self.effect == effect
    }

    /// Tells whether this starts an event.
    pub fn starts_with(&self, trigger: &str) -> bool {
        self.trigger == trigger
    }

    /// Tells whether an event does this.
    pub fn does(&self, effect: &str) -> bool {
        self.effect == effect
    }

    /// Tells whether an event does exactly what a new one does.
    pub fn is_same(&self, other: &NewEvent) -> bool {
        self.is(other.names) && self.chance == other.chance && other.power == Some(self.power)
    }

    /// Returns the strength of an event with these names, if that is upwards and always the same.
    pub fn power_of(&self, names: [&str; 2]) -> Option<f64> {
        let Range { min, max } = self.powers_of(names)?;
        (min == max).then_some(min)
    }

    /// Returns the strengths of an event with these names, if they are upwards.
    pub fn powers_of(&self, names: [&str; 2]) -> Option<Range> {
        let Range { min, max } = self.power;
        (self.is(names) && min >= 0.0 && max > 0.0).then_some(self.power)
    }

    /// Returns the time from one event to the next and the power, if a timer brings the event with
    /// these names. The mean time takes the chance into account.
    pub fn timed(&self, names: [&str; 2]) -> Option<(Range, Range)> {
        let Range { min, .. } = self.interval;
        let pause = Range::new(min, 2.0 * self.interval.mean() / self.chance - min);
        (self.is(names) && self.chance > 0.0).then_some((pause, self.power))
    }

    /// Wraps a value that the event of a bot decides, with the event as its source.
    pub fn sourced<T>(&self, bot: &Profile, value: T) -> Sourced<T> {
        Sourced {
            value,
            sources: vec![format!("{}: {}, {}", bot.source, self.trigger, self.effect)],
            caveats: Vec::new(),
        }
    }

    /// Tells whether only a chance decides when the event comes, or which way it moves a bot.
    pub(crate) fn is_random(&self) -> bool {
        self.chance < 1.0 || self.power.min != self.power.max
    }

    /// Returns the longest way up and the longest way down.
    pub(crate) fn reach(&self) -> [f64; 2] {
        [self.power.max, -self.power.min].map(|power| power.max(0.0))
    }
}

/// Reads the events of a bot.
pub(crate) fn events(bot: &Profile) -> Vec<Event> {
    let count = bot.number("EventsCount").round() as usize;
    let count = if bot.flag("EnableEvents?") { count } else { 0 };
    all(bot).take(count).collect()
}

/// Reads all events of a bot, also those that do not count.
pub(crate) fn all(bot: &Profile) -> impl Iterator<Item = Event> {
    (1..=MOST).map(|number| Event::read(bot, number))
}

/// Takes the first event out of a list that has some value, and returns that.
pub(crate) fn take<T>(events: &mut Vec<Event>, get: impl Fn(&Event) -> Option<T>) -> Option<T> {
    let mut values = events.iter().map(get).enumerate();
    let (index, value) = values.find_map(|(index, value)| Some((index, value?)))?;
    events.remove(index);
    Some(value)
}
