//! What somebody can choose where a game has nothing that does the same (docs/porting-followup.md, C-123).

#[cfg(test)]
mod tests;

/// A reason why a conversion cannot be the same, with one way that is recommended and one other.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Choice {
    /// Nobody can fly: a recording leads the player ahead, or the player does that.
    Carried,
    /// No scenario can put the camera above the player: the player touches bots, or floats there and shoots down.
    Touch,
    /// Nothing reacts to the death of a certain bot: doors open when all bots in front of them are dead, or are open from the begin.
    Doors,
    /// Own shots never push the player: the button for shooting leaps, or the key for jumping.
    Leap,
    /// Bots repeat recorded movement: they do, or they move at random with similar times.
    Recordings,
}

impl Choice {
    /// All of them.
    pub const ALL: [Self; 5] = [
        Self::Carried,
        Self::Touch,
        Self::Doors,
        Self::Leap,
        Self::Recordings,
    ];

    /// Returns its short name, which stays the same in all versions.
    pub fn key(self) -> &'static str {
        match self {
            Self::Carried => "carried",
            Self::Touch => "touch",
            Self::Doors => "doors",
            Self::Leap => "leap",
            Self::Recordings => "recordings",
        }
    }

    /// Tells whether the first way is the one that is recommended.
    pub fn is_recommended(self) -> bool {
        self != Self::Recordings
    }
}

/// What somebody has chosen for each reason. None of them has an effect on another one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Choices([bool; Choice::ALL.len()]);

impl Default for Choices {
    /// Chooses what is recommended.
    fn default() -> Self {
        Self(Choice::ALL.map(Choice::is_recommended))
    }
}

impl Choices {
    /// Tells whether somebody wants the first way.
    pub fn has(self, choice: Choice) -> bool {
        self.0[choice as usize]
    }

    /// Changes one of them.
    #[must_use]
    pub fn with(mut self, choice: Choice, is_on: bool) -> Self {
        self.0[choice as usize] = is_on;
        self
    }

    /// Reads them from numbers with their keys: 1 for the first way, and 0 for the other one. Those that are missing are as recommended.
    pub fn read(number: impl Fn(&str) -> Option<f64>) -> Self {
        let choices = Choice::ALL.into_iter();
        choices.fold(Self::default(), |choices, choice| {
            let is_on = number(choice.key()).map(|number| number != 0.0);
            choices.with(choice, is_on.unwrap_or(choice.is_recommended()))
        })
    }
}
