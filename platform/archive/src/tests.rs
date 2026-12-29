//! Tests with files that are made up here. Nothing in them is from a game.

use super::index::Archive;
use super::package::Package;
use super::samples::{Draft, Memory, archive, floats, numbers, text};
use super::*;
use geometry::space::Point;
use kovaaks::models::{Figure, Found};

/// Returns the two parts of a file that is no package.
fn parts() -> [Vec<u8>; 2] {
    [(0..=255).collect(), vec![7; 1_000]]
}

/// Opens an archive with one file after some of its bytes from the end were changed.
fn open_changed(changes: &[(usize, u8)]) -> Result<Vec<u8>, String> {
    let mut content = archive(vec![("/Game/Made/File", parts())], false);
    let end = content.len();
    for (place, byte) in changes {
        content[end - place] = *byte;
    }
    Archive::open(Memory(content))?.read(&format!("{}Made/File.uasset", ARCHIVE.content[0]))
}

/// Files come out as they went in, whether they are compressed or not, and capital letters do not matter.
#[test]
fn files_are_found_and_read() {
    for is_packed in [false, true] {
        let content = archive(
            vec![("/Game/Made/File", parts()), ("/Game/Other", parts())],
            is_packed,
        );
        let mut archive = Archive::open(Memory(content)).expect("the archive is whole");
        let path = format!("{}Made/File", ARCHIVE.content[0]);
        let read = [".uasset", ".uexp"].map(|ending| archive.read(&format!("{path}{ending}")));
        assert_eq!(read, parts().map(Ok));
        assert_eq!(
            archive.read(&format!("{path}.UASSET").to_uppercase()),
            Ok(parts()[0].clone())
        );
        let missing = archive.read("nothing").expect_err("there is no such file");
        assert_eq!(missing, "nothing is not in the archive");
    }
}

/// An archive that is encrypted, has another format or is no archive gives a reason.
#[test]
fn unknown_archives_give_a_reason() {
    let after_format = 160 + 20 + 8 + 8;
    assert_eq!(open_changed(&[]), Ok(parts()[0].clone()));
    let secret = open_changed(&[(after_format + 4 + 4 + 1, 1)]);
    assert_eq!(
        secret,
        Err("the index of the archive is encrypted".to_owned())
    );
    let newer = open_changed(&[(after_format + 4, 12)]);
    assert!(newer.is_err_and(|reason| reason.contains("format 12")));
    let other = open_changed(&[(after_format + 8, 0)]);
    assert!(other.is_err_and(|reason| reason.contains("no archive")));
    assert!(Archive::open(Memory(vec![0; 20])).is_err_and(|reason| reason.contains("too short")));
}

/// Writes a file that lists models by the paths of their files.
fn pack(paths: &[&str]) -> [Vec<u8>; 2] {
    let mut draft = Draft::default();
    let class = draft.foreign("CharacterModelPackDataAsset", 0);
    let models: Vec<_> = paths
        .iter()
        .map(|path| {
            let file = draft.foreign(path, 0);
            draft.foreign("Made", file)
        })
        .collect();
    let content = [
        numbers([models.len() as i32]),
        models.iter().flat_map(|model| numbers([*model])).collect(),
    ]
    .concat();
    let models = draft.setting("Models", "ArrayProperty", Some("ObjectProperty"), &content);
    draft.own("Pack", class, &[models], &numbers([0]));
    draft.files()
}

/// Writes the file of a model without an animation, whose mesh is in another file.
fn model() -> [Vec<u8>; 2] {
    let mut draft = Draft::default();
    let [inner, outer] = [
        "MetaSkeletalCharacterModel",
        "MetaSkeletalCharacterModelDataAsset",
    ]
    .map(|class| draft.foreign(class, 0));
    let path = |draft: &mut Draft, name: &str, path: &str| {
        let content = [draft.name(path), numbers([0])].concat();
        draft.setting(name, "SoftObjectProperty", None, &content)
    };
    let settings = [
        path(&mut draft, "SkeletalMesh", "/Game/Made/Mesh.Mesh"),
        draft.setting("MeshBodyDiameter", "FloatProperty", None, &floats([40.0])),
        draft.setting("MeshFullHeight", "FloatProperty", None, &floats([100.0])),
        draft.setting(
            "FixupMeshRotation",
            "StructProperty",
            Some("Rotator"),
            &floats([0.0, -90.0, 0.0]),
        ),
        draft.setting(
            "FixupMeshPositionalOffset",
            "StructProperty",
            Some("Vector"),
            &floats([0.0, 0.0, -50.0]),
        ),
        draft.setting("Name", "StrProperty", None, &text("Made Up")),
    ];
    draft.own("CharacterModel", inner, &settings, &numbers([0]));
    let class = path(
        &mut draft,
        "CharacterModelBlueprintClass",
        "/Game/Any.DefaultSkeletalCharacterModelBP_C",
    );
    draft.own("Model", outer, &[class], &numbers([0]));
    draft.files()
}

/// Writes a mesh with three bones, of which the last one carries nothing. Its bodies are in another file.
fn mesh() -> [Vec<u8>; 2] {
    let mut draft = Draft::default();
    let class = draft.foreign("SkeletalMesh", 0);
    let file = draft.foreign("/Game/Made/Bodies", 0);
    let bodies = draft.foreign("Bodies", file);
    let bodies = draft.setting("PhysicsAsset", "ObjectProperty", None, &numbers([bodies]));
    let names = ["First", "Second", "Third"].map(|name| draft.name(name));
    let bones: Vec<_> = names
        .iter()
        .zip([-1, 0, 1])
        .flat_map(|(name, parent)| [name.clone(), numbers([parent])].concat())
        .collect();
    let place = |x: f32| floats([0.0, 0.0, 0.0, 1.0, x, 0.0, 0.0, 1.0, 1.0, 1.0]);
    let places = [place(1.0), place(2.0), place(3.0)].concat();
    let by_name: Vec<_> = names
        .iter()
        .zip(0..)
        .flat_map(|(name, index)| [name.clone(), numbers([index])].concat())
        .collect();
    let looks = [numbers([0]), vec![0; 2], vec![0; 28], numbers([0])].concat();
    let rest = [
        looks,
        numbers([3]),
        bones,
        numbers([3]),
        places,
        numbers([3]),
        by_name,
    ]
    .concat();
    draft.own("Mesh", class, &[bodies], &rest);
    draft.files()
}

/// Writes the bodies of the mesh: a capsule on the second bone.
fn bodies() -> [Vec<u8>; 2] {
    let mut draft = Draft::default();
    let [asset, body] = ["PhysicsAsset", "SkeletalBodySetup"].map(|class| draft.foreign(class, 0));
    let bone = draft.name("Second");
    let capsule = vec![
        draft.setting(
            "Center",
            "StructProperty",
            Some("Vector"),
            &floats([0.0, 5.0, 0.0]),
        ),
        draft.setting(
            "Rotation",
            "StructProperty",
            Some("Rotator"),
            &floats([10.0, 20.0, 30.0]),
        ),
        draft.setting("Radius", "FloatProperty", None, &floats([4.0])),
        draft.setting("Length", "FloatProperty", None, &floats([12.0])),
    ];
    let capsules = draft.parts("SphylElems", &[capsule]);
    let settings = [
        draft.setting("BoneName", "NameProperty", None, &bone),
        draft.inside("AggGeom", &[capsules]),
    ];
    let body = draft.own("Body", body, &settings, &[]);
    let list = draft.setting(
        "SkeletalBodySetups",
        "ArrayProperty",
        Some("ObjectProperty"),
        &numbers([1, body]),
    );
    draft.own("Bodies", asset, &[list], &[]);
    draft.files()
}

/// Reads all models of an archive with one model, whose mesh can be left out.
fn found(has_mesh: bool) -> Found {
    let packs: Vec<_> = ARCHIVE
        .packs
        .iter()
        .map(|path| (path.as_str(), pack(&["/Game/Made/Model"])))
        .collect();
    let mut files = [
        packs,
        vec![
            ("/Game/Made/Model", model()),
            ("/Game/Made/Bodies", bodies()),
        ],
    ]
    .concat();
    if has_mesh {
        files.push(("/Game/Made/Mesh", mesh()));
    }
    models::read(&mut Archive::open(Memory(archive(files, true)))?)
}

/// A model without an animation has its sizes, and the bones that its capsules need.
#[test]
fn models_are_read() {
    let models = found(true).expect("the archive is whole");
    let model = models["Made Up"].as_ref().expect("the model is whole");
    let Figure {
        width,
        height,
        stands,
        lift,
        turn,
        is_even,
        ..
    } = model;
    assert_eq!(
        (*width, *height, *stands, *lift, *turn, *is_even),
        (40.0, 100.0, false, -50.0, [0.0, 0.0, -90.0], false)
    );
    assert!(model.motions.is_none() && model.head.is_none() && model.fixed.is_empty());
    let names: Vec<_> = model
        .bones
        .iter()
        .map(|bone| (bone.name.as_str(), bone.parent, bone.place.x))
        .collect();
    assert_eq!(names, [("First", None, 1.0), ("Second", Some(0), 2.0)]);
    let [capsule] = model.capsules[..] else {
        panic!("there is one capsule");
    };
    assert_eq!(
        (capsule.bone, capsule.radius, capsule.length),
        (1, 4.0, 12.0)
    );
    assert_eq!(
        (capsule.middle, capsule.turn),
        (Point::new(0.0, 5.0, 0.0), [30.0, 10.0, 20.0])
    );
}

/// If a file of a model is missing, only this model is, and the reason names the file.
#[test]
fn a_missing_mesh_only_takes_its_model_away() {
    let models = found(false).expect("the lists are there");
    let reason = models["Made Up"].as_ref().expect_err("its mesh is missing");
    assert!(
        reason.contains("Made/Mesh.uasset is not in the archive"),
        "{reason}"
    );
}

/// Writes the head of keys: their format, their flags and their number.
fn head(format: u32, flags: u32, count: u32) -> Vec<u8> {
    (format << 28 | flags << 24 | count).to_le_bytes().to_vec()
}

/// Writes a sequence with two bones and 5 frames.
fn sequence() -> [Vec<u8>; 2] {
    let mut draft = Draft::default();
    let class = draft.foreign("AnimSequence", 0);
    let settings = [
        draft.setting("NumFrames", "IntProperty", None, &numbers([5])),
        draft.setting("SequenceLength", "FloatProperty", None, &floats([2.0])),
    ];
    let halves = [[32_767_u16, 32_767, 32_767], [65_534, 32_767, 32_767]].concat();
    let halves: Vec<_> = halves.iter().flat_map(|half| half.to_le_bytes()).collect();
    let share = 1_022_u32 | 1_023 << 10 | 2_046 << 21;
    let keys = [
        [head(1, 7, 1), floats([1.0, 2.0, 3.0])].concat(),
        [head(2, 7 | 8, 2), halves, vec![0, 3, 0, 0]].concat(),
        [
            head(3, 5, 1),
            floats([10.0, 2.0, 20.0, 4.0]),
            share.to_le_bytes().to_vec(),
        ]
        .concat(),
    ];
    let [first, second, third] =
        [0, 1, 2].map(|index| keys[..index].iter().map(Vec::len).sum::<usize>() as i32);
    let offsets = numbers([first, second, third, -1]);
    let stream = keys.concat();
    let blob = [offsets, stream.clone()].concat();
    let rest = [
        [
            numbers([0]),
            vec![0; 16 + 2],
            numbers([1, 0, 2, 0, 1, 0, blob.len() as i32, 0]),
            blob,
        ]
        .concat(),
        [
            text("way"),
            text("curves"),
            numbers([0, 5]),
            vec![2, 6, 6, 6],
        ]
        .concat(),
        numbers([stream.len() as i32, 4, 0, 2, 0]),
    ];
    draft.own("Sequence", class, &settings, &rest.concat());
    draft.files()
}

/// The keys of a sequence come out in all three formats, and what a bone lacks is empty.
#[test]
fn keys_are_unpacked() {
    let file = Package::read(sequence()).expect("the file is whole");
    let read = sequences::read(&file, &["Root", "Arm"]).expect("the sequence is whole");
    assert_eq!(
        (
            read.length,
            read.frames,
            read.pace,
            read.is_extra,
            read.has_scales
        ),
        (2.0, 5, 1.0, false, false)
    );
    let [root, arm] = &read.tracks[..] else {
        panic!("there are two bones");
    };
    assert_eq!((root.bone.as_str(), arm.bone.as_str()), ("Root", "Arm"));
    assert_eq!(root.places.values, [Point::new(1.0, 2.0, 3.0)]);
    let turns: Vec<_> = root
        .turns
        .values
        .iter()
        .map(|turn| [turn.x, turn.y, turn.z, turn.w].map(f64::round))
        .collect();
    assert_eq!(turns, [[0.0, 0.0, 0.0, 1.0], [1.0, 0.0, 0.0, 0.0]]);
    assert_eq!(root.turns.frames, [0, 3]);
    assert_eq!(arm.places.values, [Point::new(12.0, 0.0, 24.0)]);
    assert!(arm.turns.values.is_empty() && arm.scales.values.is_empty());
}

/// A sequence for a skeleton with fewer bones is an error.
#[test]
fn unknown_bones_are_an_error() {
    let file = Package::read(sequence()).expect("the file is whole");
    let reason = sequences::read(&file, &["Root"]).expect_err("the second bone is missing");
    assert!(
        reason.contains("a bone that its skeleton does not have"),
        "{reason}"
    );
}
