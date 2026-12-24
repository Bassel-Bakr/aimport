//! Keeps the settings of shapes in the file, as comments that the game skips (docs/builder.md).

#[cfg(test)]
mod tests;

use crate::editing::path::CHARACTER;
use crate::file::format::{Line, Section};
use crate::map::pieces::marks::Mark;

/// How such a comment begins.
const START: &str = "// AimPort shape ";

/// Reads such a comment. One that is damaged says nothing.
fn read(line: &Line) -> Option<Mark> {
    let text = match line {
        Line::Other(text) => text.strip_prefix(START)?,
        Line::Pair { .. } => return None,
    };
    serde_json::from_str(text).ok()
}

/// Writes a comment without any `=`, which would make it a setting.
fn write<'a>(mark: &Mark) -> Option<Line<'a>> {
    let text = serde_json::to_string(mark).ok()?;
    Some(Line::Other(
        (START.to_owned() + &text.replace('=', "\\u003d")).into(),
    ))
}

/// Takes all comments out of the file.
pub(super) fn take(sections: &mut [Section]) -> Vec<Mark> {
    let mut marks = Vec::new();
    for section in sections {
        marks.extend(section.lines.iter().filter_map(read));
        section.lines.retain(|line| read(line).is_none());
    }
    marks
}

/// Puts comments into the first character, where the game writes its own.
pub(super) fn put(sections: &mut [Section], marks: &[Mark]) {
    let mut sections = sections.iter_mut();
    let Some(section) = sections.find(|section| section.name == CHARACTER) else {
        return;
    };
    let lines = &mut section.lines;
    let is_blank = |line: &Line| matches!(line, Line::Other(text) if text.trim().is_empty());
    let blanks = lines.iter().rev().take_while(|line| is_blank(line)).count();
    let end = lines.len() - blanks;
    lines.splice(end..end, marks.iter().filter_map(write));
}
