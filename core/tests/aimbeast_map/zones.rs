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

/// The blocks that stop nothing: one that kills, and one that ends the run. No installed map has the second one, but the game's list of its files (`AssetRegistry.bin`) has it beside the first one.
const OPEN: [&str; 2] = ["Kill_Block", "End_Game_Block"];

/// Checks the launch pads and teleporters, and takes the blocks that stop nothing out of the visible
/// ones. Returns what is worth counting.
pub fn check(map: &SaveObject, blocks: &mut Vec<Block>) -> Result<Vec<String>, String> {
    let count = blocks.len();
    blocks.retain(|block| !OPEN.contains(&block.kind.as_str()));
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
        (deadly, "blocks that kill the player or end the run"),
    ];
    let counts = counts.iter().filter(|(count, _)| *count > 0);
    Ok(counts.map(|(_, name)| format!("Map: {name}")).collect())
}

/// Checks that a teleporter has its own number, and that all its ways out are others, each with a weight.
fn check_teleporter(number: i32, values: &[&TagValue], count: usize) -> Result<(), String> {
    let list = |value: &TagValue| match value {
        TagValue::Opaque { body, .. } => Some(body.clone()),
        _ => None,
    };
    let [ways, weights] = [values[5], values[6]].map(list);
    let usable = ways.zip(weights).is_some_and(|(ways, weights)| {
        let (all, _) = ways.as_chunks::<4>();
        let mut all = all.iter().map(|bytes| i32::from_le_bytes(*bytes));
        let is_whole = all.next().and_then(|size| usize::try_from(size).ok()) == Some(all.len());
        let leads = all.all(|to| to != number && (1..=count as i32).contains(&to));
        ways.len() == weights.len() && ways.len().is_multiple_of(4) && is_whole && leads
    });
    let is_hidden = values[0] == &TagValue::Bool(false);
    if values[4] != &TagValue::Int(number) || !usable || !is_hidden {
        return Err(format!("teleporter {number} has {values:?}"));
    }
    Ok(())
}
