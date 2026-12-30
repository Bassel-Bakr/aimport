//! Lets the player fall into a teleporter at a kill, where a bot of the source throws the player into one above (docs/porting-followup.md, C-041).
//!
//! Such a bot comes after another one in the list, dies by itself, and throws the player up from a place that nobody can leave. Nothing in Aimbeast does that. So the player stands on an invisible trapdoor that vanishes after so many kills, and falls into a teleporter that leads to
//! where the one above led.

#[cfg(test)]
mod tests;

use crate::AIMBEAST;
use crate::common::blocks::{Block, INVISIBLE};
use crate::common::hole::{Hole, box_solid};
use crate::common::places::{List, field, transform};
use crate::file::format::{FString, StructArray, Tag, TagValue};
use contracts::report::Report;
use contracts::scenario::map::{Effect, Map, Passage, Zone};
use contracts::scenario::profiles::{Bot, Character, Player, Shove};
use contracts::scenario::{Order, Scenario};
use geometry::solid::{Solid, Surface};
use geometry::space::Point;
use physics::obstacles::Obstacles;

/// The blocks of a map that change during a run.
pub(crate) const CONTAINERS: List = List {
    name: "Containers",
    struct_name: "Container_Struct",
    guid: 0xf59a_4723_077d_7e4e_9460_9eb5_a21c_2d4a,
};

/// The number of an invisible block among those that a container can be.
const UNSEEN: i32 = 31;

/// The number of a plain cube that everybody sees.
const SOLID: i32 = 4;

/// The number of a block that ends the run.
const LAST: i32 = 30;

/// Reason for a bot that a trapdoor takes the place of.
const FALLS: &str = "nothing throws the player up in Aimbeast, so the player falls through an invisible trapdoor into a teleporter at the kill before";

/// Fields of a container in the order of the game: its place, its block, whether somebody sees it, what lets it change and how, and numbers for other kinds of both.
const FIELDS: [&str; 24] = [
    "Transform_69_444A06D948B559B80983CC9AD160E5F1",
    "BlockIndex_26_57EF6FCC471720C46A6AD5966C553CBC",
    "ShowinGame?_5_1E1F38194B7E264B843CEBAFC53C12F6",
    "EventTrigger_29_98F134434A1548476B466D8BB4C7C35D",
    "EventChance_32_3004C0394137F7059F6ADDBC312CC787",
    "EventTimer_34_74E4823847AFDFD283B001B99DC87FD7",
    "EventTriggered_38_86050C644D5367B0163105982B9ABABD",
    "TransformsAmount_41_EEC40C574BBF725FC34838A1342B2E2F",
    "Locations_84_DD51EB474C3F82414D3F6780FB8B71C3",
    "Rotations_86_526E963E4B905EA05E347DAA37A46ECC",
    "Scales_83_8E8FD2844124E81E70BCD5B61D6E3105",
    "OnTransformsEndCycle_50_1FA9C190438343A6AA9CCEBEBAD85BD1",
    "RandomizeTransformsCycle?_54_2649443E48ADA992D797559904614F13",
    "TransformsInterpolationSpeed_57_3CED9C314C8FC93F204545ABF10169B2",
    "DisableCollisionsOnHide?_60_B4E5AF8F4E0D001F09908E9B2DE96847",
    "HideWeight_65_DA1A4DAC44F3CC49A146239EA5BC19AD",
    "UnhideWeight_66_2B19F8E7435F4540EA05C2A9C283D17C",
    "KillsRequired_72_6B2C1EAD4607682E8D4BD78113A49AF4",
    "SessionTimeRequired_74_61B4739B4B648C279DA09D9449DD610E",
    "EaseFunction_90_2D5510F048452ADD5BD7138EA3C37C57",
    "EaseBlendExp_94_8FDEC6814784543D4603F8A11192C66D",
    "EaseSteps_96_C158E6104FB6C78492C9B881DFD32830",
    "InitialStartDelay_99_EE63FFE0437DDAB12A6A6B8A65B67F51",
    "SessionTimeLessMore_102_8B854F9D41D1A2C009F731823D09C863",
];

/// A place that needs a trapdoor.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Trapdoor {
    /// Where the middle of the player arrives.
    pub place: Point,
    /// The number of the zone that leads to where this one does.
    pub above: usize,
    /// The kills after which it vanishes.
    pub kills: i32,
}

/// A trapdoor in a new map.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Shaft {
    /// What the player stands on.
    pub slab: Block,
    /// The box of the teleporter below.
    pub hatch: Solid,
    /// The room from the floor to where the player arrives, in which nothing invisible may hold the new body, which is wider than the old one.
    pub room: Solid,
    /// The number of the zone that leads to where the teleporter does.
    pub above: usize,
    /// The kills after which the trapdoor vanishes.
    pub kills: i32,
}

/// A scenario with trapdoors instead of the bots that throw the player up.
#[derive(Debug)]
pub(crate) struct Trapdoors {
    /// The scenario without these bots.
    pub scenario: Scenario,
    /// The trapdoors.
    pub all: Vec<Trapdoor>,
}

/// Returns the scenario with trapdoors, if each bot that throws the player up can be left out for them.
pub(crate) fn lay(scenario: &Scenario, report: &mut Report) -> Option<Trapdoors> {
    let bots = &scenario.bots.value;
    let player = &scenario.player.as_ref()?.value;
    let map = &scenario.geometry.as_ref()?.value;
    if bots.count != 1 || bots.order != Order::InTurn {
        return None;
    }
    let (mut all, mut kinds, mut kills) = (Vec::new(), Vec::new(), 0);
    for kind in &bots.kinds {
        let bot = &kind.profile.as_ref()?.value;
        if let Some(shove) = thrower(bot) {
            all.extend(trapdoors((&kind.name, shove), kills, player, map)?);
        } else if bot.character.invincible || bot.character.life().is_some() {
            return None;
        } else {
            kills += 1;
            kinds.push(kind.clone());
        }
    }
    if all.is_empty() || kinds.is_empty() {
        return None;
    }
    let left_out = bots.kinds.iter().filter(|kind| !kinds.contains(kind));
    for bot in left_out.filter_map(|kind| kind.profile.as_ref()) {
        report.add_value(
            bot,
            Some("a trapdoor below the player".to_owned()),
            &[FALLS],
        );
    }
    let mut new = scenario.clone();
    new.bots.value.kinds = kinds;
    Some(Trapdoors { scenario: new, all })
}

/// Returns how a bot throws the player up, if it does nothing else and dies by itself.
fn thrower(bot: &Bot) -> Option<Shove> {
    let is_only_that = !bot.scores && bot.character.life().is_some();
    bot.shove.filter(|shove| is_only_that && shove.up.min > 0.0)
}

/// Returns a trapdoor for each place at which the player can arrive within the reach of a bot. There is nothing if one of them has no single teleporter above, or if the player can leave it.
fn trapdoors(
    (bot, shove): (&str, Shove),
    kills: i32,
    player: &Player,
    map: &Map,
) -> Option<Vec<Trapdoor>> {
    let area = map.areas(bot).first()?;
    let character = &player.character;
    let height = shove.up.min * shove.up.min / (2.0 * character.movement.gravity.max(1.0));
    let passages = map.zones.iter().filter_map(|zone| passage(zone));
    let arrivals = passages.map(|passage| middle(passage, character));
    let near = arrivals.filter(|place| (*place - area.position).length() <= shove.reach);
    let mut near: Vec<_> = near.collect();
    near.dedup();
    let obstacles = Obstacles::of(map);
    let doors = near.into_iter().map(|place| {
        let above = above(place, height, map)?;
        is_locked_in(place, &obstacles).then_some(Trapdoor {
            place,
            above,
            kills,
        })
    });
    let doors: Vec<_> = doors.collect::<Option<_>>()?;
    (!doors.is_empty()).then_some(doors)
}

/// Returns where a zone moves somebody at once, if it does.
fn passage(zone: &Zone) -> Option<&Passage> {
    match &zone.effect {
        Effect::Move(passage) if passage.delay == 0.0 => Some(passage),
        _ => None,
    }
}

/// Returns where the middle of a character gets through a passage.
fn middle(passage: &Passage, character: &Character) -> Point {
    passage.place + Point::new(0.0, 0.0, passage.rise * character.hitbox.height)
}

/// Returns the number of the only teleporter that is above a place and not higher than a height.
fn above(place: Point, height: f64, map: &Map) -> Option<usize> {
    let zones = map.zones.iter().enumerate();
    let mut found = zones.filter(|(_, zone)| {
        let way = zone.rotation.inverse().apply(place - zone.position);
        let is_over = 2.0 * way.x.abs() <= zone.size.x && 2.0 * way.y.abs() <= zone.size.y;
        let low = zone.position.z - zone.size.z / 2.0;
        passage(zone).is_some() && is_over && low > place.z && low - place.z <= height
    });
    let (index, _) = found.next()?;
    found.next().is_none().then_some(index)
}

/// Tells whether something is on all four sides of a place, closer than the edge of a trapdoor.
fn is_locked_in(place: Point, obstacles: &Obstacles) -> bool {
    let numbers = &AIMBEAST.zone_trapdoors;
    let stops = |x: f64, y: f64| {
        let column = obstacles.column(place.x + x, place.y + y);
        column
            .iter()
            .any(|solid| solid.min <= place.z && place.z <= solid.max)
    };
    let steps = 1..=numbers.looks;
    let ways = steps.map(|step| numbers.width / 2.0 * f64::from(step) / f64::from(numbers.looks));
    let ways: Vec<_> = ways.collect();
    [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)]
        .iter()
        .all(|(x, y)| ways.iter().any(|way| stops(x * way, y * way)))
}

impl Trapdoor {
    /// Builds the trapdoor on the floor of a new map, as flat as possible, so that the player looks from nearly the same height.
    pub fn build(&self, floor: f64) -> Shaft {
        let numbers = &AIMBEAST.zone_trapdoors;
        let side = 2.0 * AIMBEAST.common_bodies.player_radius;
        let fill = |from: f64, to: f64, width: f64| {
            let middle = Point {
                z: floor + (from + to) / 2.0,
                ..self.place
            };
            box_solid(
                middle,
                Point::new(width, width, to - from),
                Surface::CharacterClip,
            )
        };
        let low = numbers.room + numbers.gap;
        let slab = fill(low, low + numbers.thick, numbers.width);
        Shaft {
            slab: INVISIBLE.fill(slab.position, slab.rotation, slab.size),
            hatch: fill(0.0, numbers.room, side),
            room: fill(0.0, self.place.z - floor, numbers.width),
            above: self.above,
            kills: self.kills,
        }
    }
}

impl Shaft {
    /// Returns what is left of some invisible blocks outside of it.
    pub fn clear(&self, invisible: &[Block]) -> Vec<Block> {
        let hole = Hole {
            space: self.room.clone(),
            guided: None,
        };
        hole.cut(invisible)
    }
}

/// How a visible block that ends the run goes from one place to the next.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Turning {
    /// The places to which it goes, one after the other.
    pub places: Vec<Block>,
    /// Whether it goes to the first one again after the last one.
    pub repeats: bool,
    /// Seconds between two ends of its timer.
    pub every: f64,
    /// How much later the first one is.
    pub wait: f64,
    /// Seconds for each way.
    pub time: f64,
    /// The power of the time with which a way begins and ends.
    pub power: f64,
}

/// Returns the fields of a container that is an invisible block and is gone after so many kills. All that other events need has the values of the editor.
pub(crate) fn vanishing(block: &Block, kills: i32) -> Vec<Tag> {
    let mut fields = plain(block);
    fields[3].value = words("KILL COUNT");
    fields[6].value = words("DESTROY");
    fields[17].value = TagValue::Int(kills);
    fields
}

/// Returns the fields of a container that everybody sees, and that is gone after so many kills.
pub(crate) fn door(block: &Block, kills: i32) -> Vec<Tag> {
    let mut fields = vanishing(block, kills);
    fields[1].value = TagValue::Int(SOLID);
    fields[2].value = TagValue::Bool(true);
    fields
}

/// Returns the fields of a container that ends the run at a touch and moves.
pub(crate) fn container(block: &Block, turning: &Turning) -> Vec<Tag> {
    let mut fields = plain(block);
    let of = |value: fn(&Block) -> TagValue| turning.places.iter().map(value).collect();
    let changes = [
        (1, TagValue::Int(LAST)),
        (2, TagValue::Bool(true)),
        (3, words("TIMER")),
        (5, TagValue::Float(turning.every as f32)),
        (6, words("CHANGE TRANSFORM (CYCLE)")),
        (7, TagValue::Int(turning.places.len() as i32)),
        (8, list(FIELDS[8], "Vector", of(|it| vector(it.position)))),
        (
            9,
            list(FIELDS[9], "Rotator", of(|_| TagValue::Rotator([0.0; 3]))),
        ),
        (10, list(FIELDS[10], "Vector", of(|it| vector(it.scale)))),
        (11, words(if turning.repeats { "LOOP" } else { "NONE" })),
        (13, TagValue::Float(turning.time as f32)),
        (
            19,
            ease(if turning.power > 1.0 {
                "EaseInOut"
            } else {
                "Linear"
            }),
        ),
        (20, TagValue::Float(turning.power as f32)),
        (22, TagValue::Float(turning.wait as f32)),
    ];
    for (index, value) in changes {
        fields[index].value = value;
    }
    fields
}

/// Returns a point as the file has it.
fn vector(point: Point) -> TagValue {
    TagValue::Vector(point.axes().map(|axis| axis as f32))
}

/// Returns a text as the file has it.
fn words(text: &str) -> TagValue {
    TagValue::Str(FString::new(text))
}

/// Returns the fields of a container that is an invisible block and does nothing, with the values of the editor.
fn plain(block: &Block) -> Vec<Tag> {
    let values = [
        TagValue::Transform(transform(block)),
        TagValue::Int(UNSEEN),
        TagValue::Bool(false),
        words("NONE"),
        TagValue::Float(1.0),
        TagValue::Float(1.0),
        words("NONE"),
        TagValue::Int(1),
        list(FIELDS[8], "Vector", vec![TagValue::Vector([0.0; 3])]),
        list(FIELDS[9], "Rotator", vec![TagValue::Rotator([0.0; 3])]),
        list(FIELDS[10], "Vector", vec![TagValue::Vector([1.0; 3])]),
        words("NONE"),
        TagValue::Bool(false),
        TagValue::Float(1.0),
        TagValue::Bool(true),
        TagValue::Float(1.0),
        TagValue::Float(1.0),
        TagValue::Int(1),
        TagValue::Int(30),
        ease("Linear"),
        TagValue::Float(2.0),
        TagValue::Int(2),
        TagValue::Float(0.0),
        TagValue::Str("".into()),
    ];
    let fields = FIELDS.into_iter().zip(values);
    fields.map(|(name, value)| field(name, value)).collect()
}

/// Returns a list with things of a struct of the engine.
fn list(name: &'static str, kind: &'static str, values: Vec<TagValue>) -> TagValue {
    TagValue::Structs(StructArray {
        name: name.into(),
        array_index: 0,
        struct_name: kind.into(),
        guid: [0; 16],
        elements: values
            .into_iter()
            .map(|value| vec![field("", value)])
            .collect(),
    })
}

/// Returns the curve of a movement by its name (`EEasingFunc`).
fn ease(curve: &str) -> TagValue {
    let name = |text: &str| {
        let length = (text.len() as u32 + 1).to_le_bytes();
        length.into_iter().chain(text.bytes()).chain([0]).collect()
    };
    TagValue::Opaque {
        type_name: "ByteProperty".into(),
        type_header: name("EEasingFunc"),
        body: name(&format!("EEasingFunc::{curve}")),
    }
}
