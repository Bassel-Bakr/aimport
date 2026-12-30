//! The launch pads and teleporters in a map file: their lists, fields and boxes.

use crate::AIMBEAST;
use crate::common::blocks::{Block, Kind};
use crate::common::places::{List, field, transform};
use crate::file::format::{Tag, TagValue};
use geometry::maths::Maths;
use geometry::space::Point;

/// The launch pads.
pub(crate) const PADS: List = List {
    name: "JumpPads",
    struct_name: "Jump_Pad_Struct",
    guid: 0x747a_385d_b822_3944_b99e_a73e_718b_7d38,
};

/// The teleporters.
pub(crate) const PORTALS: List = List {
    name: "Teleporters",
    struct_name: "Teleporter_Struct",
    guid: 0xfb23_f4de_89e3_6348_a2d4_6962_a5f8_4e33,
};

/// The box of a launch pad that characters touch.
pub(crate) const PAD: Kind = Kind::new("LaunchPad", [-48.0, -48.0, 3.4], [48.0, 48.0, 16.6]);

/// Size of the box of a launch pad at scale 1.
pub(crate) const PAD_SIZE: Point = Point::new(96.0, 96.0, 13.2);

/// Fields of a launch pad: its place, whether everybody sees it, its lowest and highest speed, the ends of
/// two random angles, and the roll, pitch and yaw that turn its direction.
pub(crate) const PAD_FIELDS: [&str; 11] = [
    "Transform_2_838FEC674885AD481EF67B97882E9264",
    "ShowinGame?_5_1E1F38194B7E264B843CEBAFC53C12F6",
    "MinHeight_8_57EF6FCC471720C46A6AD5966C553CBC",
    "MaxHeight_10_DF79E01744D1CB3544A8F0BC0B3E8BBE",
    "MinAngleX_12_BA7EC7DE41A39D764FF647AA168E6D5C",
    "MaxAngleX_14_F2F176A848A5E25766001BAF23DA8AE2",
    "MinAngleY_16_8F58FBDB44FE869629132EB2E6967E0D",
    "MaxAngleY_18_3042FA36495CD7864E821ABCD0654EE1",
    "DirectionX_20_AAC3136F4D232D1CC991B1A44535EE29",
    "DirectionY_22_4C26269C45CC53876BF5EC8E162F9C5A",
    "DirectionZ_24_CA3C664B4563D457F6C840B718BBD81C",
];

/// Fields of a teleporter: its place, whether everybody sees it, whether it stops whoever gets out, whether
/// it takes a random way out, whether whoever gets out looks ahead, its number, the numbers of the
/// ways out, and how often it takes each of them.
pub(crate) const PORTAL_FIELDS: [&str; 8] = [
    "Transform_41_EA3AD2F14D8AFBF66B3664B69AAE6BF8",
    "ShowInGame_22_AC115820445E2329647E11A272F8D8CF",
    "ResetVelocity_24_A44393394D41DB6073DB688997FDDA24",
    "RandomizeOutIds_26_75E7E1704AEA0063732C8988B6AE57BD",
    "ResetRotation_43_C1E7CBCF4796FF810993B9A871B5A30B",
    "ID_29_35E044484BDD8813063BB0BE3A80E944",
    "OutIDs_35_FFF1EA614422E69651C6E59F1ACBE2E2",
    "OutWeights_38_0E51E19D4488CABBDEEC5D9D4E254B56",
];

/// Returns the fields of a launch pad, with its lowest and highest speed, the ends of its random angles to the back and to the side, and the roll, pitch and yaw of its direction.
pub(crate) fn pad(
    block: &Block,
    [low, high]: [f64; 2],
    [back, side]: [[f64; 2]; 2],
    [roll, pitch, yaw]: [f64; 3],
) -> Vec<Tag> {
    let number = |value: f64| TagValue::Float(value as f32);
    let values = [
        TagValue::Transform(transform(block)),
        TagValue::Bool(false),
        number(low),
        number(high),
        number(back[0]),
        number(back[1]),
        number(side[0]),
        number(side[1]),
        number(roll),
        number(pitch),
        number(yaw),
    ];
    tags(PAD_FIELDS, values)
}

/// How a teleporter treats whoever gets into it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Leading {
    /// Whether whoever gets out stands nearly still, and does not keep the own speed.
    pub stops: bool,
    /// Whether chance chooses the way out, and they do not come in turn.
    pub is_random: bool,
    /// Whether everybody sees it.
    pub is_seen: bool,
}

/// Returns the fields of a teleporter with a number, which leads to those with other numbers. Whoever gets out looks ahead.
pub(crate) fn portal(
    block: &Block,
    id: i32,
    to: &[i32],
    Leading {
        stops,
        is_random,
        is_seen,
    }: Leading,
) -> Vec<Tag> {
    let count = to.len() as u32;
    let list = |kind: &str, value: Vec<[u8; 4]>| {
        let mut header = (kind.len() as u32 + 1).to_le_bytes().to_vec();
        header.extend(kind.bytes().chain([0]));
        let mut body = count.to_le_bytes().to_vec();
        body.extend(value.into_iter().flatten());
        TagValue::Opaque {
            type_name: "ArrayProperty".into(),
            type_header: header,
            body,
        }
    };
    let values = [
        TagValue::Transform(transform(block)),
        TagValue::Bool(is_seen),
        TagValue::Bool(stops),
        TagValue::Bool(is_random),
        TagValue::Bool(true),
        TagValue::Int(id),
        list(
            "IntProperty",
            to.iter().map(|to| to.to_le_bytes()).collect(),
        ),
        list(
            "FloatProperty",
            to.iter().map(|_| 1.0_f32.to_le_bytes()).collect(),
        ),
    ];
    tags(PORTAL_FIELDS, values)
}

/// Gives names to values.
fn tags<const N: usize>(names: [&'static str; N], values: [TagValue; N]) -> Vec<Tag> {
    let named = names.into_iter().zip(values);
    named.map(|(name, value)| field(name, value)).collect()
}

/// A launch pad.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Pad {
    /// Where it is.
    pub(crate) block: Block,
    /// The speed that it gives.
    pub(crate) speed: Point,
    /// How much faster or slower a throw can be by chance.
    pub(crate) range: f64,
    /// The highest speeds across that which a throw has by chance besides: up and down if it is level, and to both sides.
    pub(crate) spreads: [f64; 2],
    /// Whether it throws straight up and the random angles do the rest, so that the speed up is the same each time. It has to be upright for that.
    pub(crate) is_straight: bool,
}

impl Pad {
    /// Returns its fields. The game turns the direction up by a pitch and a yaw, and then like the pad.
    pub(crate) fn fields(&self) -> Vec<Tag> {
        let degrees = |speed: f64| speed / AIMBEAST.zone_read.angle_speed;
        let around = |speed: f64, spread: f64| [degrees(speed - spread), degrees(speed + spread)];
        let [back, side] = self.spreads;
        if self.is_straight {
            let Point { x, y, z } = self.speed;
            let speeds = [z - self.range, z + self.range];
            return pad(
                &self.block,
                speeds,
                [around(-x, back), around(y, side)],
                [0.0; 3],
            );
        }
        let way = self.block.rotation.inverse().apply(self.speed);
        let level = way.x.hypotenuse(way.y);
        let yaw = way.y.arctangent_over(way.x).to_degrees();
        let pitch = -level.arctangent_over(way.z).to_degrees();
        let speed = self.speed.length();
        let speeds = [speed - self.range, speed + self.range];
        let angles = [around(0.0, back), around(0.0, side)];
        pad(&self.block, speeds, angles, [0.0, pitch, yaw])
    }
}
