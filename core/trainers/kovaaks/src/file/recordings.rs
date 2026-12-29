//! The recordings of movement in the `.bin` next to a scenario (docs/kovaaks-decompiled.md, section 10).

#[cfg(test)]
mod tests;

use crate::KOVAAKS;
use std::io::{Read, Write};

use contracts::problem::{Location, Problem};
use flate2::Compression;
use flate2::read::ZlibDecoder;
use flate2::write::ZlibEncoder;

/// Extension of a file with recordings.
pub(crate) const EXTENSION: &str = "bin";

/// Mark at the start of a file.
const START: u32 = 0x4eee_fa5e;

/// Mark at the end of a file.
const END: u32 = 0x2bc7_3598;

/// Mark at the start of a recording.
const RECORDING: u32 = 0x54be_a945;

/// Version of a recording.
const VERSION: i32 = 1;

/// Mark at the start of the recordings behind the text of a wrapped scenario.
const BEHIND_TEXT: u32 = 0x4a28_160e;

/// Mark at the start of a compressed part.
const PACKED: u64 = 0x9e2a_83c1;

/// Number of plain bytes in each chunk of a compressed part.
const CHUNK: usize = 131_072;

/// Number of weapons that have keys in a step.
const WEAPONS: i32 = 8;

/// Number of abilities that have keys in a step.
const ABILITIES: i32 = 4;

/// Number of keys that a step has for the weapon in the hands.
const TOOLS: usize = 4;

/// Number of keys that a step has for weapons and abilities.
pub(crate) const GRIPS: usize = TOOLS + (WEAPONS + ABILITIES) as usize;

/// Bytes of the four keys that a step has for all weapons, and for movement.
const KEYS: usize = 4 * KEY;

/// Bytes of a key: whether it is held, and how often it was pressed.
const KEY: usize = 8;

/// Way of moving of somebody on the ground.
const ON_GROUND: u8 = 1;

/// Way of moving of somebody in the air.
const IN_AIR: u8 = 3;

/// What somebody did for a while.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Recording {
    /// The name that movement profiles use for it.
    pub(crate) name: String,
    /// The steps in their order.
    pub(crate) steps: Vec<Step>,
}

/// The keys that are held from a moment on.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct Step {
    /// Seconds since the start.
    pub(crate) time: f32,
    /// 1 ahead, -1 back, and 0 for neither.
    pub(crate) forward: f32,
    /// 1 to the right, -1 to the left, and 0 for neither.
    pub(crate) right: f32,
    /// Whether the key for jumping is held.
    pub(crate) jumps: bool,
    /// Whether the key for crouching is held.
    pub(crate) crouches: bool,
    /// Whether the key for an ability is held or pressed. New files never have that.
    pub(crate) acts: bool,
    /// Whether the keys for weapons and abilities are held, and how often they were pressed since the last step: four for the weapon in the
    /// hands, then one for each weapon and one for each ability. New files never have any of that.
    pub(crate) grips: [(bool, i32); GRIPS],
    /// Where the middle of the body is in the map.
    pub(crate) place: [f32; 3],
    /// How fast it moves there.
    pub(crate) speed: [f32; 3],
    /// Where it looks: up, to the right of the x axis, and the tilt, in degrees.
    pub(crate) view: [f32; 3],
    /// How often the keys for crouching and for jumping were pressed since the last step. New files never have that.
    pub(crate) presses: [i32; 2],
    /// The way of moving by its number in the engine. New files always have the one that fits the speed.
    pub(crate) mode: u8,
}

/// Reads all recordings of a file. If it has them compressed too, those count, and what is behind the end has no effect (0x141157790).
pub(crate) fn read(file: &[u8]) -> Result<Vec<Recording>, Problem> {
    let mut reader = Reader { file, at: 0 };
    reader.expect(START.to_le_bytes(), "this is no file with recordings")?;
    let mut recordings = named(&mut reader)?;
    if reader.long()? > 0 {
        let plain = unpacked(&mut reader)?;
        recordings = named(&mut Reader {
            file: &plain,
            at: 0,
        })?;
    }
    reader.expect(END.to_le_bytes(), "the mark at the end is missing")?;
    Ok(recordings)
}

/// Reads the recordings behind the text of a wrapped scenario. The game plays the scenario without any if they are damaged (0x141156760).
pub(crate) fn behind_text(rest: &[u8]) -> Vec<Recording> {
    let mut reader = Reader { file: rest, at: 0 };
    let mut read = || {
        reader.expect(BEHIND_TEXT.to_le_bytes(), "the recordings have no mark")?;
        if reader.long()? <= 0 {
            return Ok(Vec::new());
        }
        let plain = unpacked(&mut reader)?;
        named(&mut Reader {
            file: &plain,
            at: 0,
        })
    };
    read().unwrap_or_else(|_: Problem| Vec::new())
}

/// Reads a list of recordings, each with the name by which profiles find it in any case. Of several with the same name, the last one counts
/// (0x141156bf0 and 0x140964dc0).
fn named(reader: &mut Reader) -> Result<Vec<Recording>, Problem> {
    let mut all: Vec<Recording> = Vec::new();
    for _ in 0..reader.count()? {
        let name = reader.text()?;
        let found = Recording {
            name,
            ..recording(reader)?
        };
        match all
            .iter_mut()
            .find(|it| it.name.eq_ignore_ascii_case(&found.name))
        {
            Some(known) => *known = found,
            None => all.push(found),
        }
    }
    Ok(all)
}

/// Reads a recording. The game does not look at its version (0x140d09960).
fn recording(reader: &mut Reader) -> Result<Recording, Problem> {
    reader.expect(RECORDING.to_le_bytes(), "a recording has no mark")?;
    reader.take(size_of_val(&VERSION))?;
    let name = reader.text()?;
    let count = reader.count()?;
    let steps = (0..count).map(|_| step(reader));
    Ok(Recording {
        name,
        steps: steps.collect::<Result<_, _>>()?,
    })
}

/// Reads a step.
fn step(reader: &mut Reader) -> Result<Step, Problem> {
    let time = reader.float()?;
    reader.take(2 * size_of::<f32>())?;
    let [forward, right] = [reader.float()?, reader.float()?];
    let mut grips = [(false, 0); GRIPS];
    let (tools, slots) = grips.split_at_mut(TOOLS);
    let (weapons, abilities) = slots.split_at_mut(WEAPONS as usize);
    for tool in tools {
        *tool = reader.key()?;
    }
    reader.slots(weapons)?;
    let acts = reader.slots(abilities)?;
    let [(crouches, crouched), (jumps, jumped)] = [reader.key()?, reader.key()?];
    reader.take(KEYS - 2 * KEY)?;
    let [place, view, speed] = [reader.floats()?, reader.floats()?, reader.floats()?];
    let [mode] = reader.array()?;
    Ok(Step {
        time,
        forward,
        right,
        jumps,
        crouches,
        acts,
        grips,
        place,
        speed,
        view,
        presses: [crouched, jumped],
        mode,
    })
}

/// Returns the plain bytes of the compressed part.
fn unpacked(reader: &mut Reader) -> Result<Vec<u8>, Problem> {
    reader.expect(PACKED.to_le_bytes(), "the compressed part has no mark")?;
    let chunk = reader.size()?.max(1);
    let [_, plain] = [reader.size()?, reader.size()?];
    let mut chunks = Vec::new();
    for _ in 0..plain.div_ceil(chunk) {
        chunks.push([reader.size()?, reader.size()?]);
    }
    let mut all = Vec::new();
    for [packed, plain] in chunks {
        let problem = reader.problem("a compressed part is damaged");
        let bytes = ZlibDecoder::new(reader.take(packed)?);
        let count = bytes.take(plain as u64).read_to_end(&mut all);
        if !count.is_ok_and(|count| count == plain) {
            return Err(problem);
        }
    }
    Ok(all)
}

/// Reads a file that has a single recording, like those of the player.
#[cfg(test)]
pub(crate) fn read_one(file: &[u8]) -> Result<Recording, Problem> {
    recording(&mut Reader { file, at: 0 })
}

/// Writes a file with a single recording, like those of the player.
pub(crate) fn write_one(recording: &Recording) -> Vec<u8> {
    let mut file = RECORDING.to_le_bytes().to_vec();
    file.extend(VERSION.to_le_bytes());
    file.extend(text(&recording.name));
    file.extend(length(recording.steps.len()));
    file.extend(recording.steps.iter().flat_map(step_bytes));
    file
}

/// Writes a file with recordings.
pub(crate) fn write(recordings: &[Recording]) -> Vec<u8> {
    let mut plain = length(recordings.len()).to_vec();
    for recording in recordings {
        plain.extend(text(&recording.name));
        plain.extend(write_one(recording));
    }
    let mut file = START.to_le_bytes().to_vec();
    file.extend(&plain);
    file.extend(long(plain.len()));
    file.extend(packed(&plain));
    file.extend(END.to_le_bytes());
    file
}

/// Returns the bytes of a step in which nobody looks around, shoots or uses an ability.
fn step_bytes(step: &Step) -> Vec<u8> {
    let numbers = [step.time, 0.0, 0.0, step.forward, step.right];
    let mut bytes: Vec<_> = numbers.into_iter().flat_map(f32::to_le_bytes).collect();
    bytes.extend([0; KEYS]);
    for slots in [WEAPONS, ABILITIES] {
        bytes.extend(slots.to_le_bytes());
        bytes.extend((0..slots).flat_map(|slot| [0, 0, slot].map(i32::to_le_bytes).concat()));
    }
    let keys = [step.crouches, step.jumps, false, false];
    let keys = keys.map(|is_held| [i32::from(is_held), 0].map(i32::to_le_bytes).concat());
    bytes.extend(keys.concat());
    let places = [step.place, step.view, step.speed].concat();
    bytes.extend(places.into_iter().flat_map(f32::to_le_bytes));
    let rises = step.speed[2].abs() >= KOVAAKS.file_recordings.rising;
    bytes.push(if rises { IN_AIR } else { ON_GROUND });
    bytes
}

/// Returns the compressed form of some bytes.
fn packed(plain: &[u8]) -> Vec<u8> {
    let chunks: Vec<_> = plain.chunks(CHUNK).map(squeezed).collect();
    let all = chunks.iter().map(Vec::len).sum();
    let mut bytes = PACKED.to_le_bytes().to_vec();
    bytes.extend([CHUNK, all, plain.len()].map(long).concat());
    for (chunk, plain) in chunks.iter().zip(plain.chunks(CHUNK)) {
        bytes.extend([chunk.len(), plain.len()].map(long).concat());
    }
    bytes.extend(chunks.concat());
    bytes
}

/// Compresses a chunk.
fn squeezed(plain: &[u8]) -> Vec<u8> {
    let mut encoder = ZlibEncoder::new(Vec::new(), Compression::default());
    let written = encoder.write_all(plain).and_then(|()| encoder.finish());
    written.expect("memory takes all bytes")
}

/// Returns the bytes of a text, which has a 0 at its end. One with other characters than those of ASCII has
/// two bytes for each, and a negative length.
fn text(text: &str) -> Vec<u8> {
    if text.is_ascii() {
        return [&length(text.len() + 1), text.as_bytes(), &[0]].concat();
    }
    let units: Vec<_> = text.encode_utf16().chain([0]).collect();
    let count = i32::try_from(units.len()).expect("names are short");
    let units = units.into_iter().flat_map(u16::to_le_bytes);
    (-count).to_le_bytes().into_iter().chain(units).collect()
}

/// Returns the bytes of a number of things.
fn length(count: usize) -> [u8; 4] {
    let count = i32::try_from(count).expect("no list is that long");
    count.to_le_bytes()
}

/// Returns the bytes of a number of bytes.
fn long(count: usize) -> [u8; 8] {
    (count as u64).to_le_bytes()
}

/// Reads a file from its start to its end.
struct Reader<'a> {
    /// The whole file.
    file: &'a [u8],
    /// Number of bytes that were read.
    at: usize,
}

impl<'a> Reader<'a> {
    /// Returns a problem at this place.
    fn problem(&self, message: &str) -> Problem {
        Problem::new(Location::FileOffset(self.at), message)
    }

    /// Reads some bytes.
    fn take(&mut self, count: usize) -> Result<&'a [u8], Problem> {
        let rest = &self.file[self.at..];
        let bytes = rest
            .get(..count)
            .ok_or_else(|| self.problem("the file ends too early"))?;
        self.at += count;
        Ok(bytes)
    }

    /// Reads a fixed number of bytes.
    fn array<const N: usize>(&mut self) -> Result<[u8; N], Problem> {
        let mut array = [0; N];
        array.copy_from_slice(self.take(N)?);
        Ok(array)
    }

    /// Reads bytes that must be these ones.
    fn expect<const N: usize>(&mut self, wanted: [u8; N], message: &str) -> Result<(), Problem> {
        let problem = self.problem(message);
        if self.array()? == wanted {
            Ok(())
        } else {
            Err(problem)
        }
    }

    /// Reads a number with a fraction.
    fn float(&mut self) -> Result<f32, Problem> {
        self.array().map(f32::from_le_bytes)
    }

    /// Reads the three numbers of a place, a view or a speed.
    fn floats(&mut self) -> Result<[f32; 3], Problem> {
        Ok([self.float()?, self.float()?, self.float()?])
    }

    /// Reads a large number.
    fn long(&mut self) -> Result<i64, Problem> {
        self.array().map(i64::from_le_bytes)
    }

    /// Reads a number of things.
    fn count(&mut self) -> Result<usize, Problem> {
        let problem = self.problem("a number of things is negative");
        let count = self.array().map(i32::from_le_bytes)?;
        usize::try_from(count).map_err(|_| problem)
    }

    /// Reads a number of bytes.
    fn size(&mut self) -> Result<usize, Problem> {
        let problem = self.problem("a size is negative");
        usize::try_from(self.long()?).map_err(|_| problem)
    }

    /// Reads whether a key is held, and how often it was pressed.
    fn key(&mut self) -> Result<(bool, i32), Problem> {
        let [held, presses] = [self.array()?, self.array()?].map(i32::from_le_bytes);
        Ok((held != 0, presses))
    }

    /// Reads the keys of all slots that a step has, and tells whether one of them is held or was pressed.
    fn slots(&mut self, all: &mut [(bool, i32)]) -> Result<bool, Problem> {
        let mut acts = false;
        for _ in 0..self.count()? {
            let key = self.key()?;
            let slot = self.array().map(i32::from_le_bytes)?;
            acts |= key != (false, 0);
            let known = usize::try_from(slot)
                .ok()
                .and_then(|slot| all.get_mut(slot));
            if let Some(known) = known {
                *known = key;
            }
        }
        Ok(acts)
    }

    /// Reads a text without the 0 at its end.
    fn text(&mut self) -> Result<String, Problem> {
        let count = self.array().map(i32::from_le_bytes)?;
        let length = count.unsigned_abs() as usize;
        let text = if count < 0 {
            let bytes = self.take(length.saturating_mul(2))?;
            let (units, _) = bytes.as_chunks();
            let units: Vec<_> = units.iter().copied().map(u16::from_le_bytes).collect();
            String::from_utf16_lossy(&units)
        } else {
            self.take(length)?.iter().copied().map(char::from).collect()
        };
        Ok(text.trim_end_matches('\0').to_owned())
    }
}
