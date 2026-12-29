//! Checks the format of files with recordings.

use super::*;

/// Builds two recordings, one with a name that is not in ASCII and one without a step. Nobody jumps or falls in them, so they are on the ground.
fn recordings() -> Vec<Recording> {
    let step = |time, forward, right| Step {
        time,
        forward,
        right,
        mode: ON_GROUND,
        ..Step::default()
    };
    let last = Step {
        jumps: true,
        crouches: true,
        ..step(1.5, 0.0, 0.0)
    };
    vec![
        Recording {
            name: "Schräg".to_owned(),
            steps: vec![step(0.0, 1.0, -1.0), step(0.5, -1.0, 0.0), last],
        },
        Recording {
            name: "Empty".to_owned(),
            steps: Vec::new(),
        },
    ]
}

/// A written file has the same recordings when it is read again.
#[test]
fn written_recordings_come_back() {
    assert_eq!(read(&write(&recordings())), Ok(recordings()));
}

/// A step has as many bytes as in the files of the game.
#[test]
fn steps_are_as_long_as_those_of_the_game() {
    assert_eq!(step_bytes(&Step::default()).len(), 273);
}

/// The compressed part of a file has the same bytes as the plain one, also in several chunks.
#[test]
fn both_parts_are_the_same() {
    let plain: Vec<_> = (0..CHUNK + 1000).map(|index| (index % 251) as u8).collect();
    let bytes = packed(&plain);
    let sizes = 8 * (1 + 1 + 2 + 2 * 2);
    let mut rest = &bytes[sizes..];
    let mut found = Vec::new();
    while !rest.is_empty() {
        let mut decoder = flate2::bufread::ZlibDecoder::new(rest);
        std::io::Read::read_to_end(&mut decoder, &mut found).expect("the chunk is whole");
        rest = decoder.into_inner();
    }
    assert_eq!(found, plain);
}

/// A file that ends too early is damaged, but nobody looks behind its end.
#[test]
fn damaged_files_are_found() {
    let file = write(&recordings());
    for length in 0..file.len() {
        assert!(read(&file[..length]).is_err(), "{length}");
    }
    assert_eq!(read(&[file, vec![0]].concat()), Ok(recordings()));
}

/// Profiles find a recording by the name in front of it, and the last one with a name counts.
#[test]
fn names_in_front_count() {
    let [first, ..] = &recordings()[..] else {
        panic!("there are some")
    };
    let last = Recording {
        steps: Vec::new(),
        ..first.clone()
    };
    let list = |all: &[&Recording]| {
        let named = all
            .iter()
            .flat_map(|it| [text("Way"), write_one(it)].concat());
        [length(all.len()).to_vec(), named.collect()].concat()
    };
    let plain = list(&[first, &last]);
    let file = [
        &START.to_le_bytes()[..],
        &plain,
        &long(0),
        &END.to_le_bytes(),
    ]
    .concat();
    let found = read(&file).expect("it is whole");
    assert_eq!(found.len(), 1);
    assert_eq!((found[0].name.as_str(), found[0].steps.len()), ("Way", 0));
}

/// A wrapped scenario has its recordings behind its text, and plays without damaged ones.
#[test]
fn wrapped_scenarios_have_recordings() {
    let plain = {
        let file = write(&recordings());
        let mut reader = Reader { file: &file, at: 4 };
        named(&mut reader).expect("it is whole");
        file[4..reader.at].to_vec()
    };
    let rest = [
        &BEHIND_TEXT.to_le_bytes()[..],
        &long(plain.len()),
        &packed(&plain),
        &END.to_le_bytes(),
    ]
    .concat();
    assert_eq!(behind_text(&rest), recordings());
    assert_eq!(behind_text(&rest[..rest.len() / 2]), []);
    assert_eq!(behind_text(&[]), []);
}
