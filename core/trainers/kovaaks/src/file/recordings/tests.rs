//! Checks the format of files with recordings.

use super::*;

/// Builds two recordings, one with a name that is not in ASCII and one without a step.
fn recordings() -> Vec<Recording> {
    let step = |time, forward, right| Step {
        time,
        forward,
        right,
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

/// A file that ends too early is damaged, and so is one with something after its end.
#[test]
fn damaged_files_are_found() {
    let file = write(&recordings());
    for length in 0..file.len() {
        assert!(read(&file[..length]).is_err(), "{length}");
    }
    assert!(read(&[file, vec![0]].concat()).is_err());
}
