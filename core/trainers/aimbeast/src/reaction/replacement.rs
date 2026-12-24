//! What a jetpack or jumps need to keep a bot off the floor and the ceiling like the pushes of others.

use crate::common::engine::GRAVITY;
use crate::common::room::Room;
use crate::file::parts::NamedValue;
use crate::file::parts::number;
use crate::reaction::tuning::Wanted;
use contracts::model::profiles::Movement;
use physics::heights::pushed::Lift;
use physics::heights::pushed::Zone;

/// Reason for a bot whose jetpack does the work of the pushes.
const BY_JETPACK: &str = "its jetpack keeps it off the floor and the ceiling instead of the pushes of other bots, so it moves a bit differently there";

/// Reason for a bot whose jumps do the work of the pushes.
const BY_JUMPS: &str = "its jumps keep it off the floor and the ceiling instead of the pushes of other bots, so it moves a bit differently there";

/// Reason for a bot whose fall changes, too, so that it moves more like with the pushes.
const OTHER_FALL: &str = "its gravity and the highest speed of its fall are chosen so that it moves like with those pushes";

/// Reason for a bot whose jumps also change so that it moves more like with the pushes.
const OTHER_JUMPS: &str =
    "the speed and the times of its jumps are chosen so that it moves like with those pushes";

/// How far the jetpack starts from [`Zone::middle`] towards the place where a falling bot turns around
/// as with the pushes. In simulations, going all the way is worse, and so is half of it
/// (docs/porting-followup.md, C-010).
const CORRECTION: f64 = 0.75;

/// What the pushes of all bots mean for one that is kept.
#[derive(Default)]
pub(crate) struct Effect {
    /// Records for what its jetpack does instead.
    pub records: Vec<NamedValue>,
    /// What is lost or differs.
    pub reasons: Vec<&'static str>,
}

impl Effect {
    /// Takes the records of a jetpack or of jumps that do the work of the pushes.
    fn by(lift: Lift, records: Vec<NamedValue>) -> Self {
        let reason = match lift {
            Lift::Jetpack(_) => BY_JETPACK,
            Lift::Jumps { .. } => BY_JUMPS,
        };
        Self {
            records,
            reasons: vec![reason],
        }
    }
}

/// What a jetpack or jumps need to do the work of the pushes.
pub(crate) struct Replacement {
    /// What lifts the bot.
    pub lift: Lift,
    /// Records for how far from the floor it starts, and how far from the ceiling it stops or does not
    /// jump.
    pub clearances: Vec<NamedValue>,
    /// Better settings than those of the bot with these clearances, which have to be searched for.
    pub(crate) wanted: Option<Wanted>,
    /// Whether the fall stays as it is, because something else depends on it.
    pub keeps_fall: bool,
}

impl Replacement {
    /// Returns what the jetpack does, with better settings if there are any.
    pub(crate) fn effect(self) -> Effect {
        let Some(settings) = self.wanted.and_then(|wanted| wanted.find()) else {
            return Effect::by(self.lift, self.clearances);
        };
        let mut effect = Effect::by(self.lift, settings.jetpack_records());
        if settings.jump.is_some() {
            effect.reasons.push(OTHER_JUMPS);
        }
        if !self.keeps_fall {
            effect.records.extend(settings.fall_records());
            effect.reasons.push(OTHER_FALL);
        }
        effect
    }
}

/// What moves a bot up and down between a floor and a ceiling, if its jetpack is strong enough to
/// lift it. Jumps are like one with endless strength that is on for no time.
pub(crate) struct Fall {
    /// Height from the floor to the ceiling.
    pub(crate) room: f64,
    /// Acceleration of its fall.
    pub(crate) gravity: f64,
    /// Highest speed of its fall, if it is limited.
    speed: Option<f64>,
    /// Acceleration of its jetpack upwards while it is on.
    thrust: f64,
    /// Mean acceleration of its jetpack over the time that it is on and off.
    lift: f64,
}

impl Fall {
    /// Takes a bot with what lifts it, the share of time in which a jetpack is on, and its room.
    pub(crate) fn new(movement: &Movement, lift: Lift, share: f64, room: Room) -> Option<Self> {
        let room = room.ceiling? - room.ground?;
        let gravity = movement.gravity * GRAVITY;
        let (thrust, lift) = match lift {
            Lift::Jetpack(jetpack) => (jetpack.acceleration, share * jetpack.acceleration),
            Lift::Jumps { .. } => (f64::INFINITY, 0.0),
        };
        let turns = !movement.floats() && (0.0..thrust).contains(&gravity);
        turns.then_some(Self {
            room,
            gravity,
            speed: movement.fall_speed,
            thrust,
            lift,
        })
    }

    /// Returns how close to the floor the jetpack must start. A bot that falls from the middle
    /// between both zones then turns around at the same height as with the pushes, or at the
    /// floor. It goes only a part of the way there, the [`CORRECTION`], and never below
    /// [`Zone::middle`].
    pub(crate) fn floor(&self, [below, above]: [Zone; 2]) -> f64 {
        let braking = below.acceleration + self.lift - self.gravity;
        let depth = if braking > 0.0 {
            let energy = self.energy(self.room - below.height - above.height);
            below.height.min(energy / braking)
        } else {
            below.height
        };
        let turn = below.height + depth * (braking / (self.thrust - self.gravity) - 1.0);
        let middle = below.middle(self.thrust);
        (middle + CORRECTION * (turn - middle).max(0.0)).min(self.room)
    }

    /// Returns half of the squared speed of a bot that falls through half of a gap.
    fn energy(&self, gap: f64) -> f64 {
        let energy = self.gravity * gap.max(0.0) / 2.0;
        let highest = self.speed.map(|speed| speed * speed / 2.0);
        highest.map_or(energy, |highest| energy.min(highest))
    }

    /// Returns how close to the ceiling the jetpack must stop. Gravity then does the work of all
    /// that brings the bot down in the zone of the pushes, if it is strong enough.
    pub(crate) fn ceiling(&self, above: Zone) -> f64 {
        let braking = above.acceleration + self.gravity - self.lift;
        above.height * (braking / self.gravity).clamp(0.0, 1.0)
    }

    /// Returns how close to the ceiling the bot must not jump. This is how much higher a jump goes
    /// without the pushes, but no more than their zone.
    pub(crate) fn skipped(&self, speed: f64, above: Zone) -> f64 {
        let [free, pushed] =
            [0.0, above.acceleration].map(|pushes| speed * speed / (2.0 * (self.gravity + pushes)));
        (free - pushed).min(above.height)
    }
}

/// Returns the records for how close to the floor a jetpack starts, and how close to the ceiling it
/// stops or does not jump.
pub(crate) fn clearance_records(lift: Lift, [floor, ceiling]: [f64; 2]) -> Vec<NamedValue> {
    let above = match lift {
        Lift::Jetpack(_) => "JetpackMinCeilingClearance",
        Lift::Jumps { .. } => "MinJumpCeilingClearance",
    };
    vec![
        ("JetpackMinFloorClearance", number(floor)),
        (above, number(ceiling)),
    ]
}
