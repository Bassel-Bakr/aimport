//! KovaaKs .sce codec (format spec: docs/kovaaks-sce-format.md).
//!
//! Reading takes two steps: [`decode_text`] undoes the encoding variants and
//! [`Document::parse`] splits the text. Writing is the [`Document`]'s `Display`
//! text, stored as UTF-8 without a byte order mark.

use std::borrow::Cow;
use std::collections::HashSet;
use std::fmt;

use serde_json::value::RawValue;

use crate::problem::{Location, Problem};
use crate::settings::Key;

/// Byte order mark of a UTF-8 file.
const UTF8_BOM: &[u8] = b"\xef\xbb\xbf";

/// Byte order mark of a little-endian UTF-16 file.
const UTF16_LE_BOM: &[u8] = b"\xff\xfe";

/// First bytes of a file wrapped in a binary save; a 4-byte text length follows.
const WRAPPER_MAGIC: &[u8] = b"\xe6\xac\x5b\xf5\x01\x00\x00\x00";

/// Bytes after the text of a wrapped file: an empty compressed save block, the
/// same in every known file.
const WRAPPER_FOOTER: &[u8] = b"\x0e\x16\x28\x4a\x04\x00\x00\x00\x00\x00\x00\x00\
\xc1\x83\x2a\x9e\x00\x00\x00\x00\x00\x00\x02\x00\x00\x00\x00\x00\
\x0c\x00\x00\x00\x00\x00\x00\x00\x04\x00\x00\x00\x00\x00\x00\x00\
\x0c\x00\x00\x00\x00\x00\x00\x00\x04\x00\x00\x00\x00\x00\x00\x00\
\x78\x9c\x63\x60\x60\x60\x00\x00\x00\x04\x00\x01\x98\x35\xc7\x2b";

/// Name of the final section, which holds the map instead of keys.
const MAP_SECTION: &str = "Map Data";

/// Names of the profile sections the game writes.
const PROFILE_SECTIONS: [&str; 10] = [
    "Aim Profile",
    "Bot Profile",
    "Bot Rotation Profile",
    "Character Profile",
    "Dodge Profile",
    "Weapon Profile",
    "Weapon Ability Profile",
    "Movement Ability Profile",
    "Melee Ability Profile",
    "Sprint Ability Profile",
];

/// How a `.sce` file stores its text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Encoding {
    /// UTF-8 without a byte order mark, the only form written.
    Utf8,
    /// UTF-8 after a byte order mark.
    Utf8Bom,
    /// Little-endian UTF-16 after a byte order mark.
    Utf16Le,
    /// UTF-8 inside a binary save wrapper.
    Wrapped,
}

impl fmt::Display for Encoding {
    /// Writes the encoding's readable name.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Utf8 => "UTF-8",
            Self::Utf8Bom => "UTF-8 with byte order mark",
            Self::Utf16Le => "UTF-16LE with byte order mark",
            Self::Wrapped => "UTF-8 in a binary wrapper",
        })
    }
}

/// Extracts the scenario text from a `.sce` file's bytes.
pub fn decode_text(file: &[u8]) -> Result<(Encoding, Cow<'_, str>), Problem> {
    if let Some(text) = file.strip_prefix(UTF8_BOM) {
        Ok((Encoding::Utf8Bom, decode_utf8(text, UTF8_BOM.len())?.into()))
    } else if let Some(units) = file.strip_prefix(UTF16_LE_BOM) {
        Ok((Encoding::Utf16Le, decode_utf16(units)?.into()))
    } else if let Some(wrapped) = file.strip_prefix(WRAPPER_MAGIC) {
        Ok((Encoding::Wrapped, decode_wrapped(wrapped)?.into()))
    } else {
        Ok((Encoding::Utf8, decode_utf8(file, 0)?.into()))
    }
}

/// Decodes UTF-8 bytes that start at file offset `start`.
fn decode_utf8(bytes: &[u8], start: usize) -> Result<&str, Problem> {
    str::from_utf8(bytes)
        .map_err(|error| file_problem(start + error.valid_up_to(), "the text is not valid UTF-8"))
}

/// Decodes the UTF-16 bytes that follow the byte order mark.
fn decode_utf16(bytes: &[u8]) -> Result<String, Problem> {
    let (units, odd) = bytes.as_chunks::<2>();
    let mut offset = UTF16_LE_BOM.len();
    let mut text = String::with_capacity(units.len());
    for decoded in char::decode_utf16(units.iter().map(|unit| u16::from_le_bytes(*unit))) {
        let character =
            decoded.map_err(|_| file_problem(offset, "the text has an unpaired surrogate"))?;
        offset += character.len_utf16() * 2;
        text.push(character);
    }
    if odd.is_empty() {
        Ok(text)
    } else {
        Err(file_problem(offset, "the text ends inside a character"))
    }
}

/// Decodes the text of a binary-wrapped file from the bytes after the magic.
fn decode_wrapped(bytes: &[u8]) -> Result<&str, Problem> {
    let length_offset = WRAPPER_MAGIC.len();
    let (length, rest) = bytes
        .split_first_chunk::<4>()
        .ok_or_else(|| file_problem(length_offset, "the file ends before the text length"))?;
    let length = u32::from_le_bytes(*length) as usize;
    let (text, footer) = rest.split_at_checked(length).ok_or_else(|| {
        let message = format!(
            "the text length is {length}, but {} bytes follow",
            rest.len()
        );
        file_problem(length_offset, message)
    })?;
    let text_offset = length_offset + 4;
    let text = text
        .strip_suffix(b"\0")
        .ok_or_else(|| file_problem(text_offset + length, "the text has no closing NUL"))?;
    if footer != WRAPPER_FOOTER {
        let message = "the bytes after the text are not the known wrapper footer";
        return Err(file_problem(text_offset + length, message));
    }
    decode_utf8(text, text_offset)
}

/// Builds a problem at a byte offset in the file.
fn file_problem(offset: usize, message: impl Into<String>) -> Problem {
    Problem::new(Location::FileOffset(offset), message)
}

/// Builds a problem at a one-based line number.
fn line_problem(number: usize, message: impl Into<String>) -> Problem {
    Problem::new(Location::Line(number), message)
}

/// A parsed `.sce` file. It keeps every line in order, so nothing is lost. All that was read points
/// into the text of the file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Document<'a> {
    /// Lines before the first section: the scenario's own settings.
    pub top: Vec<Line<'a>>,
    /// Profile sections in file order.
    pub sections: Vec<Section<'a>>,
    /// Content of the final `[Map Data]` section.
    pub map: Map<'a>,
}

impl<'a> Document<'a> {
    /// Parses decoded `.sce` text. Lines may end in CRLF or LF.
    pub fn parse(text: &'a str) -> Result<Self, Problem> {
        let mut top = Vec::new();
        let mut sections: Vec<Section> = Vec::new();
        let mut rest = text;
        let mut number = 1;
        while let Some((line, after)) = rest.split_once('\n') {
            let line = line.strip_suffix('\r').unwrap_or(line);
            rest = after;
            match section_name(line, number)? {
                Some(MAP_SECTION) => {
                    let map = Map::parse(rest, number + 1)?;
                    return Ok(Self { top, sections, map });
                }
                Some(name) => sections.push(Section {
                    name: name.into(),
                    lines: Vec::new(),
                }),
                None => sections
                    .last_mut()
                    .map_or(&mut top, |section| &mut section.lines)
                    .push(Line::parse(line)),
            }
            number += 1;
        }
        Err(line_problem(
            number,
            "the file ends before the content of [Map Data]",
        ))
    }

    /// Lists oddities that do not stop the file from being read: unknown
    /// sections, blocks that do not start with `Name`, repeated keys and lines
    /// that are neither a key, a comment nor blank.
    pub fn warnings(&self) -> Vec<Problem> {
        let mut warnings = block_warnings(&self.top, 1);
        let mut header = self.top.len() + 1;
        for section in &self.sections {
            if !PROFILE_SECTIONS.contains(&section.name.as_ref()) {
                warnings.push(line_problem(
                    header,
                    format!("unknown section [{}]", section.name),
                ));
            }
            warnings.extend(block_warnings(&section.lines, header + 1));
            header += section.lines.len() + 1;
        }
        warnings
    }
}

impl fmt::Display for Document<'_> {
    /// Writes the `.sce` text with CRLF line endings, as the game does.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write_lines(f, &self.top)?;
        for section in &self.sections {
            write!(f, "[{}]\r\n", section.name)?;
            write_lines(f, &section.lines)?;
        }
        write!(f, "[{MAP_SECTION}]\r\n{}", self.map.text())
    }
}

/// Writes each line followed by CRLF.
fn write_lines(f: &mut fmt::Formatter<'_>, lines: &[Line]) -> fmt::Result {
    lines.iter().try_for_each(|line| write!(f, "{line}\r\n"))
}

/// Returns the name in a `[Name]` line, or nothing for any other line. A line
/// that only resembles a header is a problem, because its keys would otherwise
/// end up in the section before it.
fn section_name(line: &str, number: usize) -> Result<Option<&str>, Problem> {
    if !line.trim_start().starts_with('[') {
        return Ok(None);
    }
    line.strip_prefix('[')
        .and_then(|name| name.strip_suffix(']'))
        .filter(|name| !name.is_empty() && !name.contains(['[', ']']))
        .map(Some)
        .ok_or_else(|| line_problem(number, format!("malformed section header {line:?}")))
}

/// Lists the oddities in one block whose first line has number `first`.
fn block_warnings(lines: &[Line], first: usize) -> Vec<Problem> {
    let mut warnings = Vec::new();
    let mut keys = HashSet::new();
    for (number, line) in (first..).zip(lines) {
        match line {
            Line::Pair { key, .. } => {
                if keys.is_empty() && key != "Name" {
                    let message = format!("the block starts with {key:?} instead of \"Name\"");
                    warnings.push(line_problem(number, message));
                }
                if !keys.insert(Key(key)) {
                    warnings.push(line_problem(number, format!("repeated key {key:?}")));
                }
            }
            Line::Other(text) if text.trim().is_empty() || text.starts_with("//") => {}
            Line::Other(text) => {
                warnings.push(line_problem(number, format!("no \"=\" in {text:?}")));
            }
        }
    }
    warnings
}

/// A named block of settings, such as one `[Bot Profile]`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Section<'a> {
    /// Section name without its brackets.
    pub name: Cow<'a, str>,
    /// Lines after the header, up to the next one.
    pub lines: Vec<Line<'a>>,
}

/// One line before `[Map Data]` that is not a section header.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Line<'a> {
    /// A `Key=Value` line, split at its first `=`.
    Pair {
        /// Text before the `=`.
        key: Cow<'a, str>,
        /// Text after the `=`, with its spaces.
        value: Cow<'a, str>,
    },
    /// A line without `=`: blank, a comment or a malformed setting.
    Other(Cow<'a, str>),
}

impl<'a> Line<'a> {
    /// Splits a line without its line ending.
    fn parse(line: &'a str) -> Self {
        match line.split_once('=') {
            Some((key, value)) => Self::Pair {
                key: key.into(),
                value: value.into(),
            },
            None => Self::Other(line.into()),
        }
    }
}

impl fmt::Display for Line<'_> {
    /// Writes the line as it was read, without a line ending.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Pair { key, value } => write!(f, "{key}={value}"),
            Self::Other(text) => f.write_str(text),
        }
    }
}

/// Map geometry, kept as the exact text after the `[Map Data]` line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Map<'a> {
    /// One JSON object.
    Json(Cow<'a, str>),
    /// A Reflex Arena text map.
    Reflex(Cow<'a, str>),
}

impl<'a> Map<'a> {
    /// Recognizes the map text that starts at line `first`, and checks that a
    /// JSON map is complete. The Reflex format has no end marker to check.
    fn parse(text: &'a str, first: usize) -> Result<Self, Problem> {
        let start = text.trim_start();
        if start.starts_with('{') {
            check_json(text, first)?;
            Ok(Self::Json(text.into()))
        } else if start.starts_with("reflex map") {
            Ok(Self::Reflex(text.into()))
        } else {
            let message = "the map is neither a JSON object nor a Reflex map";
            Err(line_problem(first, message))
        }
    }

    /// Returns the map text.
    pub fn text(&self) -> &str {
        match self {
            Self::Json(text) | Self::Reflex(text) => text,
        }
    }
}

/// Checks that `text`, which starts at line `first`, is one JSON value.
fn check_json(text: &str, first: usize) -> Result<(), Problem> {
    serde_json::from_str::<&RawValue>(text)
        .map(drop)
        .map_err(|error| {
            let position = format!(" at line {} column {}", error.line(), error.column());
            let message = error.to_string().replace(&position, "");
            line_problem(
                first + error.line().saturating_sub(1),
                format!("invalid JSON map: {message} at column {}", error.column()),
            )
        })
}

/// Tests for the `.sce` codec.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::games::kovaaks::recorded::{Table, compare_equal};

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
}
