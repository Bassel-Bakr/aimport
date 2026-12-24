//! Runs the `aimport` command on small files built here.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use aimport_core::games::aimbeast::format::{
    Container, Record, SaveHeader, SaveObject, StructArray, Tag, TagValue, Value,
};
use aimport_core::games::aimbeast::schema::MAP;

/// Writes a file for one test and returns its path.
fn write_file(name: &str, content: &[u8]) -> PathBuf {
    let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    fs::write(&path, content).expect("the test folder is writable");
    path
}

/// Runs the command and returns its success, output and error output.
fn run(subcommand: &str, paths: &[&Path]) -> (bool, String, String) {
    let output = Command::new(env!("CARGO_BIN_EXE_aimport"))
        .arg(subcommand)
        .args(paths)
        .output()
        .expect("the command starts");
    (
        output.status.success(),
        String::from_utf8(output.stdout).expect("the output is UTF-8"),
        String::from_utf8(output.stderr).expect("the error output is UTF-8"),
    )
}

/// Builds a small `.map` file.
fn map_file() -> Vec<u8> {
    let transform = vec![Tag {
        name: "Translation".into(),
        array_index: 0,
        value: TagValue::Vector([0.0, -1.5, 2.0]),
    }];
    let pad = [
        ("Transform_2", TagValue::Transform(transform)),
        ("ShowinGame?_5", TagValue::Bool(true)),
    ];
    let pad = pad.map(|(name, value)| Tag {
        name: name.into(),
        array_index: 0,
        value,
    });
    let pads = StructArray {
        name: "JumpPads".into(),
        array_index: 0,
        struct_name: "Jump_Pad_Struct".into(),
        guid: [0; 16],
        elements: vec![pad.to_vec()],
    };
    let map = SaveObject {
        header: SaveHeader {
            class_path: MAP.path.into(),
            ..SaveHeader::default()
        },
        records: vec![Record {
            name: "JumpPads".into(),
            value: Value::Structs(pads),
        }],
    };
    let payload = map.encode().expect("the map is small");
    let container = Container::from(payload);
    container.write().expect("memory does not fail")
}

/// Builds a small `.scen` file.
fn scen_file() -> Vec<u8> {
    let events = StructArray {
        name: "Events".into(),
        array_index: 0,
        struct_name: "Entry".into(),
        guid: [0; 16],
        elements: vec![vec![Tag {
            name: "EventChance_6".into(),
            array_index: 0,
            value: TagValue::Float(0.5),
        }]],
    };
    let record = |name: &'static str, value| Record {
        name: name.into(),
        value,
    };
    let scenario = SaveObject {
        header: SaveHeader::default(),
        records: vec![
            record("ScenarioType", Value::Str("CLICKING".into())),
            record("Bots", Value::Strs(vec!["A".into(), "B".into()])),
            record("Events", Value::Structs(events)),
            record("Mystery", Value::Raw(vec![1, 255])),
        ],
    };
    let payload = scenario.encode().expect("the scenario is small");
    let container = Container::from(payload);
    container.write().expect("memory does not fail")
}

/// A `.sce` dump shows every key, with outer spaces visible.
#[test]
fn inspect_dumps_sce() {
    let text = b"Name= A \r\n\r\n[Bot Profile]\r\nName=B\r\nstray\r\n[Map Data]\r\n{\r\n}";
    let path = write_file("inspect.sce", text);
    let (success, output, _) = run("inspect", &[&path]);
    assert!(success);
    assert_eq!(
        output,
        "encoding: UTF-8\ntop\n  Name = \" A \"\n[Bot Profile]\n  Name = \"B\"\n  \
         (no key) \"stray\"\n[Map Data] JSON, 2 lines\n"
    );
}

/// A `.scen` dump shows every property, nested structs and unknown bytes.
#[test]
fn inspect_dumps_scen() {
    let path = write_file("inspect.SCEN", &scen_file());
    let (success, output, _) = run("inspect", &[&path]);
    assert!(success);
    let records = output.split_once("records: 4\n").expect("there is a count");
    assert_eq!(
        records.1,
        "  ScenarioType [Str] = \"CLICKING\"\n  Bots [Strs] = [\"A\", \"B\"]\n  \
         Events [Structs Entry] = 1\n    #0\n      EventChance_6 [Float] = 0.5\n  \
         Mystery [Raw] = [01, ff]\n"
    );
}

/// A `.map` dump shows flags and transforms.
#[test]
fn inspect_dumps_maps() {
    let path = write_file("inspect.map", &map_file());
    let (success, output, _) = run("inspect", &[&path]);
    assert!(success);
    let records = output.split_once("records: 1\n").expect("there is a count");
    assert_eq!(
        records.1,
        "  JumpPads [Structs Jump_Pad_Struct] = 1\n    #0\n      Transform_2 [Transform]\n        \
         Translation [Vector] = [0.0, -1.5, 2.0]\n      ShowinGame?_5 [Bool] = true\n"
    );
}

/// A readable file is valid, and its oddities are only warnings.
#[test]
fn validate_accepts_valid_files() {
    let sce = write_file(
        "valid.sce",
        b"Name=A\r\nName=B\r\n[Map Data]\r\nreflex map version 8",
    );
    let (success, output, _) = run("validate", &[&sce]);
    assert!(success);
    assert!(output.contains("line 2: repeated key \"Name\""), "{output}");
    assert!(output.ends_with("valid, 1 warnings\n"), "{output}");
    let scen = write_file("valid.scen", &scen_file());
    let map = write_file("valid.MAP", &map_file());
    for path in [scen, map] {
        let (success, output, _) = run("validate", &[&path]);
        assert!(success);
        assert!(output.ends_with("valid, 0 warnings\n"), "{output}");
    }
}

/// Damaged, missing and foreign files fail with their location.
#[test]
fn validate_rejects_invalid_files() {
    let sce = write_file("invalid.sce", b"Name=A\r\n[Map Data]\r\n{");
    let mut damaged = scen_file();
    damaged.truncate(60);
    let scen = write_file("invalid.scen", &damaged);
    let bot = write_file("invalid.bot", &map_file());
    let other = write_file("other.txt", b"");
    let missing = Path::new("missing.sce");
    for (path, expected) in [
        (sce.as_path(), "line 3: invalid JSON map"),
        (&scen, "file offset 0x30: expected"),
        (&bot, "Map_C\" is not the class of .bot files"),
        (&other, "other.txt: not a .sce or .scen or .bot or"),
        (missing, "missing.sce: "),
    ] {
        let (success, output, error) = run("validate", &[path]);
        assert!(!success);
        assert_eq!(output, "");
        assert!(error.contains(expected), "{error}");
    }
}

/// A small `.sce` file that can be converted.
const SCE: &[u8] = b"ScorePerKill=5\nScorePerKill=5\nPlayerProfile=Me\nAddedBots=A.bot\n\
                     MapName=Box.map\n[Map Data]\nreflex map version 8";

/// Returns a path in the test folder where no file is.
fn free_path(name: &str) -> PathBuf {
    let path = write_file(name, b"");
    fs::remove_file(&path).expect("the test folder is writable");
    path
}

/// Makes the paths free that converting [`SCE`] to a file with this name
/// writes, and returns them with the scenario last.
fn free_paths(output: &str) -> [PathBuf; 5] {
    let name = output.rsplit_once('.').map_or(output, |(name, _)| name);
    let parts = ["no weapon.weap", "Me.char", "A.bot", "Box.map"];
    let [weapon, character, bot, map] = parts.map(|part| free_path(&format!("{name} - {part}")));
    [weapon, character, bot, map, free_path(output)]
}

/// Converting writes valid files and prints the warnings and the report.
#[test]
fn convert_writes_scen() {
    let input = write_file("convert.sce", SCE);
    let outputs = free_paths("new.scen");
    let output = &outputs[4];
    let (success, text, error) = run("convert", &[&input, output]);
    assert!(success, "{error}");
    assert!(text.contains("line 2: repeated key"), "{text}");
    assert!(
        text.contains("ScorePerKill=5 -> ScorePerKill = 5\n"),
        "{text}"
    );
    let written = outputs
        .iter()
        .map(|path| format!("wrote {}\n", path.display()));
    assert!(text.ends_with(&written.collect::<String>()), "{text}");
    for path in &outputs {
        let (_, text, _) = run("validate", &[path]);
        assert!(text.ends_with("valid, 0 warnings\n"), "{text}");
    }
    let (success, text, _) = run("inspect", &[output]);
    assert!(success);
    assert!(text.contains("  Map [Str] = \"new - Box\"\n"), "{text}");
    assert!(
        text.contains("  CharacterProfile [Str] = \"new - Me\"\n"),
        "{text}"
    );
    assert!(text.contains("  Bots [Strs] = [\"new - A\"]\n"), "{text}");
}

/// A thorough conversion does the same if there is nothing to search for, and the help says what it
/// does.
#[test]
fn convert_can_be_thorough() {
    let input = write_file("thorough.sce", SCE);
    let [plain, thorough] = ["plain.scen", "thorough.scen"].map(free_paths);
    let option = Path::new("--thorough");
    for (paths, options) in [(&plain, vec![]), (&thorough, vec![option])] {
        let files = [input.as_path(), paths[4].as_path()];
        let (success, _, error) = run("convert", &[options, files.to_vec()].concat());
        assert!(success, "{error}");
    }
    let [plain, thorough] = [&plain[2], &thorough[2]].map(|path| fs::read(path).ok());
    assert!(plain.is_some() && plain == thorough);
    let (_, text, _) = run("convert", &[Path::new("--help")]);
    assert!(text.contains("--thorough"), "{text}");
}

/// Converting works in the other direction too, and names the scenario after
/// its file.
#[test]
fn convert_writes_sce() {
    let input = write_file("there.sce", SCE);
    let [.., middle] = free_paths("back.scen");
    let (success, _, error) = run("convert", &[&input, &middle]);
    assert!(success, "{error}");
    let output = free_path("back.SCE");
    let (success, text, error) = run("convert", &[&middle, &output]);
    assert!(success, "{error}");
    assert!(
        text.contains("ScorePerKill=5 -> ScorePerKill = 5.0\n"),
        "{text}"
    );
    let (success, text, _) = run("inspect", &[&output]);
    assert!(success);
    assert!(text.contains("  Name = \"back\"\n"), "{text}");
    assert!(text.contains("  MapName = \"back - Box.json\"\n"), "{text}");
    let (_, text, _) = run("validate", &[&output]);
    assert!(text.ends_with("valid, 0 warnings\n"), "{text}");
}

/// The new scenario and all its parts are named after the output file, and the
/// report says that the name changed.
#[test]
fn convert_names_the_parts_after_the_output() {
    let input = write_file("Kov2Old.sce", SCE);
    let outputs = free_paths("Kov2Beast Old.scen");
    let output = &outputs[4];
    let (success, text, error) = run("convert", &[&input, output]);
    assert!(success, "{error}");
    assert!(
        text.contains("the scenario is named after the new file\n"),
        "{text}"
    );
    for path in &outputs {
        assert!(path.exists(), "{}", path.display());
    }
    let (_, text, _) = run("inspect", &[output]);
    assert!(text.contains("\"Kov2Beast Old - Box\""), "{text}");
    assert!(text.contains("\"Kov2Beast Old - Me\""), "{text}");
    assert!(text.contains("[\"Kov2Beast Old - A\"]"), "{text}");
    assert!(!text.contains("Kov2Old"), "{text}");
}

/// A `.sce` gets the name of the output file, not the one inside the input.
#[test]
fn convert_names_the_sce_after_the_output() {
    let input = write_file("Old Name.sce", SCE);
    let [.., middle] = free_paths("Old Name.scen");
    let (success, _, error) = run("convert", &[&input, &middle]);
    assert!(success, "{error}");
    let output = free_path("Beast2Kov Old Name.sce");
    let (success, text, error) = run("convert", &[&middle, &output]);
    assert!(success, "{error}");
    let (_, text_inspected, _) = run("inspect", &[&output]);
    assert!(
        text_inspected.contains("  Name = \"Beast2Kov Old Name\"\n"),
        "{text_inspected}"
    );
    assert!(!text_inspected.contains("\"Old Name\""), "{text_inspected}");
    assert!(
        text.contains("file name Old Name -> Name = Beast2Kov Old Name\n"),
        "{text}"
    );
    assert!(
        text.contains("the scenario is named after the new file\n"),
        "{text}"
    );
}

/// The files that a scenario needs may be in another folder, and converting works
/// without them too.
#[test]
fn convert_finds_files_elsewhere() {
    let input = write_file("away.sce", SCE);
    let [weapon, character, bot, map, middle] = free_paths("away.scen");
    let (success, _, error) = run("convert", &[&input, &middle]);
    assert!(success, "{error}");
    let library = Path::new(env!("CARGO_TARGET_TMPDIR")).join("library");
    let places = [
        (weapon, "Weapons"),
        (character, "Characters"),
        (bot, "Bots"),
        (map, "Maps"),
    ];
    for (file, folder) in places {
        let folder = library.join(folder);
        fs::create_dir_all(&folder).expect("the test folder is writable");
        let name = file.file_name().expect("it is a file");
        fs::rename(&file, folder.join(name)).expect("the file was written");
    }
    let output = free_path("home.sce");
    let (success, text, error) = run("convert", &[&middle, &output]);
    assert!(success, "{error}");
    assert_eq!(text.matches("this file was not found").count(), 4, "{text}");
    let option = Path::new("--files");
    let output = free_path("home.sce");
    let (success, text, error) = run("convert", &[&middle, &output, option, &library]);
    assert!(success, "{error}");
    assert!(!text.contains("this file was not found"), "{text}");
    let output = free_path("home.sce");
    let (success, _, error) = run("convert", &[&middle, &output, option, &middle]);
    assert!(!success);
    assert!(
        error.ends_with("away.scen: this is not a folder\n"),
        "{error}"
    );
    assert!(!output.exists());
}

/// The help lists every known game.
#[test]
fn help_lists_the_games() {
    let (success, text, _) = run("--help", &[]);
    assert!(success);
    assert!(text.contains(".sce  KovaaKs\n"), "{text}");
    assert!(text.contains(".scen  Aimbeast\n"), "{text}");
    assert!(text.contains(".map  Aimbeast\n"), "{text}");
}

/// Converting never replaces a file, and writes nothing if any of its files
/// exists.
#[test]
fn convert_keeps_existing_files() {
    let input = write_file("keep.sce", SCE);
    for index in 0..5 {
        let outputs = free_paths("keep.scen");
        fs::write(&outputs[index], b"mine").expect("the test folder is writable");
        let (success, text, error) = run("convert", &[&input, &outputs[4]]);
        assert!(!success);
        assert_eq!(text, "");
        assert!(error.ends_with(": the file exists already\n"), "{error}");
        for (other, path) in outputs.iter().enumerate() {
            assert_eq!(path.exists(), other == index);
        }
        let content = fs::read(&outputs[index]).expect("the file exists");
        assert_eq!(content, b"mine");
    }
}

/// Returns the path of a folder of the test folder that is not there.
fn free_folder(name: &str) -> PathBuf {
    let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    if path.exists() {
        fs::remove_dir_all(&path).expect("the test folder is writable");
    }
    path
}

/// Returns the names of all files in a folder that have an extension, in their order.
fn names(folder: &Path, extension: &str) -> Vec<String> {
    let files = fs::read_dir(folder).expect("the folder is there");
    let paths = files.map(|file| file.expect("the folder is readable").path());
    let found = paths.filter(|path| path.extension().is_some_and(|it| it == extension));
    let mut names: Vec<_> = found
        .filter_map(|path| Some(path.file_stem()?.to_str()?.to_owned()))
        .collect();
    names.sort();
    names
}

/// Converting a folder does the same as converting each scenario, also those in other folders of
/// it. It leaves out what is for the game already, numbers names that occur twice, and goes on after
/// a scenario that cannot be converted.
#[test]
fn convert_all_converts_folders() {
    let [input, output] = ["folder-in", "folder-out"].map(free_folder);
    fs::create_dir_all(input.join("more")).expect("the test folder is writable");
    let broken = b"[Map Data]\nreflex map version 8";
    for (name, content) in [
        ("One.sce", SCE),
        ("Broken.sce", broken),
        ("more/one.sce", SCE),
        ("more/Two.SCE", SCE),
        ("more/Other.scen", &scen_file()),
        ("more/notes.txt", b"mine"),
    ] {
        fs::write(input.join(name), content).expect("the test folder is writable");
    }
    let options = ["--to", "scen", "--prefix", "New "].map(Path::new);
    let paths = [&[input.as_path(), &output], &options[..]].concat();
    let (success, text, error) = run("convert-all", &paths);
    assert!(!success);
    assert_eq!(
        names(&output, "scen"),
        ["New One", "New Two", "New one (2)"]
    );
    assert!(
        error.starts_with("error: some scenarios could not be converted:\n"),
        "{error}"
    );
    assert!(
        error.ends_with("Broken.sce: the scenario has no PlayerProfile\n"),
        "{error}"
    );
    assert!(text.ends_with("converted scenarios: 3\n"), "{text}");
    assert_eq!(
        text.matches("ScorePerKill=5 -> ScorePerKill = 5\n").count(),
        3
    );
    let alone = free_folder("folder-alone");
    fs::create_dir(&alone).expect("the test folder is writable");
    let (success, _, error) = run(
        "convert",
        &[&input.join("One.sce"), &alone.join("New One.scen")],
    );
    assert!(success, "{error}");
    for file in fs::read_dir(&alone).expect("the folder is there") {
        let file = file.expect("the folder is readable");
        let content = fs::read(output.join(file.file_name())).ok();
        assert_eq!(
            content,
            fs::read(file.path()).ok(),
            "{:?}",
            file.file_name()
        );
    }
}

/// Converting a folder needs a known game and a folder that is there.
#[test]
fn convert_all_needs_a_game_and_a_folder() {
    let [missing, output] = ["folder-missing", "folder-unused"].map(free_folder);
    for (extension, expected) in [
        ("txt", "no game has .txt scenarios"),
        ("scen", "folder-missing: "),
    ] {
        let options = [
            missing.as_path(),
            &output,
            Path::new("--to"),
            Path::new(extension),
        ];
        let (success, _, error) = run("convert-all", &options);
        assert!(!success);
        assert!(error.contains(expected), "{error}");
        assert!(!output.exists());
    }
}

/// Files that cannot be converted fail with a reason and leave no output.
#[test]
fn convert_rejects_other_files() {
    let sce = write_file("reject.sce", SCE);
    let empty = write_file("empty.sce", b"[Map Data]\nreflex map version 8");
    let scen = write_file("reject.scen", &scen_file());
    let map = write_file("reject.map", &map_file());
    let renamed = write_file("renamed.scen", &map_file());
    for (input, output, expected) in [
        (
            &scen,
            "out.sce",
            "reject.scen: the scenario has no TimeLimit",
        ),
        (&sce, "out.sce", "out.sce: the input is already for KovaaKs"),
        (
            &scen,
            "out.scen",
            "out.scen: the input is already for Aimbeast",
        ),
        (
            &sce,
            "out.txt",
            "out.txt: only scenarios can be converted, which are .sce or .scen files",
        ),
        (&sce, "out.map", "out.map: only scenarios can be converted"),
        (
            &map,
            "out.sce",
            "reject.map: only scenarios can be converted",
        ),
        (
            &renamed,
            "out.sce",
            "renamed.scen: payload offset 0x32: \"/Game/Aimbeast/SGOs/Map.Map_C\" is not",
        ),
        (
            &empty,
            "out.scen",
            "empty.sce: the scenario has no PlayerProfile",
        ),
    ] {
        let output = free_path(output);
        let (success, _, error) = run("convert", &[input, &output]);
        assert!(!success);
        assert!(error.contains(expected), "{error}");
        assert!(!output.exists());
    }
}
