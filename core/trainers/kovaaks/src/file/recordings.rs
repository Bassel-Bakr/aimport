//! The recordings of movement in the `.bin` next to a scenario (docs/kovaaks-decompiled.md, section 10).

#[cfg(test)]
mod tests;

use std::io::Write;

use contracts::problem::{Location, Problem};
use flate2::Compression;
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

/// Mark at the start of a compressed part.
const PACKED: u64 = 0x9e2a_83c1;

/// Number of plain bytes in each chunk of a compressed part.
const CHUNK: usize = 131_072;

/// Number of weapons that have keys in a step.
const WEAPONS: i32 = 8;

/// Number of abilities that have keys in a step.
const ABILITIES: i32 = 4;

/// Bytes of the four keys that a step has for all weapons, and for movement.
const KEYS: usize = 4 * KEY;

/// Bytes of a key: whether it is held, and how often it was pressed.
const KEY: usize = 8;

/// Bytes of a key that also has the number of its slot.
const SLOT: usize = 12;

/// Way of moving of somebody on the ground.
const ON_GROUND: u8 = 1;

/// Way of moving of somebody in the air.
const IN_AIR: u8 = 3;

/// Lowest speed up or down in cm/s of somebody in the air.
const RISING: f32 = 1.0;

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
    /// Where the middle of the body is in the map.
    pub(crate) place: [f32; 3],
    /// How fast it moves there.
    pub(crate) speed: [f32; 3],
}

/// Reads all recordings of a file. The compressed part has the same ones again, so only its frame is checked.
pub(crate) fn read(file: &[u8]) -> Result<Vec<Recording>, Problem> {
    let mut reader = Reader { file, at: 0 };
    reader.expect(START.to_le_bytes(), "this is no file with recordings")?;
    let count = reader.count()?;
    let recordings = (0..count).map(|_| {
        reader.text()?;
        recording(&mut reader)
    });
    let recordings = recordings.collect::<Result<_, _>>()?;
    if reader.long()? != 0 {
        skip_packed(&mut reader)?;
    }
    reader.expect(END.to_le_bytes(), "the mark at the end is missing")?;
    if reader.at < file.len() {
        return Err(reader.problem("there is something after the end"));
    }
    Ok(recordings)
}

/// Reads a recording.
fn recording(reader: &mut Reader) -> Result<Recording, Problem> {
    reader.expect(RECORDING.to_le_bytes(), "a recording has no mark")?;
    reader.expect(VERSION.to_le_bytes(), "a recording has an unknown version")?;
    let name = reader.text()?;
    let count = reader.count()?;
    let steps = (0..count).map(|_| step(reader));
    Ok(Recording {
        name,
        steps: steps.collect::<Result<_, _>>()?,
    })
}

/// Reads a step, without its view and the keys for weapons.
fn step(reader: &mut Reader) -> Result<Step, Problem> {
    let time = reader.float()?;
    reader.take(2 * size_of::<f32>())?;
    let [forward, right] = [reader.float()?, reader.float()?];
    reader.take(KEYS)?;
    let weapons = reader.count()?;
    reader.take(weapons.saturating_mul(SLOT))?;
    let abilities = reader.count()?;
    let (abilities, _) = reader
        .take(abilities.saturating_mul(SLOT))?
        .as_chunks::<SLOT>();
    let acts = abilities.iter().any(|slot| slot[..KEY] != [0; KEY]);
    let [jumps, crouches] = [reader.key()?, reader.key()?];
    reader.take(KEYS - 2 * KEY)?;
    let [place, _, speed] = [reader.floats()?, reader.floats()?, reader.floats()?];
    reader.take(size_of::<u8>())?;
    Ok(Step {
        time,
        forward,
        right,
        jumps,
        crouches,
        acts,
        place,
        speed,
    })
}

/// Skips the compressed part.
fn skip_packed(reader: &mut Reader) -> Result<(), Problem> {
    reader.expect(PACKED.to_le_bytes(), "the compressed part has no mark")?;
    let chunk = reader.size()?.max(1);
    let [packed, plain] = [reader.size()?, reader.size()?];
    let sizes = 2 * size_of::<i64>();
    reader.take(plain.div_ceil(chunk).saturating_mul(sizes))?;
    reader.take(packed).map(|_| ())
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
    let keys = [step.jumps, step.crouches, false, false];
    let keys = keys.map(|is_held| [i32::from(is_held), 0].map(i32::to_le_bytes).concat());
    bytes.extend(keys.concat());
    let places = [step.place, [0.0; 3], step.speed].concat();
    bytes.extend(places.into_iter().flat_map(f32::to_le_bytes));
    let rises = step.speed[2].abs() >= RISING;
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

    /// Reads whether a key is held.
    fn key(&mut self) -> Result<bool, Problem> {
        let [held, _] = [self.array()?, self.array()?].map(i32::from_le_bytes);
        Ok(held != 0)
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
