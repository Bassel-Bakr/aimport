//! Tests for the `.sce` codec.

use super::*;
use crate::recorded::{Table, compare_equal};

/// A small scenario with the quirks of real files: repeated sections,
/// repeated and unknown keys, outer spaces, a comment, a blank line, a
/// line without `=` and a stray carriage return.
const SAMPLE: &str = "Name= Sample \r\n\
    Description=30% smaller \r\r\n\
    Mystery=a=b\r\n\
    Mystery=\r\n\
    \r\n\
    [Bot Profile]\r\n\
    Name=Angry Mosquito \r\n\
    // Note: a comment\r\n\
    [Bot Profile]\r\n\
    Name=773\r\n\
    ADSResetsChargetrue\r\n\
    [Map Data]\r\n\
    {\r\n \"objects\": []\r\n}\r\n";

/// The key and the value of a line keep their spaces.
#[test]
fn lines_are_split_like_in_the_game() {
    Table::read("section_lines").check(&[], 0, |row| {
        let [key, value] = ["key", "value"].map(|column| row.quoted(column));
        let expected = pair(&key, &value);
        compare_equal(Line::parse(&row.quoted("line")), expected)
    });
}

/// Parses text that must be valid.
fn parse(text: &str) -> Document<'_> {
    Document::parse(text).expect("the text is valid")
}

/// Builds a `Key=Value` line.
fn pair<'a>(key: &'a str, value: &'a str) -> Line<'a> {
    Line::Pair {
        key: key.into(),
        value: value.into(),
    }
}

/// Wraps text in the binary save layout.
fn wrap(text: &str) -> Vec<u8> {
    let length = u32::try_from(text.len() + 1).expect("the text is short");
    [
        WRAPPER_MAGIC,
        &length.to_le_bytes(),
        text.as_bytes(),
        b"\0",
        WRAPPER_FOOTER,
    ]
    .concat()
}

/// Encodes text as little-endian UTF-16 with a byte order mark.
fn utf16(text: &str) -> Vec<u8> {
    let units = text.encode_utf16().flat_map(u16::to_le_bytes);
    UTF16_LE_BOM.iter().copied().chain(units).collect()
}

/// Returns the location of the problem that decoding must report.
fn decode_problem(file: &[u8]) -> Location {
    decode_text(file).expect_err("the file is invalid").location
}

/// Returns the location of the problem that parsing must report.
fn parse_problem(text: &str) -> Location {
    Document::parse(text)
        .expect_err("the text is invalid")
        .location
}

/// Order, repeats, unknown keys and outer spaces all survive parsing.
#[test]
fn parse_keeps_every_line() {
    let document = parse(SAMPLE);
    assert_eq!(
        document.top,
        [
            pair("Name", " Sample "),
            pair("Description", "30% smaller \r"),
            pair("Mystery", "a=b"),
            pair("Mystery", ""),
            Line::Other("".into()),
        ]
    );
    let names: Vec<_> = document.sections.iter().map(|s| s.name.as_ref()).collect();
    assert_eq!(names, ["Bot Profile", "Bot Profile"]);
    assert_eq!(
        document.sections[0].lines,
        [
            pair("Name", "Angry Mosquito "),
            Line::Other("// Note: a comment".into()),
        ]
    );
    assert_eq!(
        document.map,
        Map::Json("{\r\n \"objects\": []\r\n}\r\n".into())
    );
}

/// Writing a parsed document gives back the original text.
#[test]
fn write_restores_the_text() {
    assert_eq!(parse(SAMPLE).to_string(), SAMPLE);
    let reflex = "Name=A\r\n[Map Data]\r\nreflex map version 8\r\nglobal";
    assert_eq!(parse(reflex).to_string(), reflex);
}

/// LF files are written with CRLF and then read back as the same document.
#[test]
fn lf_lines_are_written_as_crlf() {
    let document = parse("Name=A\n[Aim Profile]\nName=B\n[Map Data]\n{}");
    let written = document.to_string();
    assert_eq!(
        written,
        "Name=A\r\n[Aim Profile]\r\nName=B\r\n[Map Data]\r\n{}"
    );
    assert_eq!(parse(&written), document);
}

/// Decodes a file that must be valid.
fn decode(file: &[u8]) -> (Encoding, Cow<'_, str>) {
    decode_text(file).expect("the file is valid")
}

/// Every stored form decodes to the same text.
#[test]
fn decode_handles_every_encoding() {
    let text = "Name=Zażółć 🎯";
    let with_bom = [UTF8_BOM, text.as_bytes()].concat();
    assert_eq!(decode(text.as_bytes()), (Encoding::Utf8, text.into()));
    assert_eq!(decode(&with_bom), (Encoding::Utf8Bom, text.into()));
    assert_eq!(decode(&utf16(text)), (Encoding::Utf16Le, text.into()));
    assert_eq!(decode(&wrap(text)), (Encoding::Wrapped, text.into()));
}

/// Undecodable bytes are reported at their offset in the file.
#[test]
fn decode_reports_offsets() {
    let mut lone_surrogate = utf16("ab");
    lone_surrogate.extend(0xd800_u16.to_le_bytes());
    assert_eq!(decode_problem(b"ab\xff"), Location::FileOffset(2));
    assert_eq!(
        decode_problem(b"\xef\xbb\xbfab\xff"),
        Location::FileOffset(5)
    );
    assert_eq!(decode_problem(&lone_surrogate), Location::FileOffset(6));
    assert_eq!(decode_problem(b"\xff\xfea\0b"), Location::FileOffset(4));
}

/// A wrapped file cut anywhere after its magic is a problem, as is an
/// unknown footer or a length past the end of the file.
#[test]
fn damaged_wrapper_is_a_problem() {
    let file = wrap("Name=A");
    for end in WRAPPER_MAGIC.len()..file.len() {
        assert!(decode_text(&file[..end]).is_err(), "cut at {end}");
    }
    let mut footer = file.clone();
    *footer.last_mut().expect("the file has bytes") ^= 1;
    assert_eq!(decode_problem(&footer), Location::FileOffset(19));
    let mut length = file;
    length[8..12].copy_from_slice(&u32::MAX.to_le_bytes());
    assert_eq!(decode_problem(&length), Location::FileOffset(8));
}

/// Malformed text is reported at its line.
#[test]
fn parse_reports_lines() {
    assert_eq!(parse_problem(""), Location::Line(1));
    assert_eq!(
        parse_problem("Name=A\r\n[Bot Profile\r\n"),
        Location::Line(2)
    );
    assert_eq!(parse_problem("Name=A\r\n[Map Data]"), Location::Line(2));
    assert_eq!(
        parse_problem("Name=A\r\n[Map Data]\r\nnonsense"),
        Location::Line(3)
    );
    let json = "Name=A\r\n[Map Data]\r\n{\r\n \"objects\": oops\r\n}";
    let problem = Document::parse(json).expect_err("the map is invalid");
    assert_eq!(
        problem.to_string(),
        "line 4: invalid JSON map: expected value at column 13"
    );
}

/// Cutting a scenario with a JSON map anywhere before its end is a problem.
#[test]
fn truncated_text_is_a_problem() {
    let complete = SAMPLE.trim_end().len();
    for end in 0..complete {
        assert!(Document::parse(&SAMPLE[..end]).is_err(), "cut at {end}");
    }
    assert!(Document::parse(&SAMPLE[..complete]).is_ok());
}

/// Tolerated oddities are listed with their line numbers.
#[test]
fn warnings_give_lines() {
    let text = "Timelimit=60\r\nname=A\r\nName=B\r\n\
        [Mystery]\r\nName=C\r\nstray\r\n[Map Data]\r\n{}";
    let lines: Vec<_> = parse(text).warnings().iter().map(|w| w.location).collect();
    assert_eq!(lines, [1, 3, 4, 6].map(Location::Line));
}

/// The game takes sections in any case, each kind of line ending, and values of several lines. A file without a map has an empty one.
#[test]
fn the_game_loads_more_files() {
    let text = "Name=a\r\rTimelimit=3\n [no section\n[aim PROFILE]\nName=<json>\n[x\n]y\n\n<JSON/>\nKey=<JSON>\nOther=1\n[MAP data]\n{\"a\":\n1}";
    let document = Document::loaded(text).expect("it loads");
    let pair = |key: &'static str, value: &'static str| Line::Pair {
        key: key.into(),
        value: value.into(),
    };
    assert_eq!(
        document.top[..2],
        [pair("Name", "a"), pair("Timelimit", "3")]
    );
    assert_eq!(document.top[2], Line::Other(" [no section".into()));
    let [section] = &document.sections[..] else {
        panic!("there is one section")
    };
    assert_eq!(section.name, "Aim Profile");
    assert_eq!(section.lines, [pair("Name", "[x]y"), pair("Other", "1")]);
    assert_eq!(document.map, Map::Json("{\"a\":\n1}".into()));
    for text in ["", "Name=a", "Name=a\n[Map Data]", "Name=a\n[Map Data]\n\n"] {
        let document = Document::loaded(text).expect("it loads");
        assert_eq!(document.map, Map::Reflex("".into()), "{text:?}");
    }
}

/// The game does not load a scenario with a section that it does not know, or with a JSON map that ends too early.
#[test]
fn the_game_refuses_some_files() {
    for text in [
        "[Other Profile]",
        "[Aim Profile",
        "[Map Data ]",
        "[]",
        "[Map Data]\n{\"a\":",
    ] {
        assert!(Document::loaded(text).is_err(), "{text:?}");
    }
    let problem = Document::loaded("Name=a\n\n[Other]\n").expect_err("nobody knows it");
    assert_eq!(problem.location, Location::Line(3));
}
