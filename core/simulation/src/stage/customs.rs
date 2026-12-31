//! What the rules of a game say about a scenario besides how its bots move (docs/app.md).

use super::containers::Container;
use super::events::Events;
use super::fields::Field;
use super::firearms::Firearm;
use super::gates::Gates;
use super::tally::{Points, Worth};
use contracts::scenario::profiles::{Range, Weapon};
use geometry::space::Point;
use physics::heights::lots::Lots;
use physics::obstacles::Mesh;

/// What the rules of a game say about a scenario besides how its bots move.
#[derive(Debug, Clone, Default)]
pub struct Customs {
    /// Those of each kind of bot, in their order.
    pub bots: Vec<Custom>,
    /// When and where bots appear.
    pub spawning: Spawning,
    /// When a run ends.
    pub end: End,
    /// What happens in the scenario besides.
    pub events: Events,
    /// Where bots appear.
    pub gates: Gates,
    /// How far behind the eyes the camera can be, and how far above them the point is from which that counts, if the player may move it there.
    pub camera: Option<[f32; 2]>,
    /// The boxes that take away whoever touches them, or that end the run.
    pub fields: Vec<Field>,
    /// The blocks that change during a run.
    pub containers: Vec<Container>,
    /// The flat sides of the blocks that everybody meets as triangles with nothing behind them, each with its corners. Seen from outside, these turn to
    /// the left on paper, where x leads to the right and y up.
    pub grounds: Vec<Vec<Vec<Point>>>,
    /// The meshes of the solids of the map, in the order of these.
    pub meshes: Vec<Option<Mesh>>,
    /// The meshes of the blocks that change during a run, in the order of these and where they are at first.
    pub contained: Vec<Option<Mesh>>,
    /// Whether the blocks of the map only consist of their sides, so that these stop nothing that comes from inside.
    pub is_hollow: bool,
    /// Whether the map has no spawn point for the player, so a death takes the player nowhere (`AB_C_Trainer` 65734 to 65963).
    pub has_no_spawn: bool,
    /// Whether chance decides where the player is at first. It always does after a death.
    pub is_first_drawn: bool,
    /// The weapon of the player, and then those that events give the player instead.
    pub arms: Vec<Armed>,
    /// The points that each reloading of the player costs, if it costs any. Rounding can make them 0, but then a score below 0 still becomes 0
    /// (`T_HUD` 48403 to 48488 and 47388).
    pub reload_fine: Option<f64>,
    /// Whether the player cannot aim down the sights.
    pub has_no_sights: bool,
    /// What gives points.
    pub points: Option<Points>,
}

/// A weapon that the player can have.
#[derive(Debug, Clone, Default)]
pub struct Armed {
    /// The name of its file.
    pub name: String,
    /// What it is, if it has been read.
    pub weapon: Option<Weapon>,
    /// By what a hit multiplies the speed of a bot, and for how long, if it does.
    pub slow: Option<[f64; 2]>,
    /// The speeds that a hit adds to a bot on the ground and to one in the air.
    pub push: [f64; 2],
    /// Whether what flies pushes less the further away from it the place of a hit is.
    pub fades: bool,
    /// What it does when the player holds its key, if the rules say that.
    pub firearm: Option<Firearm>,
}

/// What the rules of a game say about a kind of bot besides how it moves.
#[derive(Debug, Clone, Default)]
pub struct Custom {
    /// How it gets health back, if it does.
    pub heals: Option<Heals>,
    /// How long it lives at most, if anything limits that.
    pub life: Option<f64>,
    /// What it shoots with, if it does.
    pub rifle: Option<Rifle>,
    /// By what it multiplies the points that it gives.
    pub worth: Worth,
    /// The radius and half of the height of the body with which it moves.
    pub body: [f64; 2],
    /// Whether one model shows all of it, so that explosions never find its head (`AB_Projectile` 5214).
    pub is_model: bool,
    /// From which to which height above the middle of the place where it can appear its target begins at the ground, so that rays of
    /// the player push it like a bot on the ground wherever it is later. Without it, the height of the spawn point decides.
    pub begins_low: Option<Range>,
    /// Whether its file is so old that it closes the spawn points around its own one when it goes away, and not those around itself.
    pub is_old: bool,
}

/// How a bot gets health back in steps.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Heals {
    /// The time from one step to the next.
    pub interval: f64,
    /// The health of a step.
    pub amount: f64,
}

/// When and where bots appear.
#[derive(Debug, Clone, Default)]
pub struct Spawning {
    /// Whether no bots ever appear, because the game does not know the way in which they should.
    pub is_off: bool,
    /// How many bots are there at first, if that is another number than the scenario says.
    pub count: Option<i64>,
    /// Whether several bots can appear at the same moment, without a delay.
    pub is_instant: bool,
    /// The time before each of them, one after the other.
    pub delay: Option<Range>,
    /// Whether there is no such time before the first one.
    pub skips_first: bool,
    /// How many bots live at most when new ones begin to appear, if they wait for that.
    pub threshold: Option<f64>,
    /// Whether the run ends once each bot has appeared and one is missing.
    pub ends_round: bool,
    /// How many weights the scenario has. With more of them than bots, a round never comes to an end (`Spawn AI` 2027 to 2192).
    pub weights: usize,
    /// The ranges of the weights of all bots, by which chance chooses one, also for events if the bots come in turn (`Execute Event` 4071 and `Init Events` 8046). There can
    /// be more of them than bots. If chance takes such a number, no bot appears until an event chooses another one (`Get Random Weight` of
    /// `AI_Spawner_Manager`).
    pub lots: Lots,
}

/// A weapon in the hand of a bot.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rifle {
    /// How far above the middle of the bot its shots begin: the top of its body, and how far they are above that.
    pub muzzle: [f64; 2],
    /// Seconds from one pull of the trigger to the next. Without a time, it is only pulled once in a life.
    pub interval: f64,
    /// What a pull does.
    pub pull: Pull,
    /// How often a burst shoots, and the time in between and after the last shot. A burst of the last life goes on with that too.
    pub burst: (u32, f64),
    /// Shots until it is empty.
    pub ammo: f64,
    /// How long it takes to fill it again, unless it shoots without ammo too.
    pub reload: Option<Range>,
    /// How many shots it gets back when it kills the player.
    pub refill: f64,
    /// Chance of a shot to go close to the middle of the player.
    pub accuracy: f64,
    /// Chance of a hit to count as one of the head.
    pub crit: f64,
    /// Damage of a hit of the body and of the head.
    pub damage: [f64; 2],
    /// Speeds that a hit adds to a player on the ground and in the air.
    pub knockback: [f64; 2],
    /// By what a hit multiplies the speed of the player, and for how long, if it does.
    pub slowdown: Option<[f64; 2]>,
    /// How far a hit of the body and one of the head turn the view of the player up, in degrees for a frame at the end of that.
    pub punch: [f64; 2],
    /// For how long they do that.
    pub shakes: f64,
    /// How its shots fly, if they do not hit at once.
    pub toss: Option<Toss>,
}

/// How what a bot shoots flies (`AB_Projectile`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Toss {
    /// Its speed at first.
    pub speed: f64,
    /// How much faster it falls in a second.
    pub gravity: f64,
    /// The same number as it counts when the bot aims.
    pub pull: f64,
    /// Its radius.
    pub radius: f64,
    /// Whether the bot aims at where the player is when it would be there at the present speed.
    pub predicts: bool,
    /// The speed upwards that is added to what the bot aims with.
    pub lift: f64,
    /// How far its explosion reaches, or 0 without one.
    pub splash: f64,
    /// Whether a hit pushes less the farther it is from the middle of the explosion.
    pub fades: bool,
}

impl Toss {
    /// Returns the part of the push that a hit has so far from the middle (`AB_Projectile` `ApplyKnockback`).
    pub fn fade(&self, far: f64) -> f64 {
        if self.fades && self.splash != 0.0 {
            1.0 - far / self.splash
        } else {
            1.0
        }
    }
}

/// What a pull of the trigger does.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Pull {
    /// It shoots so many times at once.
    Volley(u32),
    /// It shoots several times, one after the other. Until that is over, other pulls do nothing.
    Burst,
}

/// The most time that a bonus can leave (`T_HUD` `TimeBonus` 26349).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Top {
    /// From how many seconds on the limit counts.
    pub most: f64,
    /// How many are left then. These have no whole hours and no fraction.
    pub whole: f64,
}

/// When a run ends, in real seconds.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct End {
    /// The time limit, if there is one.
    pub limit: Option<f64>,
    /// The time limit as it is written, also if there is none.
    pub length: f64,
    /// The time that is on the clock at first, also if nobody looks at it. It has no whole hours and no fraction.
    pub whole: f64,
    /// The most time that a bonus can leave, if something limits it.
    pub cap: Option<Top>,
    /// Whether the first death of the player ends it.
    pub dies_once: bool,
    /// How many misses of the player end it, if they do.
    pub misses: Option<f64>,
    /// How many kills end it, if they do.
    pub kills: Option<f64>,
}
