//! The list of events of a scenario, of which one takes points away for a miss.

use crate::file::format::{StructArray, Tag, TagValue};

/// Number of event entries in every known file.
pub(crate) const EVENT_COUNT: usize = 10;

/// Number of effects of each event in every known file.
const EFFECT_COUNT: usize = 4;

/// Identifier of the event struct.
pub(crate) const EVENT_GUID: [u8; 16] =
    0xb049_fbc3_65b9_9c49_9a85_d08f_e83e_1915_u128.to_be_bytes();

/// Identifier of the effect struct.
const EFFECT_GUID: [u8; 16] = 0x0afd_4a4e_913b_0c4a_a494_5a3b_d8a4_3a8b_u128.to_be_bytes();

/// Builds a struct field.
fn tag(name: &'static str, value: TagValue) -> Tag {
    Tag {
        name: name.into(),
        array_index: 0,
        value,
    }
}

/// Builds an event that takes points away when it is triggered.
pub(crate) fn event(trigger: &'static str, penalty: i32) -> Vec<Tag> {
    entry(trigger, [1.0, 2.0], effect("POINTS PENALTY", [penalty, 5]))
}

/// Builds an event that goes on to the next entry of the list of the bots again and again, each time after so many seconds.
pub(crate) fn going_on(time: f64) -> Vec<Tag> {
    entry("TIMER", [time as f32; 2], effect("CYCLE BOTS", [0, 5]))
}

/// Builds an event that lets so many bots be there after some seconds. It comes again and again, which changes nothing any more.
pub(crate) fn letting_in(count: i32, time: f64) -> Vec<Tag> {
    entry(
        "TIMER",
        [time as f32; 2],
        effect("UPDATE BOT AMOUNT", [0, count]),
    )
}

/// Builds an event with a trigger, the shortest and the longest time of its timer, and its effect.
fn entry(trigger: &'static str, times: [f32; 2], effect: Vec<Tag>) -> Vec<Tag> {
    let name = "EventsTriggered_28_DCCD4E0D455ADCBC8C04BCB937CC5FB6";
    let effects = StructArray {
        name: name.into(),
        array_index: 0,
        struct_name: "Scenario_Event_Triggered_Entry_Struct".into(),
        guid: EFFECT_GUID,
        elements: vec![effect; EFFECT_COUNT],
    };
    vec![
        tag(
            "EventTrigger_2_CFB4E83F4238F45D2B3489900F11D83E",
            TagValue::Str(trigger.into()),
        ),
        tag(
            "EventChance_6_D5413F814418C6A2B8E5C0A933B5D905",
            TagValue::Float(1.0),
        ),
        tag(
            "SessionTime_9_63650F44471A9910457DBEB2F0C6E9EC",
            TagValue::Int(45),
        ),
        tag(
            "BotsCount_13_C4C93FB74F86B199C312DC97927D3D92",
            TagValue::Int(4),
        ),
        tag(
            "KillsRequired_11_8929689E40AAF4B1A41FD1A6E1C4A308",
            TagValue::Int(10),
        ),
        tag(
            "IntervalMin_16_F9D52CB244F7CD412848D48E8DB3ED2B",
            TagValue::Float(times[0]),
        ),
        tag(
            "IntervalMax_20_D112CD894975136046733BA0F4B10351",
            TagValue::Float(times[1]),
        ),
        tag(
            "EventTriggeredAmount_24_AD6DB7C3443A13C437D025A18C3F1CC6",
            TagValue::Int(1),
        ),
        tag(name, TagValue::Structs(effects)),
    ]
}

/// Builds an effect, which can take points away or change the number of the bots. Its other fields are for other
/// kinds of effects.
fn effect(name: &'static str, [penalty, count]: [i32; 2]) -> Vec<Tag> {
    vec![
        tag(
            "EventTriggered_2_E158608142160A940C2324BFE2D873DA",
            TagValue::Str(name.into()),
        ),
        tag(
            "Weapon_15_C84D1CBA485836E376547FAA9E178A33",
            TagValue::Str("".into()),
        ),
        tag(
            "WhitelistedBots_6_0D4FA528419ED4436308E5B259A2B8AA",
            TagValue::Str("".into()),
        ),
        tag(
            "BotsCycleBehaviour_8_A494D1D94662C684544425BF0E5AE12C",
            TagValue::Str("FORWARD".into()),
        ),
        tag(
            "BotsCycleIndex_11_E762AF9C486139A40FBD46AA39B6EC30",
            TagValue::Int(1),
        ),
        tag(
            "NewBotAmount_14_1E5E277848AB8BEE31BA8B8DA65BD415",
            TagValue::Int(count),
        ),
        tag(
            "PointsBonusAmount_18_9719C81E489B64447E27C7BA9DB759DC",
            TagValue::Int(0),
        ),
        tag(
            "PointsPenaltyAmount_20_78E8E19C4BDEA86C6E7EA48D5F63C8F3",
            TagValue::Int(penalty),
        ),
    ]
}
