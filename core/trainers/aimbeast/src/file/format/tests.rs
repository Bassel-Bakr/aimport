//! Tests for the codec of save files.

use super::*;
use crate::AIMBEAST;
use crate::file::schema::{CLASSES, MAP, MOVEMENT, WEAPON};

/// Builds a property.
fn record(name: &'static str, value: Value) -> Record {
    Record {
        name: name.into(),
        value,
    }
}

/// Builds a struct field.
fn tag(name: &'static str, value: TagValue) -> Tag {
    Tag {
        name: name.into(),
        array_index: 0,
        value,
    }
}

/// Builds a struct array.
fn structs(name: &'static str, elements: Vec<Vec<Tag>>) -> StructArray {
    StructArray {
        name: name.into(),
        array_index: 0,
        struct_name: "Entry".into(),
        guid: *b"0123456789abcdef",
        elements,
    }
}

/// Builds struct arrays nested `depth` levels deep.
fn nested(depth: usize) -> StructArray {
    (1..depth).fold(structs("Events", vec![vec![]]), |inner, _| {
        structs("Events", vec![vec![tag("Inner", TagValue::Structs(inner))]])
    })
}

/// Builds a transform that only moves.
fn transform(translation: [f32; 3]) -> TagValue {
    TagValue::Transform(vec![
        tag("Rotation", TagValue::Quat([0.0, 0.0, 0.0, 1.0])),
        tag("Translation", TagValue::Vector(translation)),
        tag("Scale3D", TagValue::Vector([1.0; 3])),
    ])
}

/// Builds a save object of a class.
fn object(class: &Class, records: Vec<Record>) -> SaveObject {
    let mut object = scenario(records);
    object.header.class_path = class.path.into();
    object
}

/// Builds a scenario from its properties.
fn scenario(records: Vec<Record>) -> SaveObject {
    SaveObject {
        header: SaveHeader::default(),
        records,
    }
}

/// Builds a scenario with every kind of property and struct field.
fn sample() -> SaveObject {
    let opaque = TagValue::Opaque {
        type_name: STRUCT_TYPE.into(),
        type_header: b"\x05\0\0\0Axis\0fedcba9876543210".to_vec(),
        body: vec![9; 16],
    };
    let texts = TagValue::Opaque {
        type_name: "ArrayProperty".into(),
        type_header: b"\x0c\0\0\0StrProperty\0".to_vec(),
        body: b"\x01\0\0\0\x02\0\0\0A\0".to_vec(),
    };
    let name = TagValue::Opaque {
        type_name: "NameProperty".into(),
        type_header: Vec::new(),
        body: b"\x02\0\0\0B\0".to_vec(),
    };
    let choice = TagValue::Opaque {
        type_name: "ByteProperty".into(),
        type_header: b"\x06\0\0\0EEase\0".to_vec(),
        body: b"\x04\0\0\0Out\0".to_vec(),
    };
    let triggered = structs(
        "EventsTriggered_28",
        vec![
            vec![tag("Weapon_15", TagValue::Str("PISTOL".into()))],
            vec![
                tag("Rotation", opaque),
                tag("Texts", texts),
                tag("Id", name),
                tag("Ease", choice),
                tag("IsOn?", TagValue::Bool(true)),
                tag("IsOff?", TagValue::Bool(false)),
                tag("Transform_2", transform([1.0, -2.0, 0.5])),
            ],
        ],
    );
    let event = vec![
        tag("EventTrigger_2", TagValue::Str("".into())),
        tag("SessionTime_9", TagValue::Int(45)),
        tag("EventChance_6", TagValue::Float(0.5)),
        tag("EventsTriggered_28", TagValue::Structs(triggered)),
    ];
    scenario(vec![
        record("ScenarioType", Value::Str("CLICKING".into())),
        record("Map", Value::Str("Zażółć".into())),
        record("TimeLimit", Value::Float(60.0)),
        record("OnlyHeadshot?", Value::Bool(true)),
        record("BotNumber", Value::Int(-3)),
        record(
            "SpawnOverlapProtectionBoxScale",
            Value::Vector([1.0, -2.5, 0.0]),
        ),
        record("Bots", Value::Strs(vec!["A".into(), "".into()])),
        record("BotsWeight", Value::Floats(vec![1.0, 0.25])),
        record("BotsGroups", Value::Ints(vec![1, 2])),
        record("Events", Value::Structs(structs("Events", vec![event]))),
        record("Added By A Newer Build", Value::Raw(vec![1, 2, 3])),
        record("Cycle Bot Profiles Only With Events?", Value::Bool(false)),
    ])
}

/// Encodes a scenario that must be valid.
fn encode(scenario: &SaveObject) -> Vec<u8> {
    scenario.encode().expect("the scenario is small")
}

/// Replaces the only occurrence of `from` with equally many bytes.
fn patch(payload: &[u8], from: &[u8], to: &[u8]) -> (Vec<u8>, usize) {
    assert_eq!(from.len(), to.len());
    let mut found = (0..payload.len()).filter(|start| payload[*start..].starts_with(from));
    let start = found.next().expect("the bytes are in the payload");
    assert_eq!(found.next(), None, "the bytes are not unique");
    let mut patched = payload.to_vec();
    patched[start..start + to.len()].copy_from_slice(to);
    (patched, start)
}

/// Asserts that decoding reports a problem at a payload offset.
fn assert_problem(payload: &[u8], offset: usize, message: &str) {
    let problem = SaveObject::decode(payload, &SCENARIO).expect_err("the payload is invalid");
    assert_eq!(problem.location, Location::PayloadOffset(offset));
    assert!(problem.message.contains(message), "{problem}");
}

/// A minimal payload matches the layout in the spec byte for byte.
#[test]
fn encode_matches_the_spec() {
    let payload = encode(&scenario(vec![record(
        "ScenarioType",
        Value::Str("CLICKING".into()),
    )]));
    let expected = [
        b"\x94\0\0\0\x07\0\0\0\x0a\x02\0\0\x04\0\x1b\0\x02\0\0\0\0\0".as_slice(),
        b"\x13\0\0\0++UE4+Release-4.27\0\0\0\0\0\x01",
        b"\x28\0\0\0/Game/Aimbeast/SGOs/Scenario.Scenario_C\0",
        b"\x90\0\0\0\0\0\0\0\x01\0\0\0\0\0\0\0",
        b"\x0d\0\0\0ScenarioType\0\x90\0\0\0\0\0\0\0\x09\0\0\0CLICKING\0",
        b"\0\0\0\0",
    ]
    .concat();
    assert_eq!(payload, expected);
}

/// Every kind of value survives encoding and decoding.
#[test]
fn payload_round_trips() {
    let scenario = sample();
    let payload = encode(&scenario);
    assert_eq!(SaveObject::decode(&payload, &SCENARIO), Ok(scenario));
}

/// Strings keep the form they were stored in, even one the engine would
/// not choose itself.
#[test]
fn strings_keep_their_stored_form() {
    let forms = [
        FString::Narrow(vec![]),
        FString::Narrow(vec![0]),
        FString::Narrow(b"caf\xe9\0".to_vec()),
        FString::Wide(vec![0]),
        FString::Wide(vec![0x41, 0]),
        FString::Wide(vec![0xd800, 0]),
    ];
    for form in forms {
        let scenario = scenario(vec![record("Map", Value::Str(form))]);
        assert_eq!(
            SaveObject::decode(&encode(&scenario), &SCENARIO),
            Ok(scenario)
        );
    }
    assert_eq!(FString::Narrow(b"caf\xe9\0".to_vec()).to_string(), "café");
    assert_eq!(FString::from("Zażółć").to_string(), "Zażółć");
}

/// Text of the program is equal to the same text from a file, and to nothing else.
#[test]
fn known_text_is_like_stored_text() {
    for text in ["", "Map", "Zażółć"] {
        let [known, stored] = [FString::from(text), FString::new(text)];
        assert_eq!(known, stored);
        assert_eq!(stored, known);
        assert_eq!(known.to_string(), text);
        assert_eq!(known.known_name(), stored.known_name());
    }
    let known = FString::from("Map");
    assert_eq!(known, FString::Known("Map"));
    for other in [
        FString::Known("map"),
        FString::Narrow(b"Map".to_vec()),
        FString::Narrow(b"Maps\0".to_vec()),
        FString::Wide(vec![0x4d, 0x61, 0x70, 0]),
    ] {
        assert_ne!(known, other);
        assert_ne!(other, known);
    }
}

/// A payload cut anywhere is a problem.
#[test]
fn truncated_payload_is_a_problem() {
    let payload = encode(&sample());
    for end in 0..payload.len() {
        assert!(
            SaveObject::decode(&payload[..end], &SCENARIO).is_err(),
            "cut at {end}"
        );
    }
}

/// Any single changed byte gives either a problem or a payload that still
/// encodes to the same bytes.
#[test]
fn changed_bytes_never_panic_or_get_lost() {
    let payload = encode(&sample());
    for index in 0..payload.len() {
        for byte in [0x00, 0x01, 0x7f, 0x80, 0xff, payload[index] ^ 1] {
            let mut changed = payload.clone();
            changed[index] = byte;
            if let Ok(scenario) = SaveObject::decode(&changed, &SCENARIO) {
                assert_eq!(encode(&scenario), changed, "byte {index} set to {byte}");
            }
        }
    }
}

/// Damaged fields are reported where they are.
#[test]
fn damaged_fields_give_their_offset() {
    let payload = encode(&sample());
    let (class, _) = patch(&payload, b"Scenario.Scenario_C", b"Scenario.Scenario_X");
    assert_problem(&class, 50, "is not the class of .scen files");
    let (terminator, start) = patch(&payload, b"\x09\0\0\0CLICKING\0", b"\x09\0\0\0CLICKING!");
    assert_problem(&terminator, start, "no closing zero");
    let (count, start) = patch(
        &payload,
        b"\x02\0\0\0\x02\0\0\0A\0",
        b"\xff\xff\xff\xff\x02\0\0\0A\0",
    );
    assert_problem(&count, start + 14, "expected 4 bytes");
    let (size, start) = patch(
        &payload,
        b"IntProperty\0\x04\0\0\0",
        b"IntProperty\0\xff\xff\xff\xff",
    );
    assert_problem(&size, start + 12, "the size -1 is negative");
    let (text, start) = patch(&payload, b"\x05\0\0\0Axis\0", b"\xff\xff\0\0Axis\0");
    assert_problem(&text, start + 4, "expected 65535 bytes");
    let mut tail = payload.clone();
    *tail.last_mut().expect("the payload has bytes") = 1;
    assert_problem(&tail, payload.len() - 4, "expected four zero bytes");
    assert_problem(&[payload, vec![0]].concat(), 0, "the payload size");
}

/// Nesting is limited, so a crafted file cannot exhaust the stack.
#[test]
fn deep_nesting_is_a_problem() {
    let deep = |depth| scenario(vec![record("Events", Value::Structs(nested(depth)))]);
    let allowed = deep(AIMBEAST.file_format.max_depth);
    assert_eq!(
        SaveObject::decode(&encode(&allowed), &SCENARIO),
        Ok(allowed)
    );
    let problem = SaveObject::decode(
        &encode(&deep(AIMBEAST.file_format.max_depth + 1)),
        &SCENARIO,
    )
    .expect_err("it is too deep");
    assert!(problem.message.contains("too many nested"), "{problem}");
}

/// Transforms may hold other structs, so they count as a level.
#[test]
fn deep_transforms_are_a_problem() {
    let deep = |depth| {
        let inner = (1..depth).fold(Vec::new(), |inner, _| {
            vec![tag("Inner", TagValue::Transform(inner))]
        });
        let events = structs("Events", vec![inner]);
        scenario(vec![record("Events", Value::Structs(events))])
    };
    let decode = |object: &SaveObject| SaveObject::decode(&encode(object), &SCENARIO);
    let allowed = deep(AIMBEAST.file_format.max_depth);
    assert_eq!(decode(&allowed), Ok(allowed));
    assert!(decode(&deep(AIMBEAST.file_format.max_depth + 1)).is_err());
}

/// Structs of maps have the layout in the spec, and their sizes.
#[test]
fn map_structs_match_the_spec() {
    let TagValue::Transform(fields) = transform([0.0; 3]) else {
        panic!("it is a transform");
    };
    let mut writer = Writer::default();
    writer.tags(&fields).expect("the transform is small");
    assert_eq!(writer.0.len(), 253);
    let rotation = [
        b"\x09\0\0\0Rotation\0\x0f\0\0\0StructProperty\0\x10\0\0\0\0\0\0\0".as_slice(),
        b"\x05\0\0\0Quat\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0",
        b"\0\0\0\0\0\0\0\0\0\0\0\0\0\0\x80\x3f",
    ];
    assert!(writer.0.starts_with(&rotation.concat()));
    let mut writer = Writer::default();
    let flag = tag("On?", TagValue::Bool(true));
    writer.tag(&flag).expect("the flag is small");
    let expected = b"\x04\0\0\0On?\0\x0d\0\0\0BoolProperty\0\0\0\0\0\0\0\0\0\x01\0";
    assert_eq!(writer.0, expected);
}

/// The class decides the type of a property, and only its own files can be
/// read.
#[test]
fn classes_have_their_own_properties() {
    let transforms = StructArray {
        struct_name: "Transform".into(),
        guid: NO_GUID,
        ..structs("ObjectsTransform", Vec::new())
    };
    let map = object(
        &MAP,
        vec![
            record("Objects", Value::Strs(vec!["/Game/A.A_C".into()])),
            record("ObjectsTransform", Value::Structs(transforms)),
            record("AISpawnPointsGroups", Value::Ints(vec![1])),
            record("TimeLimit", Value::Raw(vec![0; 4])),
            record("GameVersion", Value::Float(1.8)),
        ],
    );
    let payload = encode(&map);
    assert_eq!(SaveObject::decode(&payload, &MAP), Ok(map));
    for class in CLASSES.iter().filter(|class| class.extension != "map") {
        let problem = SaveObject::decode(&payload, class).expect_err("it is a map");
        assert_eq!(problem.location, Location::PayloadOffset(50));
    }
}

/// A number is stored in the same way if its name has spaces. No known file has such a number,
/// but the game reads some.
#[test]
fn names_may_have_spaces() {
    let names = ["CrouchHeightMultiplier", "FB Swap Pause Time Max"];
    let [plain, spaced] = names.map(|name| {
        let file = object(&MOVEMENT, vec![record(name, Value::Float(0.5))]);
        let payload = encode(&file);
        assert_eq!(SaveObject::decode(&payload, &MOVEMENT), Ok(file));
        payload
    });
    let start = plain.windows(22).position(|it| it == names[0].as_bytes());
    let start = start.expect("the name is in the file");
    let renamed = [&plain[..start], names[1].as_bytes(), &plain[start + 22..]].concat();
    assert_eq!(spaced, renamed);
}

/// A list of points has two numbers for each, and nothing else after its header.
#[test]
fn points_have_no_fields() {
    let points = |points: &[[f32; 2]]| {
        let points = StructArray {
            struct_name: "Vector2D".into(),
            guid: NO_GUID,
            ..structs(
                "RecoilPattern",
                points.iter().map(|it| vec![Tag::point(*it)]).collect(),
            )
        };
        object(
            &WEAPON,
            vec![record("RecoilPattern", Value::Structs(points))],
        )
    };
    let [empty, filled] = [&[][..], &[[0.0, 1.5], [-2.0, 3.0]]].map(points);
    let payloads = [&empty, &filled].map(encode);
    assert_eq!(payloads[1].len(), payloads[0].len() + 16);
    let numbers: Vec<_> = [0.0_f32, 1.5, -2.0, 3.0]
        .into_iter()
        .flat_map(f32::to_le_bytes)
        .collect();
    let has_numbers = payloads[1].windows(16).any(|bytes| bytes == numbers);
    assert!(has_numbers);
    for (payload, file) in payloads.iter().zip([empty, filled]) {
        assert_eq!(SaveObject::decode(payload, &WEAPON), Ok(file));
    }
    for end in 0..payloads[1].len() {
        assert!(SaveObject::decode(&payloads[1][..end], &WEAPON).is_err());
    }
}

/// Lists of the other structs without fields only have their numbers too, as the places and turns of containers do.
#[test]
fn bare_structs_have_no_fields() {
    for (name, value, size) in [
        ("Vector", TagValue::Vector([1.0, -2.0, 3.5]), 12),
        ("Rotator", TagValue::Rotator([10.0, 0.0, -90.0]), 12),
        ("Quat", TagValue::Quat([0.0, 0.0, 0.6, 0.8]), 16),
    ] {
        let weapon = |elements| {
            let list = StructArray {
                struct_name: name.into(),
                guid: NO_GUID,
                ..structs("RecoilPattern", elements)
            };
            let list = Value::Structs(list);
            object(&WEAPON, vec![record("RecoilPattern", list)])
        };
        let files = [0, 2].map(|count| weapon(vec![vec![Tag::bare(value.clone())]; count]));
        let payloads = files.each_ref().map(encode);
        assert_eq!(payloads[1].len(), payloads[0].len() + 2 * size, "{name}");
        for (payload, file) in payloads.iter().zip(files) {
            assert_eq!(SaveObject::decode(payload, &WEAPON), Ok(file));
        }
        let cut = &payloads[1][..payloads[1].len() - 1];
        assert!(SaveObject::decode(cut, &WEAPON).is_err(), "{name}");
    }
}

/// Payloads are split at the chunk size and joined again.
#[test]
fn container_round_trips() {
    for (chunk_size, records) in [(4, 3), (5, 2), (10, 1), (100, 1)] {
        let container = Container {
            chunk_size: NonZeroUsize::new(chunk_size).expect("the size is not zero"),
            payload: b"0123456789".to_vec(),
        };
        let file = container.write().expect("memory does not fail");
        let magic = MAGIC.to_le_bytes();
        let found = file.windows(8).filter(|bytes| *bytes == magic).count();
        assert_eq!(found, records, "chunks of {chunk_size}");
        assert_eq!(Container::read(&file), Ok(container));
    }
}

/// A container cut anywhere, or with a damaged header or stream, is a
/// problem.
#[test]
fn damaged_container_is_a_problem() {
    let container = Container {
        chunk_size: NonZeroUsize::new(100).expect("the size is not zero"),
        payload: b"0123456789".to_vec(),
    };
    let file = container.write().expect("memory does not fail");
    for end in 0..file.len() {
        assert!(Container::read(&file[..end]).is_err(), "cut at {end}");
    }
    for index in (0..file.len()).filter(|index| !(8..16).contains(index)) {
        let mut changed = file.clone();
        changed[index] ^= 0xff;
        assert_ne!(Container::read(&changed), Ok(container.clone()), "{index}");
    }
}

/// A compressed stream must be complete and fill its record.
#[test]
fn inflate_checks_the_whole_stream() {
    let mut stream = Vec::new();
    deflate(b"0123456789", &mut stream).expect("bytes can be compressed");
    assert_eq!(inflate(&stream, 10), Ok(b"0123456789".to_vec()));
    assert!(inflate(&stream, 9).is_err());
    assert!(inflate(&stream, 11).is_err());
    assert!(inflate(&[stream.as_slice(), b"x"].concat(), 10).is_err());
    for end in 0..stream.len() {
        assert!(inflate(&stream[..end], 10).is_err(), "cut at {end}");
    }
}

/// A string is some text in any case, with and without its closing zero, and whatever its units are.
#[test]
fn strings_are_compared_in_any_case() {
    let strings = [
        FString::Known("Speed"),
        FString::new("Speed"),
        FString::Narrow(b"SPEED".to_vec()),
        FString::Wide("speed\0".encode_utf16().collect()),
    ];
    for string in strings {
        assert!(string.is("sPeed"), "{string:?}");
        assert!(!string.is("Speeds") && !string.is(""), "{string:?}");
    }
    let odd = FString::Narrow(vec![0xe9, 0]);
    assert!(odd.is("\u{e9}") && !odd.is("e"));
    assert!(FString::new("").is(""));
}
