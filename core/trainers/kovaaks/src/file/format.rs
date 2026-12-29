//! KovaaKs .sce codec (format spec: docs/kovaaks-sce-format.md).
//!
//! Reading takes two steps: [`decode_text`] undoes the encoding variants and
//! [`Document::parse`] splits the text. Writing is the [`Document`]'s `Display`
//! text, stored as UTF-8 without a byte order mark.

#[cfg(test)]
mod tests;

use std::borrow::Cow;
use std::collections::HashSet;
use std::fmt;

use contracts::problem::{Location, Problem};
use serde_json::value::RawValue;
use support::settings::Key;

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
pub(crate) const MAP_SECTION: &str = "Map Data";

/// What stands for the lines after it, up to [`JSON_END`], as the value of a setting.
const JSON_START: &str = "<JSON>";

/// The line that ends such a value.
const JSON_END: &str = "<JSON/>";

/// Names of the profile sections the game knows (0x1411cc4d0).
const PROFILE_SECTIONS: [&str; 11] = [
    "Aim Profile",
    "Bot Profile",
    "Bot Rotation Profile",
    "Character Profile",
    "Dodge Profile",
    "Weapon Profile",
    "Weapon Ability Profile",
    "Movement Ability Profile",
    "Melee Ability Profile",
    "Recall Ability Profile",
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

/// Extracts the text of a file to play it, and the bytes behind it in a wrapped one. The game loads such a file whatever these are
/// (0x141156760).
pub(crate) fn decode_played(file: &[u8]) -> Result<(Cow<'_, str>, Option<&[u8]>), Problem> {
    if let Some(wrapped) = file.strip_prefix(WRAPPER_MAGIC) {
        let (text, rest) = split_wrapped(wrapped)?;
        return Ok((text.into(), Some(rest)));
    }
    decode_text(file).map(|(_, text)| (text, None))
}

/// Decodes the text of a binary-wrapped file from the bytes after the magic.
fn decode_wrapped(bytes: &[u8]) -> Result<&str, Problem> {
    let (text, footer) = split_wrapped(bytes)?;
    if footer != WRAPPER_FOOTER {
        let offset = WRAPPER_MAGIC.len() + bytes.len() - footer.len();
        let message = "the bytes after the text are not the known wrapper footer";
        return Err(file_problem(offset, message));
    }
    Ok(text)
}

/// Splits the bytes after the magic of a binary-wrapped file into its text and what is behind that.
fn split_wrapped(bytes: &[u8]) -> Result<(&str, &[u8]), Problem> {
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
    Ok((decode_utf8(text, text_offset)?, footer))
}

/// Builds a problem at a byte offset in the file.
fn file_problem(offset: usize, message: impl Into<String>) -> Problem {
    Problem::new(Location::FileOffset(offset), message)
}

/// Builds a problem at a one-based line number.
fn line_problem(number: usize, message: impl Into<String>) -> Problem {
    Problem::new(Location::Line(number), message)
}

/// Splits a text into lines as the game does, each with its place in the text. A line ends at each kind of line ending, and empty ones do not
/// count (0x14149cbe0).
fn full_lines(text: &str) -> Vec<(usize, &str)> {
    let mut end = 0;
    let lines = text.split(['\n', '\r']).map(|line| {
        let start = end;
        end += line.len() + 1;
        (start, line)
    });
    lines.filter(|(_, line)| !line.is_empty()).collect()
}

/// Returns the number of the line at a place in a text.
fn number_at(text: &str, place: usize) -> usize {
    text[..place].matches('\n').count() + 1
}

/// Returns the kind of the section that a line begins, or nothing for the map. The game does not load a file with another line that begins
/// with a bracket (0x1411cc4d0).
fn kind_of(line: &str) -> Result<Option<&'static str>, String> {
    let name = line
        .strip_prefix('[')
        .and_then(|line| line.strip_suffix(']'));
    let is_named = |known: &str| name.is_some_and(|name| name.eq_ignore_ascii_case(known));
    if is_named(MAP_SECTION) {
        return Ok(None);
    }
    let kind = PROFILE_SECTIONS.into_iter().find(|kind| is_named(kind));
    let unknown = || {
        format!(
            "the game does not load this scenario, because it does not know the section {line:?}"
        )
    };
    kind.map(Some).ok_or_else(unknown)
}

/// Reads the first of some lines of a section, and tells how many lines it takes. The lines between `Key=<JSON>` and `<JSON/>` are one value
/// without anything between them. A line that begins such a value without an end has no effect (0x141156550 and 0x141156220).
fn setting<'a>(lines: &[(usize, &'a str)]) -> (Option<Line<'a>>, usize) {
    let Some(((_, first), rest)) = lines.split_first() else {
        return (None, 0);
    };
    let key = match Line::parse(first) {
        Line::Pair { key, value } if value.eq_ignore_ascii_case(JSON_START) => key,
        line => return (Some(line), 1),
    };
    let end = rest
        .iter()
        .position(|(_, line)| line.eq_ignore_ascii_case(JSON_END));
    let Some(end) = end else { return (None, 1) };
    let value: String = rest[..end].iter().map(|(_, line)| *line).collect();
    let value = value.into();
    (Some(Line::Pair { key, value }), end + 2)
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

    /// Reads a text as the game does when it loads a scenario to play it (0x1411cc4d0 and 0x14116a9b0, docs/porting-followup.md, C-107).
    ///
    /// The names of sections count in any case, a file without a map has an empty one, and an unknown section stops it. Unlike [`Self::parse`],
    /// it only keeps what the game takes from the file.
    pub fn loaded(text: &'a str) -> Result<Self, Problem> {
        let lines = full_lines(text);
        let mut top = Vec::new();
        let mut sections: Vec<Section> = Vec::new();
        let mut next = 0;
        while let Some((place, line)) = lines.get(next).copied() {
            if line.starts_with('[') {
                let kind = kind_of(line);
                let kind = kind.map_err(|message| line_problem(number_at(text, place), message))?;
                let Some(kind) = kind else {
                    let map = Map::loaded(text, lines.get(next + 1).map(|(place, _)| *place))?;
                    return Ok(Self { top, sections, map });
                };
                sections.push(Section {
                    name: kind.into(),
                    lines: Vec::new(),
                });
                next += 1;
            } else if let Some(section) = sections.last_mut() {
                let (line, count) = setting(&lines[next..]);
                section.lines.extend(line);
                next += count;
            } else {
                top.push(Line::parse(line));
                next += 1;
            }
        }
        let map = Map::loaded(text, None)?;
        Ok(Self { top, sections, map })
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

    /// Takes the map whose first line is at a place in a text, if there is one. The game reads each one that does not begin with a brace as an old
    /// map (0x141111fe0).
    fn loaded(text: &'a str, start: Option<usize>) -> Result<Self, Problem> {
        let start = start.unwrap_or(text.len());
        let map = &text[start..];
        if map.starts_with('{') {
            check_json(map, number_at(text, start))?;
            Ok(Self::Json(map.into()))
        } else {
            Ok(Self::Reflex(map.into()))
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
