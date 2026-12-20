//! Checks what does something to characters in new maps: launch pads, teleporters, and blocks that kill
//! the player.

use super::*;

/// Number of fields of a launch pad and of a teleporter.
const FIELDS: [usize; 2] = [11, 8];

/// Returns the things of a list, each with its place and its other values.
fn things<'a>(
    map: &'a SaveObject,
    list: &str,
    count: usize,
) -> Result<Vec<(Block, Vec<&'a TagValue>)>, String> {
    let Value::Structs(found) = record(map, list)? else {
        return Err(format!("{list} has the wrong type"));
    };
    let things = found.elements.iter().map(|tags| {
        let Some(TagValue::Transform(place)) = tags.first().map(|tag| &tag.value) else {
            return Err(format!("{list} has something without a place"));
        };
        if tags.len() != count {
            return Err(format!("something in {list} has {} fields", tags.len()));
        }
        let block = block("/Game/Aimbeast/Editor/Blocks/Thing.Thing_C", place)?;
        Ok((block, tags[1..].iter().map(|tag| &tag.value).collect()))
    });
    things.collect()
}

/// Checks the launch pads and teleporters, and takes the blocks that kill the player out of the visible
/// ones, because they stop nothing. Returns what is worth counting.
pub fn check(map: &SaveObject, blocks: &mut Vec<Block>) -> Result<Vec<String>, String> {
    let count = blocks.len();
    blocks.retain(|block| block.kind != "Kill_Block");
    let deadly = count - blocks.len();
    let pads = things(map, "JumpPads", FIELDS[0])?;
    for (_, values) in &pads {
        let numbers = values[1..].iter().map(|value| match value {
            TagValue::Float(number) if number.is_finite() => Some(*number),
            _ => None,
        });
        let numbers: Option<Vec<_>> = numbers.collect();
        let is_usable = numbers.is_some_and(|numbers| numbers[0] > 0.0 && numbers[1] > 0.0);
        if values[0] != &TagValue::Bool(false) || !is_usable {
            return Err(format!("a launch pad has {values:?}"));
        }
    }
    let doors = things(map, "Teleporters", FIELDS[1])?;
    for (number, (_, values)) in (1..).zip(&doors) {
        check_teleporter(number, values, doors.len())?;
    }
    let counts = [
        (pads.len(), "launch pads"),
        (doors.len(), "teleporters"),
        (deadly, "blocks that kill the player"),
    ];
    let counts = counts.iter().filter(|(count, _)| *count > 0);
    Ok(counts.map(|(_, name)| format!("Map: {name}")).collect())
}

/// Checks that a teleporter has its own number, and that its way out is another one.
fn check_teleporter(number: i32, values: &[&TagValue], count: usize) -> Result<(), String> {
    let list = |value: &TagValue| match value {
        TagValue::Opaque { body, .. } => Some(body.clone()),
        _ => None,
    };
    let [ways, weights] = [values[5], values[6]].map(list);
    let usable = ways.zip(weights).is_some_and(|(ways, weights)| {
        let to = ways.get(4..8).and_then(|bytes| bytes.try_into().ok());
        let to = to.map(i32::from_le_bytes);
        let leads = to.is_none_or(|to| to != number && (1..=count as i32).contains(&to));
        ways.len() == weights.len() && ways.len() == 4 + 4 * usize::from(to.is_some()) && leads
    });
    let is_hidden = values[0] == &TagValue::Bool(false);
    if values[4] != &TagValue::Int(number) || !usable || !is_hidden {
        return Err(format!("teleporter {number} has {values:?}"));
    }
    Ok(())
}
