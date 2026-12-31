//! Writes the files of a case for its game.

use crate::case::{Case, Game, Settings, Thing};
use aimbeast::file::format::{
    Container, FString, Record, SaveHeader, SaveObject, StructArray, Tag, TagValue, Value,
};
use aimbeast::file::schema::{CLASSES, Class, MAP, SCENARIO};
use geometry::maths::Maths;
use serde_json::Value as Json;
use std::collections::BTreeMap;

/// The whole names of the settings of a launch pad, as the files of the game have them. A case only has the part before the first line.
const PADS: [&str; 11] = [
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

/// The same for a teleporter.
const TELEPORTERS: [&str; 8] = [
    "Transform_41_EA3AD2F14D8AFBF66B3664B69AAE6BF8",
    "ShowInGame_22_AC115820445E2329647E11A272F8D8CF",
    "ResetVelocity_24_A44393394D41DB6073DB688997FDDA24",
    "RandomizeOutIds_26_75E7E1704AEA0063732C8988B6AE57BD",
    "ResetRotation_43_C1E7CBCF4796FF810993B9A871B5A30B",
    "ID_29_35E044484BDD8813063BB0BE3A80E944",
    "OutIDs_35_FFF1EA614422E69651C6E59F1ACBE2E2",
    "OutWeights_38_0E51E19D4488CABBDEEC5D9D4E254B56",
];

/// The same for a block that changes.
const CONTAINERS: [&str; 24] = [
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

/// The files of a case: the scenario, and the others by their names in small letters.
pub struct Files {
    /// The scenario.
    pub scenario: Vec<u8>,
    /// The others.
    pub parts: BTreeMap<String, Vec<u8>>,
}

/// Writes all files of a case.
pub fn write(case: &Case) -> Files {
    match (&case.text, case.game) {
        (Some(text), _) => Files {
            scenario: text.clone().into_bytes(),
            parts: BTreeMap::new(),
        },
        (None, Game::KovaaKs) => Files {
            scenario: kovaaks(case).into_bytes(),
            parts: BTreeMap::new(),
        },
        (None, Game::Aimbeast) => aimbeast(case),
    }
}

/// Writes the settings of a section of KovaaKs.
fn lines(settings: &Settings) -> String {
    let lines = settings.iter().map(|(key, value)| match value {
        Json::String(text) => format!("{key}={text}\n"),
        value => format!("{key}={value}\n"),
    });
    lines.collect()
}

/// Writes a scenario of KovaaKs. Its sections are called `Bot Profile: Foe` and the like.
fn kovaaks(case: &Case) -> String {
    let mut text = case.files.get("scenario").map(lines).unwrap_or_default();
    for (key, settings) in &case.files {
        if let Some((kind, name)) = key.split_once(": ") {
            text.push_str(&format!("[{kind}]\nName={name}\n{}", lines(settings)));
        }
    }
    let objects: Vec<_> = case.map.iter().map(object).collect();
    let map = serde_json::json!({"materialSets": [], "objects": objects, "version": "1"});
    format!("{text}[Map Data]\n{map}")
}

/// Writes three numbers as a map of KovaaKs has them.
fn three(numbers: [f64; 3]) -> String {
    numbers.map(|number| format!("{number:?}")).join(", ")
}

/// Writes a thing of a map of KovaaKs. A `Cube` or another mesh is a brush.
fn object(thing: &Thing) -> Json {
    let [at, turn, size] = [thing.at, thing.turn, thing.size].map(three);
    let (name, mesh) = thing.thing.split_once(' ').unwrap_or((&thing.thing, ""));
    if !mesh.is_empty() {
        return serde_json::json!({"location": at, "rotation": turn, "scale": size, "name": name, "mesh": mesh, "type": "brush"});
    }
    let settings = thing.settings.iter();
    let settings = settings.map(|(name, value)| serde_json::json!({"name": name, "value": value}));
    let settings: Vec<_> = settings.collect();
    serde_json::json!({"location": at, "rotation": turn, "scale": size, "name": name, "properties": settings, "type": "gameObject"})
}

/// Returns a whole number that fits into a file of Aimbeast.
fn whole(value: &Json) -> i32 {
    value.as_i64().map_or(i32::MAX, |number| number as i32)
}

/// Returns the whole name of a setting of a kind of things.
fn whole_name(kind: &str, name: &str) -> FString {
    let names: &[&str] = match kind {
        "LaunchPad" => &PADS,
        "Teleporter" => &TELEPORTERS,
        _ => &CONTAINERS,
    };
    let is_it = |whole: &&&str| whole.split('_').next() == Some(name);
    let whole = names.iter().find(is_it);
    FString::new(whole.expect("the game has such a setting"))
}

/// Returns a list of numbers in a thing of Aimbeast, as the bytes that the file has. Whole numbers are of another kind than decimal ones.
fn numbers(all: &[Json]) -> TagValue {
    let is_whole = all.iter().all(Json::is_i64);
    let kind = if is_whole {
        "IntProperty"
    } else {
        "FloatProperty"
    };
    let bytes = |value: &Json| match is_whole {
        true => whole(value).to_le_bytes(),
        false => (value.as_f64().unwrap_or_default() as f32).to_le_bytes(),
    };
    let count = |count: usize| (count as u32).to_le_bytes();
    let name = kind.bytes().chain([0]);
    TagValue::Opaque {
        type_name: "ArrayProperty".into(),
        type_header: count(kind.len() + 1).into_iter().chain(name).collect(),
        body: count(all.len())
            .into_iter()
            .chain(all.iter().flat_map(bytes))
            .collect(),
    }
}

/// Returns a value in a list of things of Aimbeast.
fn tag(name: &str, value: &Json) -> Tag {
    let value = match value {
        Json::Bool(flag) => TagValue::Bool(*flag),
        Json::String(text) => TagValue::Str(FString::new(text)),
        Json::Array(all) if all.iter().all(Json::is_object) => {
            TagValue::Structs(structs(name, all))
        }
        Json::Array(all) => numbers(all),
        value if value.is_i64() => TagValue::Int(whole(value)),
        value => TagValue::Float(value.as_f64().unwrap_or_default() as f32),
    };
    Tag {
        name: FString::new(&format!("{name}_1_ABC")),
        array_index: 0,
        value,
    }
}

/// Returns a list of things of Aimbeast.
fn structs(name: &str, all: &[Json]) -> StructArray {
    let elements = all.iter().map(|one| {
        let tags = one.as_object().into_iter().flatten();
        tags.map(|(name, value)| tag(name, value)).collect()
    });
    list(name, elements.collect())
}

/// Returns a list of things that are written already.
fn list(name: &str, elements: Vec<Vec<Tag>>) -> StructArray {
    StructArray {
        name: FString::new(name),
        array_index: 0,
        struct_name: "Transform".into(),
        guid: [0; 16],
        elements,
    }
}

/// Returns a record of Aimbeast. Decimal numbers have a point, whole ones have none.
fn record(name: &str, value: &Json) -> Record {
    let value = match value {
        Json::Bool(flag) => Value::Bool(*flag),
        Json::String(text) => Value::Str(FString::new(text)),
        Json::Array(all) if all.iter().all(Json::is_string) => {
            let texts = all.iter().filter_map(Json::as_str);
            Value::Strs(texts.map(FString::new).collect())
        }
        Json::Array(all) if all.iter().all(Json::is_i64) => {
            Value::Ints(all.iter().map(whole).collect())
        }
        Json::Array(all) if all.iter().all(Json::is_number) => {
            let numbers = all.iter().filter_map(Json::as_f64);
            Value::Floats(numbers.map(|number| number as f32).collect())
        }
        Json::Array(all) => Value::Structs(structs(name, all)),
        value if value.is_i64() => Value::Int(whole(value)),
        value => Value::Float(value.as_f64().unwrap_or_default() as f32),
    };
    Record {
        name: FString::new(name),
        value,
    }
}

/// Writes a file of Aimbeast.
fn encode(class: &Class, records: Vec<Record>) -> Vec<u8> {
    let header = SaveHeader {
        class_path: class.path.into(),
        ..SaveHeader::default()
    };
    let object = SaveObject { header, records };
    let payload = object.encode().expect("the file is small");
    let file = Container::from(payload).write();
    file.expect("memory does not fail")
}

/// Returns the turn of a thing as a quaternion, from its pitch, yaw and roll as in `FRotator::Quaternion`.
fn turned(turn: [f64; 3]) -> [f32; 4] {
    let [pitch, yaw, roll] = turn.map(|angle| angle.to_radians() / 2.0);
    let [sp, sy, sr] = [pitch, yaw, roll].map(Maths::sine);
    let [cp, cy, cr] = [pitch, yaw, roll].map(Maths::cosine);
    [
        cr * sp * sy - sr * cp * cy,
        -cr * sp * cy - sr * cp * sy,
        cr * cp * sy - sr * sp * cy,
        cr * cp * cy + sr * sp * sy,
    ]
    .map(|part| part as f32)
}

/// Returns where a thing of Aimbeast is, how large and how it is turned.
fn placed(thing: &Thing) -> Vec<Tag> {
    let tag = |name: &'static str, value| Tag {
        name: name.into(),
        array_index: 0,
        value,
    };
    vec![
        tag("Rotation", TagValue::Quat(turned(thing.turn))),
        tag(
            "Translation",
            TagValue::Vector(thing.at.map(|it| it as f32)),
        ),
        tag("Scale3D", TagValue::Vector(thing.size.map(|it| it as f32))),
    ]
}

/// Returns a launch pad, a teleporter or a block that changes, whose settings are beside its place.
fn special(thing: &Thing) -> Vec<Tag> {
    let whole = |name: &str| whole_name(&thing.thing, name);
    let place = Tag {
        name: whole("Transform"),
        array_index: 0,
        value: TagValue::Transform(placed(thing)),
    };
    let own = thing.settings.iter().map(|(name, value)| Tag {
        name: whole(name),
        ..tag(name, value)
    });
    [place].into_iter().chain(own).collect()
}

/// Writes the map of Aimbeast.
fn aimbeast_map(things: &[Thing]) -> Vec<Record> {
    let of = |name: &'static str| things.iter().filter(move |it| it.thing == name);
    let mut records = Vec::new();
    for (names, places, kind) in [
        ("AISpawnPoints", "AISpawnPointsTransform", "Bots"),
        ("PSpawnPoints", "PSpawnPointsTransform", "Player"),
    ] {
        let all = of(kind).map(|_| kind.into()).collect();
        let all_places = of(kind).map(placed).collect();
        records.push((names, Value::Strs(all)));
        records.push((places, Value::Structs(list(places, all_places))));
    }
    let groups = of("Bots").map(|it| it.settings.get("Group").map_or(1, whole));
    records.push(("AISpawnPointsGroups", Value::Ints(groups.collect())));
    for (name, kind) in [
        ("JumpPads", "LaunchPad"),
        ("Teleporters", "Teleporter"),
        ("Containers", "Container"),
    ] {
        let all: Vec<_> = of(kind).map(special).collect();
        if !all.is_empty() {
            records.push((name, Value::Structs(list(name, all))));
        }
    }
    let others = ["Bots", "Player", "LaunchPad", "Teleporter", "Container"];
    let blocks: Vec<_> = things
        .iter()
        .filter(|it| !others.contains(&it.thing.as_str()))
        .collect();
    let class = |it: &&Thing| format!("/Game/Aimbeast/Editor/Blocks/{0}.{0}_C", it.thing);
    let classes = blocks.iter().map(|it| FString::new(&class(it)));
    records.push(("Objects", Value::Strs(classes.collect())));
    let places = blocks.iter().map(|it| placed(it)).collect();
    let places = Value::Structs(list("ObjectsTransform", places));
    records.push(("ObjectsTransform", places));
    let records = records.into_iter().map(|(name, value)| Record {
        name: name.into(),
        value,
    });
    records.collect()
}

/// Writes the files of Aimbeast, which are called as in the game, such as `Foe.bot`. The map is `Room.map`.
fn aimbeast(case: &Case) -> Files {
    let records = |settings: &Settings| {
        let records = settings.iter().map(|(name, value)| record(name, value));
        records.collect::<Vec<_>>()
    };
    let scenario = case.files.get("scenario").map(records).unwrap_or_default();
    let others = case.files.iter().filter_map(|(name, settings)| {
        let (_, extension) = name.rsplit_once('.')?;
        let class = CLASSES.iter().find(|it| it.extension == extension)?;
        Some((name.to_lowercase(), encode(class, records(settings))))
    });
    let mut parts: BTreeMap<_, _> = others.collect();
    parts.insert("room.map".to_owned(), encode(&MAP, aimbeast_map(&case.map)));
    Files {
        scenario: encode(&SCENARIO, scenario),
        parts,
    }
}
