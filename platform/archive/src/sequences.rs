//! The sequences of an animation, whose turns, places and scales the engine packs for each bone (docs/porting-followup.md, C-111).
//!
//! After its settings, a sequence has a list of numbers for each bone that it moves: where the turns and places of this bone begin in one long
//! list of bytes, and where its scales begin. There, a head says how many keys follow, and in which format they are.

use super::bytes::Bytes;
use super::package::Package;
use super::values::Values;
use super::wanted;
use geometry::space::{Point, Rotation};
use simulation::poses::sequences::{Keys, Sequence, Track};

/// The class of a sequence.
pub const CLASS: &str = "AnimSequence";

/// Says that a bone has nothing of a kind.
const NOTHING: i32 = -1;

/// The numbers for the ways to pack a whole sequence, its places, its turns and its scales: each bone has its own formats, and these are in the
/// heads of its keys.
const OWN_FORMATS: [u8; 4] = [2, 6, 6, 6];

/// The flag of a head with keys that are not evenly spread.
const UNEVEN: u32 = 8;

/// How many frames a sequence can have if one byte is enough for the number of a frame.
const SHORT: usize = 256;

/// What the engine takes away from a turn in the format 2, and what it takes a share of (0x142a35210).
const TURN: i32 = 32_767;

/// What the engine takes away from a place or a scale in the format 2 (0x142a3a230 and 0x142a37bf0).
const PLACE: i32 = 255;

/// What the engine takes away from the parts with 11 and with 10 bits in the format 3, and what it takes a share of.
const WIDE: i32 = 1_023;

/// The same for the part with 10 bits.
const NARROW: i32 = 511;

/// What keys are for. The format 3 has the parts of a turn in another order than those of a place.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Purpose {
    /// Turns.
    Turn,
    /// Places or scales.
    Place,
}

/// The format of the keys of a bone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Format {
    /// Each part has four bytes.
    Whole,
    /// Each part has two bytes.
    Half,
    /// All parts have four bytes together, and say how far they are between two bounds, which come before the first key.
    Bound,
    /// There is nothing to read, and the keys change nothing.
    Empty,
}

/// How the keys of a bone are packed.
#[derive(Debug, Clone, Copy)]
struct Head {
    /// What they are for.
    purpose: Purpose,
    /// Their format.
    format: Format,
    /// Which of their three parts are there. The others are 0.
    parts: [bool; 3],
    /// How many keys there are.
    count: usize,
    /// Whether each key has the number of its frame.
    is_uneven: bool,
}

/// Where the keys of all bones are.
struct Places<'a> {
    /// For each bone, where its places and its turns begin.
    keys: Vec<[i32; 2]>,
    /// For each bone, where its scales begin. It is empty if the sequence has none.
    scales: Vec<i32>,
    /// All keys.
    content: &'a [u8],
    /// The number of frames.
    frames: usize,
}

/// Reads the sequence of a file, with the names of the bones of its skeleton.
pub fn read(file: &Package, bones: &[&str]) -> Result<Sequence, String> {
    let object = file.only(CLASS)?;
    let values = &object.values;
    check(values)?;
    let mut rest = object.rest()?;
    let (tracks, places) = unpack(&mut rest)?;
    let frames = wanted(values.whole("NumFrames"), "NumFrames")?;
    if usize::try_from(frames) != Ok(places.frames) {
        return Err("its keys are for another number of frames".to_owned());
    }
    let tracks = tracks.into_iter().enumerate().map(|(index, bone)| {
        let name = usize::try_from(bone).ok().and_then(|bone| bones.get(bone));
        let name = name.ok_or("it moves a bone that its skeleton does not have")?;
        places
            .track(index, name)
            .map_err(|reason| format!("{name}: {reason}"))
    });
    let tracks = tracks.collect::<Result<_, _>>()?;
    Ok(Sequence {
        length: wanted(values.number("SequenceLength"), "SequenceLength")?,
        frames: places.frames,
        pace: values.number("RateScale")?.unwrap_or(1.0),
        is_extra: values.text("AdditiveAnimType")?.is_some(),
        has_scales: !places.scales.is_empty(),
        tracks,
    })
}

/// Checks that a sequence asks for nothing that nobody plays.
fn check(values: &Values) -> Result<(), String> {
    let kind = values.text("AdditiveAnimType")?;
    if let Some(other) = kind.filter(|kind| kind != "AAT_LocalSpaceBase") {
        return Err(format!(
            "it changes other poses in an unknown way ({other})"
        ));
    }
    let unknown = [
        "Interpolation",
        "RetargetSource",
        "bEnableRootMotion",
        "bForceRootLock",
        "RootMotionRootLock",
    ];
    let found = values.names().find(|name| unknown.contains(name));
    found.map_or(Ok(()), |name| Err(format!("it has the setting {name}")))
}

/// Reads what follows after the settings of a sequence: for each track the number of its bone in the skeleton, and where the keys are.
fn unpack<'a>(rest: &mut Bytes<'a>) -> Result<(Vec<i32>, Places<'a>), String> {
    rest.take(16 + 2)?;
    if !rest.flag()? {
        return Err("it has no packed keys".to_owned());
    }
    rest.take(4)?;
    let tracks = (0..rest.count()?)
        .map(|_| rest.signed())
        .collect::<Result<Vec<_>, _>>()?;
    if rest.count()? != 0 {
        return Err("it moves curves".to_owned());
    }
    let size = rest.count()?;
    if rest.flag()? {
        return Err("its keys are in another file".to_owned());
    }
    let mut keys = Bytes::new(rest.take(size)?);
    rest.text()?;
    rest.text()?;
    let curves = rest.count()?;
    rest.take(curves)?;
    let frames = rest.number()? as usize;
    let formats = [rest.byte()?, rest.byte()?, rest.byte()?, rest.byte()?];
    if formats != OWN_FORMATS {
        return Err(format!(
            "its keys are packed in the unknown way {formats:?}"
        ));
    }
    let [content, count, scales, stride] = [
        rest.number()?,
        rest.number()?,
        rest.number()?,
        rest.number()?,
    ];
    if rest.flag()? || rest.left() > 0 {
        return Err("more follows after its keys than AimPort knows".to_owned());
    }
    let is_known = count as usize == 2 * tracks.len()
        && (scales == 0 || scales as usize == tracks.len() && stride == 1);
    is_known
        .then_some(())
        .ok_or("its keys are for another number of bones")?;
    let places = Places {
        keys: (0..tracks.len())
            .map(|_| Ok([keys.signed()?, keys.signed()?]))
            .collect::<Result<_, String>>()?,
        scales: (0..scales)
            .map(|_| keys.signed())
            .collect::<Result<_, _>>()?,
        content: keys.take(content as usize)?,
        frames,
    };
    let is_whole = keys.left() == 0;
    is_whole
        .then_some((tracks, places))
        .ok_or_else(|| "it has more keys than it says".to_owned())
}

impl Places<'_> {
    /// Reads all keys of the track with a number, whose bone has a name.
    fn track(&self, index: usize, bone: &str) -> Result<Track, String> {
        let [place, turn] = self.keys[index];
        let scale = self.scales.get(index).copied().unwrap_or(NOTHING);
        let turns = self.keys(turn, Purpose::Turn)?;
        Ok(Track {
            bone: bone.to_owned(),
            turns: Keys {
                values: turns
                    .values
                    .iter()
                    .map(|&[x, y, z, w]| Rotation { x, y, z, w })
                    .collect(),
                frames: turns.frames,
            },
            places: self.points(place)?,
            scales: self.points(scale)?,
        })
    }

    /// Reads the places or scales that begin somewhere.
    fn points(&self, start: i32) -> Result<Keys<Point>, String> {
        let keys = self.keys(start, Purpose::Place)?;
        Ok(Keys {
            values: keys
                .values
                .iter()
                .map(|&[x, y, z, _]| Point::new(x, y, z))
                .collect(),
            frames: keys.frames,
        })
    }

    /// Reads the keys that begin somewhere, or none if there are none. The fourth part only means something for turns.
    fn keys(&self, start: i32, purpose: Purpose) -> Result<Keys<[f64; 4]>, String> {
        let mut keys = Keys::default();
        if start == NOTHING {
            return Ok(keys);
        }
        let start = usize::try_from(start).map_err(|_| "its keys begin before their list")?;
        let mut bytes = Bytes::at(self.content, start)?;
        let head = Head::read(&mut bytes, purpose)?;
        if head.count > self.frames {
            return Err("it has more keys than frames".to_owned());
        }
        let bounds = head.bounds(&mut bytes)?;
        for _ in 0..head.count {
            let [x, y, z] = head.key(&mut bytes, &bounds)?;
            keys.values
                .push([x, y, z, head.rest([x, y, z])].map(f64::from));
        }
        if head.is_uneven {
            let used = self.content.len() - start - bytes.left();
            bytes.take(used.next_multiple_of(4) - used)?;
            keys.frames = self.numbers(&mut bytes, head.count)?;
        }
        Ok(keys)
    }

    /// Reads the numbers of the frames of some keys, which rise.
    fn numbers(&self, bytes: &mut Bytes, count: usize) -> Result<Vec<u32>, String> {
        let next = |_| {
            if self.frames < SHORT {
                bytes.byte().map(u32::from)
            } else {
                bytes.short().map(u32::from)
            }
        };
        let frames = (0..count).map(next).collect::<Result<Vec<_>, _>>()?;
        let rises = frames.windows(2).all(|pair| pair[0] < pair[1]);
        rises
            .then_some(frames)
            .ok_or_else(|| "its keys are not in their order".to_owned())
    }
}

impl Head {
    /// Reads the head of keys for a purpose: 4 bits for the format, 4 flags, and 24 bits for the number of keys.
    fn read(bytes: &mut Bytes, purpose: Purpose) -> Result<Self, String> {
        let head = bytes.number()?;
        let flags = head >> 24;
        let parts = [1, 2, 4].map(|part| flags & part != 0);
        let format = match head >> 28 {
            1 => Format::Whole,
            2 => Format::Half,
            3 => Format::Bound,
            6 => Format::Empty,
            other => return Err(format!("its keys have the unknown format {other}")),
        };
        let has_some = parts.contains(&true);
        let is_known = match (format, purpose) {
            (Format::Whole, Purpose::Turn) => !has_some || !parts.contains(&false),
            (Format::Whole | Format::Empty, _) => true,
            (Format::Half | Format::Bound, _) => has_some,
        };
        let count = (head & 0xFF_FFFF) as usize;
        if !is_known || count == 0 {
            return Err(format!("its keys have the unknown head {head:#x}"));
        }
        Ok(Self {
            purpose,
            format,
            parts: if has_some { parts } else { [true; 3] },
            count,
            is_uneven: flags & UNEVEN != 0,
        })
    }

    /// Reads where each part begins and how far it goes, if the format has that.
    fn bounds(&self, bytes: &mut Bytes) -> Result<[[f32; 2]; 3], String> {
        let mut bounds = [[0.0; 2]; 3];
        for (bound, is_there) in bounds.iter_mut().zip(self.parts) {
            if is_there && self.format == Format::Bound {
                *bound = bytes.floats()?;
            }
        }
        Ok(bounds)
    }

    /// Reads a key. It is reckoned with 32 bits, as the game does it.
    fn key(&self, bytes: &mut Bytes, bounds: &[[f32; 2]; 3]) -> Result<[f32; 3], String> {
        if self.format == Format::Bound {
            let key = bytes.number()?;
            let parts = self.split(key);
            return Ok([0, 1, 2].map(|part| {
                let [start, length] = bounds[part];
                parts[part] * length + start
            }));
        }
        let mut key = [0.0; 3];
        for (part, is_there) in key.iter_mut().zip(self.parts) {
            *part = match self.format {
                Format::Whole if is_there => bytes.float()?,
                Format::Half if is_there && self.purpose == Purpose::Turn => {
                    share(bytes.short()?.into(), TURN)
                }
                Format::Half if is_there => (i32::from(bytes.short()?) - PLACE) as f32,
                _ => 0.0,
            };
        }
        Ok(key)
    }

    /// Splits a key of the format 3 into its parts, each from -1 to a little more than 1.
    fn split(&self, key: u32) -> [f32; 3] {
        let [low, middle, high] = [key & 0x3FF, key >> 10 & 0x7FF, key >> 21];
        let [low, middle, high] = [share(low, NARROW), share(middle, WIDE), share(high, WIDE)];
        match self.purpose {
            Purpose::Turn => [high, middle, low],
            Purpose::Place => [low, middle, high],
        }
    }

    /// Returns the last part of a turn, which the others leave over. Each step is only rounded once, as the game does it on a processor with
    /// AVX2 (0x1403389f0).
    fn rest(&self, parts: [f32; 3]) -> f32 {
        let left = parts
            .iter()
            .fold(1.0, |left, part| (-part).mul_add(*part, left));
        left.max(0.0).sqrt()
    }
}

/// Returns a part of a key as a share of its middle.
fn share(part: u32, middle: i32) -> f32 {
    (part as i32 - middle) as f32 * (middle as f32).recip()
}
