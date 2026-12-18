//! Aimbeast .scen codec (format spec: docs/aimbeast-scen-format.md).
//!
//! A file is a [`Container`] of compressed chunks around one payload, and the
//! payload is a [`Scenario`]. Sizes, counts and offsets are checked on reading
//! and recomputed on writing; everything else is kept as stored, so decoding
//! and encoding a payload gives back the same bytes.

use std::fmt;
use std::io::{self, Read};
use std::num::NonZeroUsize;

use flate2::Compression;
use flate2::bufread::{ZlibDecoder, ZlibEncoder};

use crate::problem::{Location, Problem};

/// First eight bytes of every container record, read as a little-endian number.
const MAGIC: u64 = 0x9E2A_83C1;

/// Class of every scenario payload.
const SCENARIO_CLASS: &str = "/Game/Aimbeast/SGOs/Scenario.Scenario_C";

/// Name that ends a list of tags.
const END_OF_TAGS: &str = "None";

/// Type name of a struct tag, and of the elements of a struct array.
const STRUCT_TYPE: &str = "StructProperty";

/// Most struct arrays that may be nested in each other. Scenarios nest two.
const MAX_DEPTH: usize = 16;

/// Payload bytes in each compressed record of every known file.
const CHUNK_SIZE: NonZeroUsize = NonZeroUsize::new(0x2_0000).unwrap();

/// The compressed outer layer of an Aimbeast save file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Container {
    /// Payload bytes in each compressed record except the last, which may hold
    /// fewer.
    pub chunk_size: NonZeroUsize,
    /// Decompressed content of all records.
    pub payload: Vec<u8>,
}

impl From<Vec<u8>> for Container {
    /// Holds a payload in records of the usual size.
    fn from(payload: Vec<u8>) -> Self {
        Self {
            chunk_size: CHUNK_SIZE,
            payload,
        }
    }
}

impl Container {
    /// Decompresses a save file.
    pub fn read(file: &[u8]) -> Result<Self, Problem> {
        let mut reader = Reader::new(file, Location::FileOffset);
        let (chunk_size, mut payload) = reader.container_record()?;
        while !reader.rest.is_empty() {
            payload.extend(reader.container_record()?.1);
        }
        Ok(Self {
            chunk_size,
            payload,
        })
    }

    /// Compresses the payload into a save file. The compressed bytes differ
    /// from the game's own, but decompress to the same payload.
    pub fn write(&self) -> io::Result<Vec<u8>> {
        let mut file = Vec::new();
        for chunk in self.payload.chunks(self.chunk_size.get()) {
            let mut stream = Vec::new();
            ZlibEncoder::new(chunk, Compression::default()).read_to_end(&mut stream)?;
            let sizes = [stream.len() as u64, chunk.len() as u64];
            let header = [MAGIC, self.chunk_size.get() as u64];
            for field in header.into_iter().chain(sizes).chain(sizes) {
                file.extend(field.to_le_bytes());
            }
            file.extend(stream);
        }
        Ok(file)
    }
}

/// Decompresses one zlib stream that must produce exactly `size` bytes.
fn inflate(stream: &[u8], size: u64) -> Result<Vec<u8>, String> {
    let mut decoder = ZlibDecoder::new(stream);
    let mut output = Vec::new();
    decoder
        .by_ref()
        .take(size.saturating_add(1))
        .read_to_end(&mut output)
        .map_err(|error| format!("cannot decompress: {error}"))?;
    if output.len() as u64 != size {
        return Err(format!("the data does not decompress to {size} bytes"));
    }
    let unused = stream.len() as u64 - decoder.total_in();
    if unused != 0 {
        return Err(format!("{unused} bytes follow the compressed data"));
    }
    Ok(output)
}

/// A decoded scenario payload.
#[derive(Debug, Clone, PartialEq)]
pub struct Scenario {
    /// Engine and class information before the records.
    pub header: SaveHeader,
    /// Scenario properties in file order.
    pub records: Vec<Record>,
}

impl Scenario {
    /// Decodes a decompressed payload.
    pub fn decode(payload: &[u8]) -> Result<Self, Problem> {
        let mut reader = Reader::new(payload, Location::PayloadOffset);
        let size = payload.len() as u64;
        reader.expect_size(size, 4, |reader| reader.u32().map(u64::from))?;
        let header = reader.save_header()?;
        reader.expect_size(size, 8, Reader::u64)?;
        let count = reader.u64()?;
        let records = (0..count)
            .map(|_| reader.record())
            .collect::<Result<_, _>>()?;
        if reader.rest != [0; 4] {
            let message = "expected four zero bytes and the end after the last record";
            return Err(reader.problem(message));
        }
        Ok(Self { header, records })
    }

    /// Encodes the payload. It fails only if a part is too long for its size
    /// field.
    pub fn encode(&self) -> Result<Vec<u8>, Problem> {
        let mut records = Writer::default();
        let records_offset = self.header.encoded_size()?;
        for record in &self.records {
            records.record(record, records_offset)?;
        }
        let size = records_offset + records.0.len() + 4;
        let mut writer = Writer::default();
        writer.length(size - 4)?;
        writer.save_header(&self.header)?;
        writer.put((size as u64 - 8).to_le_bytes());
        writer.put((self.records.len() as u64).to_le_bytes());
        writer.put(records.0);
        writer.put([0; 4]);
        Ok(writer.0)
    }
}

/// Payload header fields that are not derived from the payload's size.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SaveHeader {
    /// Unknown number, 7 in every known file.
    pub unknown_7: u32,
    /// Engine file version, 522 in every known file.
    pub ue4_version: u32,
    /// Engine major version.
    pub major: u16,
    /// Engine minor version.
    pub minor: u16,
    /// Engine patch version.
    pub patch: u16,
    /// Engine changelist, 0 in every known file.
    pub changelist: u32,
    /// Engine branch, such as `++UE4+Release-4.27`.
    pub branch: FString,
    /// Unknown number, 0 in every known file.
    pub unknown_0: u32,
    /// Unknown byte, 1 in every known file.
    pub unknown_1: u8,
    /// Blueprint class of the saved object.
    pub class_path: FString,
}

impl Default for SaveHeader {
    /// Builds the header that the newest known files have.
    fn default() -> Self {
        Self {
            unknown_7: 7,
            ue4_version: 522,
            major: 4,
            minor: 27,
            patch: 2,
            changelist: 0,
            branch: "++UE4+Release-4.27".into(),
            unknown_0: 0,
            unknown_1: 1,
            class_path: SCENARIO_CLASS.into(),
        }
    }
}

impl SaveHeader {
    /// Returns the size of the whole payload header, with its derived fields.
    fn encoded_size(&self) -> Result<usize, Problem> {
        let mut writer = Writer::default();
        writer.save_header(self)?;
        Ok(writer.0.len() + 4 + 8 + 8)
    }
}

/// One scenario property.
#[derive(Debug, Clone, PartialEq)]
pub struct Record {
    /// Property name, with its exact spelling.
    pub name: FString,
    /// Property value.
    pub value: Value,
}

/// Value of a scenario property. The property's name decides its type.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    /// True or false.
    Bool(bool),
    /// Whole number.
    Int(i32),
    /// Decimal number.
    Float(f32),
    /// Text.
    Str(FString),
    /// X, Y and Z.
    Vector([f32; 3]),
    /// List of whole numbers.
    Ints(Vec<i32>),
    /// List of decimal numbers.
    Floats(Vec<f32>),
    /// List of texts.
    Strs(Vec<FString>),
    /// List of structs.
    Structs(StructArray),
    /// Unchanged bytes of a property this codec does not know.
    Raw(Vec<u8>),
}

/// A list of structs that share one type.
#[derive(Debug, Clone, PartialEq)]
pub struct StructArray {
    /// Name of the property that holds the list.
    pub name: FString,
    /// Position in a fixed-size array, 0 in every known file.
    pub array_index: i32,
    /// Name of the struct type.
    pub struct_name: FString,
    /// Identifier of the struct type.
    pub guid: [u8; 16],
    /// Fields of each struct.
    pub elements: Vec<Vec<Tag>>,
}

/// One field of a struct.
#[derive(Debug, Clone, PartialEq)]
pub struct Tag {
    /// Field name, with its generated suffix.
    pub name: FString,
    /// Position in a fixed-size array, 0 in every known file.
    pub array_index: i32,
    /// Field value.
    pub value: TagValue,
}

/// Value of a struct field. The file states its type.
#[derive(Debug, Clone, PartialEq)]
pub enum TagValue {
    /// Text.
    Str(FString),
    /// Whole number.
    Int(i32),
    /// Decimal number.
    Float(f32),
    /// List of structs.
    Structs(StructArray),
    /// A type that scenarios are not known to use, kept as bytes.
    Opaque {
        /// Type name, such as `StructProperty`.
        type_name: FString,
        /// Bytes that only this type has before its value.
        type_header: Vec<u8>,
        /// Bytes of the value.
        body: Vec<u8>,
    },
}

/// An Unreal Engine string exactly as stored: its units include the closing
/// zero, and an empty string may have no units at all.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FString {
    /// One byte per character.
    Narrow(Vec<u8>),
    /// UTF-16 units.
    Wide(Vec<u16>),
}

impl FString {
    /// Returns the text of a narrow ASCII string, which all known names are,
    /// and an empty text for any other string.
    fn known_name(&self) -> &str {
        match self {
            Self::Narrow(bytes) => bytes
                .strip_suffix(b"\0")
                .filter(|text| text.is_ascii())
                .and_then(|text| str::from_utf8(text).ok())
                .unwrap_or_default(),
            Self::Wide(_) => "",
        }
    }
}

impl From<&str> for FString {
    /// Stores text the way the engine does: ASCII as bytes, the rest as UTF-16.
    fn from(text: &str) -> Self {
        if text.is_empty() {
            Self::Narrow(Vec::new())
        } else if text.is_ascii() {
            Self::Narrow(text.bytes().chain([0]).collect())
        } else {
            Self::Wide(text.encode_utf16().chain([0]).collect())
        }
    }
}

impl fmt::Display for FString {
    /// Writes the text without its closing zero.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let text: String = match self {
            Self::Narrow(bytes) => bytes.iter().copied().map(char::from).collect(),
            Self::Wide(units) => String::from_utf16_lossy(units),
        };
        f.write_str(text.strip_suffix('\0').unwrap_or(&text))
    }
}

/// Bounds-checked reader of little-endian data.
struct Reader<'a> {
    /// Bytes not read yet.
    rest: &'a [u8],
    /// Offset of `rest` in the file or payload.
    offset: usize,
    /// Says whether offsets are in the file or in the payload.
    locate: fn(usize) -> Location,
}

impl<'a> Reader<'a> {
    /// Starts at offset 0 of `bytes`.
    fn new(bytes: &'a [u8], locate: fn(usize) -> Location) -> Self {
        Self {
            rest: bytes,
            offset: 0,
            locate,
        }
    }

    /// Builds a problem at the next unread byte.
    fn problem(&self, message: impl Into<String>) -> Problem {
        self.problem_at(self.offset, message)
    }

    /// Builds a problem at an earlier offset.
    fn problem_at(&self, offset: usize, message: impl Into<String>) -> Problem {
        Problem::new((self.locate)(offset), message)
    }

    /// Reads `count` bytes.
    fn take(&mut self, count: usize) -> Result<&'a [u8], Problem> {
        let (taken, rest) = self.rest.split_at_checked(count).ok_or_else(|| {
            let left = self.rest.len();
            self.problem(format!("expected {count} bytes, but only {left} are left"))
        })?;
        self.rest = rest;
        self.offset += count;
        Ok(taken)
    }

    /// Reads all bytes that are left.
    fn take_rest(&mut self) -> Vec<u8> {
        self.offset += self.rest.len();
        std::mem::take(&mut self.rest).to_vec()
    }

    /// Reads exactly `N` bytes.
    fn array<const N: usize>(&mut self) -> Result<[u8; N], Problem> {
        let mut bytes = [0; N];
        bytes.copy_from_slice(self.take(N)?);
        Ok(bytes)
    }

    /// Splits off a reader for the next `count` bytes.
    fn region(&mut self, count: usize) -> Result<Self, Problem> {
        let offset = self.offset;
        Ok(Self {
            rest: self.take(count)?,
            offset,
            locate: self.locate,
        })
    }

    /// Checks that every byte was read.
    fn finish(self) -> Result<(), Problem> {
        match self.rest.len() {
            0 => Ok(()),
            left => Err(self.problem(format!("{left} unexpected bytes after the value"))),
        }
    }

    /// Reads an unsigned byte.
    fn u8(&mut self) -> Result<u8, Problem> {
        self.array().map(u8::from_le_bytes)
    }

    /// Reads an unsigned 16-bit number.
    fn u16(&mut self) -> Result<u16, Problem> {
        self.array().map(u16::from_le_bytes)
    }

    /// Reads an unsigned 32-bit number.
    fn u32(&mut self) -> Result<u32, Problem> {
        self.array().map(u32::from_le_bytes)
    }

    /// Reads an unsigned 64-bit number.
    fn u64(&mut self) -> Result<u64, Problem> {
        self.array().map(u64::from_le_bytes)
    }

    /// Reads a signed 32-bit number.
    fn i32(&mut self) -> Result<i32, Problem> {
        self.array().map(i32::from_le_bytes)
    }

    /// Reads a 32-bit decimal number.
    fn f32(&mut self) -> Result<f32, Problem> {
        self.array().map(f32::from_le_bytes)
    }

    /// Reads a byte that must be 0 or 1.
    fn bool(&mut self) -> Result<bool, Problem> {
        let offset = self.offset;
        match self.u8()? {
            0 => Ok(false),
            1 => Ok(true),
            other => Err(self.problem_at(offset, format!("expected 0 or 1, found {other}"))),
        }
    }

    /// Reads a string and checks its closing zero.
    fn string(&mut self) -> Result<FString, Problem> {
        let offset = self.offset;
        let length = self.i32()?;
        let units = usize::try_from(length.unsigned_abs()).unwrap_or(usize::MAX);
        let (string, last) = if length < 0 {
            let (pairs, _) = self.take(units.saturating_mul(2))?.as_chunks::<2>();
            let units: Vec<_> = pairs.iter().copied().map(u16::from_le_bytes).collect();
            let last = units.last().copied();
            (FString::Wide(units), last)
        } else {
            let bytes = self.take(units)?.to_vec();
            let last = bytes.last().copied().map(u16::from);
            (FString::Narrow(bytes), last)
        };
        match last {
            None | Some(0) => Ok(string),
            Some(_) => Err(self.problem_at(offset, "the string has no closing zero")),
        }
    }

    /// Reads a 32-bit count and that many items.
    fn list<T>(
        &mut self,
        mut item: impl FnMut(&mut Self) -> Result<T, Problem>,
    ) -> Result<Vec<T>, Problem> {
        let count = self.u32()?;
        (0..count).map(|_| item(self)).collect()
    }

    /// Reads a signed 32-bit size that must not be negative.
    fn length(&mut self) -> Result<usize, Problem> {
        let offset = self.offset;
        let length = self.i32()?;
        usize::try_from(length)
            .map_err(|_| self.problem_at(offset, format!("the size {length} is negative")))
    }

    /// Reads the byte that announces a property GUID, which no known file has.
    fn no_property_guid(&mut self) -> Result<(), Problem> {
        let offset = self.offset;
        match self.u8()? {
            0 => Ok(()),
            flag => {
                let message = format!("property GUIDs are not supported (flag {flag})");
                Err(self.problem_at(offset, message))
            }
        }
    }

    /// Reads a number that must be `margin` less than the payload's `size`.
    fn expect_size(
        &mut self,
        size: u64,
        margin: u64,
        read: impl FnOnce(&mut Self) -> Result<u64, Problem>,
    ) -> Result<(), Problem> {
        let offset = self.offset;
        let stored = read(self)?;
        if stored.checked_add(margin) == Some(size) {
            return Ok(());
        }
        let message = format!("expected the payload size {size} minus {margin}, found {stored}");
        Err(self.problem_at(offset, message))
    }

    /// Reads one compressed record and returns its chunk size and content.
    fn container_record(&mut self) -> Result<(NonZeroUsize, Vec<u8>), Problem> {
        let offset = self.offset;
        if self.u64()? != MAGIC {
            return Err(self.problem_at(offset, "this is not a compressed Aimbeast save"));
        }
        let chunk_size = self.u64()?;
        let sizes = [self.u64()?, self.u64()?];
        if sizes != [self.u64()?, self.u64()?] {
            return Err(self.problem_at(offset, "the two copies of the sizes differ"));
        }
        let [compressed, uncompressed] = sizes;
        let chunk_size = usize::try_from(chunk_size)
            .ok()
            .and_then(NonZeroUsize::new)
            .filter(|chunk_size| uncompressed <= chunk_size.get() as u64)
            .ok_or_else(|| {
                let message = format!("{uncompressed} bytes do not fit in a chunk of {chunk_size}");
                self.problem_at(offset, message)
            })?;
        let stream_offset = self.offset;
        let stream = self.take(usize::try_from(compressed).unwrap_or(usize::MAX))?;
        let content = inflate(stream, uncompressed)
            .map_err(|message| self.problem_at(stream_offset, message))?;
        Ok((chunk_size, content))
    }

    /// Reads the payload header between its two derived size fields.
    fn save_header(&mut self) -> Result<SaveHeader, Problem> {
        Ok(SaveHeader {
            unknown_7: self.u32()?,
            ue4_version: self.u32()?,
            major: self.u16()?,
            minor: self.u16()?,
            patch: self.u16()?,
            changelist: self.u32()?,
            branch: self.string()?,
            unknown_0: self.u32()?,
            unknown_1: self.u8()?,
            class_path: self.scenario_class()?,
        })
    }

    /// Reads the class path, which must be the scenario class.
    fn scenario_class(&mut self) -> Result<FString, Problem> {
        let offset = self.offset;
        let class_path = self.string()?;
        if class_path.known_name() == SCENARIO_CLASS {
            return Ok(class_path);
        }
        let message = format!("\"{class_path}\" is not the scenario class");
        Err(self.problem_at(offset, message))
    }

    /// Reads one property. Its stored position is four less than its end.
    fn record(&mut self) -> Result<Record, Problem> {
        let name = self.string()?;
        let position_offset = self.offset;
        let position = self.u64()?;
        let size = usize::try_from(position)
            .ok()
            .and_then(|position| position.checked_add(4))
            .and_then(|end| end.checked_sub(self.offset))
            .ok_or_else(|| {
                let message = format!("the end position {position} of \"{name}\" is invalid");
                self.problem_at(position_offset, message)
            })?;
        let mut body = self.region(size)?;
        let value = body.value(name.known_name())?;
        body.finish()?;
        Ok(Record { name, value })
    }

    /// Reads the value of the property called `name`.
    fn value(&mut self, name: &str) -> Result<Value, Problem> {
        match name {
            "OnlyHeadshot?"
            | "InfiniteTime?"
            | "KillLimit?"
            | "CustomSpawnDelay?"
            | "SkipFirstSpawnDelay?"
            | "Enable Spawn Bots Threshold?"
            | "SpawnInOrderID?"
            | "SpawnInOrderBots?"
            | "CycleBotProfiles?"
            | "DisableSpawnOverlapProtection?"
            | "SpawnOverlapProtectionRefreshBeforeSpawning?"
            | "DivideByLifetime(ScorePerKill)"
            | "DisablePlayerMovement?"
            | "DisableThirdPerson?"
            | "RandomizeInitialPlayerSpawnPoint"
            | "FixedHFOVRange?"
            | "EnableTimeCap?"
            | "EndGameOnMiss?"
            | "Enable Events?"
            | "Cycle Bot Profiles Only with Events?"
            | "Cycle Bot Profiles Only With Events?" => self.bool().map(Value::Bool),
            "BotNumber" | "SpawnOverlapProtectionShape" | "Events Amount" => {
                self.i32().map(Value::Int)
            }
            "TimeScale"
            | "GravityMultiplier"
            | "TimeLimit"
            | "KillLimit"
            | "MapScale"
            | "CustomSpawnDelay"
            | "CustomSpawnDelayMax"
            | "Spawn Bots Threshold"
            | "SpawnOverlapProtectionTime"
            | "SpawnOverlapProtectionRadius"
            | "ScorePerKill"
            | "ScorePerBodyHit"
            | "ScorePerHeadshot"
            | "MB_TimeRange_1"
            | "MB_TimeRange_2"
            | "MB_TimeRange_3"
            | "MB_TimeRange_4"
            | "MB_RangeMultiplier_1"
            | "MB_RangeMultiplier_2"
            | "MB_RangeMultiplier_3"
            | "MB_RangeMultiplier_4"
            | "MB_MinValidTime"
            | "MB_ValidTimeLimit"
            | "MB_BonusPoints"
            | "MB_CheckInterval"
            | "CS_BonusPoints"
            | "CS_CheckInterval"
            | "HFOVRangeMin"
            | "HFOVRangeMax"
            | "TimeCap"
            | "EndGameOnMissCount"
            | "DistanceTraveledLimit"
            | "GameVersion" => self.f32().map(Value::Float),
            "ScenarioType"
            | "Difficulty"
            | "CharacterProfile"
            | "Map"
            | "SpawningSystem"
            | "OnBotCycleFinished"
            | "SpawnOverlapProtectionDurationType"
            | "SpawnCollisionHandling"
            | "ScoringSystem"
            | "PrimaryScoreMultiplier"
            | "SecondaryScoreMultiplier"
            | "CS_BotLeftMov"
            | "CS_BotRightMov"
            | "CS_BotForwardMov"
            | "CS_BotForwardLeftMov"
            | "CS_BotForwardRightMov"
            | "CS_BotBackMov"
            | "CS_BotBackLeftMov"
            | "CS_BotBackRightMov"
            | "OnPlayerDeath" => self.string().map(Value::Str),
            "SpawnOverlapProtectionBoxScale" => {
                Ok(Value::Vector([self.f32()?, self.f32()?, self.f32()?]))
            }
            "BotsGroups" => self.list(Self::i32).map(Value::Ints),
            "BotsWeight" => self.list(Self::f32).map(Value::Floats),
            "Bots" => self.list(Self::string).map(Value::Strs),
            "Events" => self.struct_array(MAX_DEPTH).map(Value::Structs),
            _ => Ok(Value::Raw(self.take_rest())),
        }
    }

    /// Reads a list of structs that may hold `depth` more levels of lists.
    fn struct_array(&mut self, depth: usize) -> Result<StructArray, Problem> {
        let depth = depth
            .checked_sub(1)
            .ok_or_else(|| self.problem("too many nested struct arrays"))?;
        let count = self.u32()?;
        let name = self.string()?;
        let type_offset = self.offset;
        let type_name = self.string()?;
        if type_name.known_name() != STRUCT_TYPE {
            let message = format!("expected {STRUCT_TYPE}, found \"{type_name}\"");
            return Err(self.problem_at(type_offset, message));
        }
        let size = self.length()?;
        let array_index = self.i32()?;
        let struct_name = self.string()?;
        let guid = self.array()?;
        self.no_property_guid()?;
        let mut body = self.region(size)?;
        let elements = (0..count)
            .map(|_| body.tags(depth))
            .collect::<Result<_, _>>()?;
        body.finish()?;
        Ok(StructArray {
            name,
            array_index,
            struct_name,
            guid,
            elements,
        })
    }

    /// Reads struct fields up to the name that ends them.
    fn tags(&mut self, depth: usize) -> Result<Vec<Tag>, Problem> {
        let mut tags = Vec::new();
        loop {
            let name = self.string()?;
            if name.known_name() == END_OF_TAGS {
                return Ok(tags);
            }
            tags.push(self.tag(name, depth)?);
        }
    }

    /// Reads the rest of the struct field called `name`.
    fn tag(&mut self, name: FString, depth: usize) -> Result<Tag, Problem> {
        let type_name = self.string()?;
        let size = self.length()?;
        let array_index = self.i32()?;
        let (type_header, inner_type) = self.type_header(type_name.known_name())?;
        self.no_property_guid()?;
        let mut body = self.region(size)?;
        let value = match type_name.known_name() {
            "StrProperty" => TagValue::Str(body.string()?),
            "IntProperty" => TagValue::Int(body.i32()?),
            "FloatProperty" => TagValue::Float(body.f32()?),
            "ArrayProperty" if inner_type.known_name() == STRUCT_TYPE => {
                TagValue::Structs(body.struct_array(depth)?)
            }
            _ => TagValue::Opaque {
                type_name,
                type_header,
                body: body.take_rest(),
            },
        };
        body.finish()?;
        Ok(Tag {
            name,
            array_index,
            value,
        })
    }

    /// Reads the bytes that only `type_name` has before its value, and returns
    /// them with the type name they start with, if any.
    fn type_header(&mut self, type_name: &str) -> Result<(Vec<u8>, FString), Problem> {
        let start = self.rest;
        let mut inner_type = FString::from("");
        if matches!(type_name, STRUCT_TYPE | "ArrayProperty") {
            inner_type = self.string()?;
        }
        if type_name == STRUCT_TYPE {
            self.array::<16>()?;
        }
        let header = &start[..start.len() - self.rest.len()];
        Ok((header.to_vec(), inner_type))
    }
}

/// Writer of little-endian data.
#[derive(Default)]
struct Writer(Vec<u8>);

impl Writer {
    /// Appends bytes.
    fn put(&mut self, bytes: impl AsRef<[u8]>) {
        self.0.extend_from_slice(bytes.as_ref());
    }

    /// Appends a size or count as a signed 32-bit number.
    fn length(&mut self, length: usize) -> Result<(), Problem> {
        self.put(self.checked_length(length)?.to_le_bytes());
        Ok(())
    }

    /// Converts a size, which is a problem if a signed 32-bit number cannot
    /// hold it.
    fn checked_length(&self, length: usize) -> Result<i32, Problem> {
        i32::try_from(length).map_err(|_| {
            let location = Location::PayloadOffset(self.0.len());
            Problem::new(location, format!("the size {length} is too large"))
        })
    }

    /// Appends a string.
    fn string(&mut self, string: &FString) -> Result<(), Problem> {
        match string {
            FString::Narrow(bytes) => {
                self.length(bytes.len())?;
                self.put(bytes);
            }
            FString::Wide(units) => {
                let length = -self.checked_length(units.len())?;
                self.put(length.to_le_bytes());
                units.iter().for_each(|unit| self.put(unit.to_le_bytes()));
            }
        }
        Ok(())
    }

    /// Appends a count and that many items.
    fn list<T>(
        &mut self,
        items: &[T],
        mut item: impl FnMut(&mut Self, &T) -> Result<(), Problem>,
    ) -> Result<(), Problem> {
        self.length(items.len())?;
        items.iter().try_for_each(|value| item(self, value))
    }

    /// Appends the payload header between its two derived size fields.
    fn save_header(&mut self, header: &SaveHeader) -> Result<(), Problem> {
        self.put(header.unknown_7.to_le_bytes());
        self.put(header.ue4_version.to_le_bytes());
        self.put(header.major.to_le_bytes());
        self.put(header.minor.to_le_bytes());
        self.put(header.patch.to_le_bytes());
        self.put(header.changelist.to_le_bytes());
        self.string(&header.branch)?;
        self.put(header.unknown_0.to_le_bytes());
        self.put([header.unknown_1]);
        self.string(&header.class_path)
    }

    /// Appends one property. `start` is the payload offset of this writer.
    fn record(&mut self, record: &Record, start: usize) -> Result<(), Problem> {
        let mut body = Self::default();
        body.value(&record.value)?;
        self.string(&record.name)?;
        let end = start + self.0.len() + 8 + body.0.len();
        self.put((end as u64 - 4).to_le_bytes());
        self.put(body.0);
        Ok(())
    }

    /// Appends a property value.
    fn value(&mut self, value: &Value) -> Result<(), Problem> {
        match value {
            Value::Bool(value) => self.put([u8::from(*value)]),
            Value::Int(value) => self.put(value.to_le_bytes()),
            Value::Float(value) => self.put(value.to_le_bytes()),
            Value::Str(value) => self.string(value)?,
            Value::Vector(axes) => axes.iter().for_each(|axis| self.put(axis.to_le_bytes())),
            Value::Ints(values) => self.list(values, |writer, value| {
                writer.put(value.to_le_bytes());
                Ok(())
            })?,
            Value::Floats(values) => self.list(values, |writer, value| {
                writer.put(value.to_le_bytes());
                Ok(())
            })?,
            Value::Strs(values) => self.list(values, Self::string)?,
            Value::Structs(array) => self.struct_array(array)?,
            Value::Raw(bytes) => self.put(bytes),
        }
        Ok(())
    }

    /// Appends a list of structs.
    fn struct_array(&mut self, array: &StructArray) -> Result<(), Problem> {
        let mut body = Self::default();
        for element in &array.elements {
            body.tags(element)?;
        }
        self.length(array.elements.len())?;
        self.string(&array.name)?;
        self.string(&STRUCT_TYPE.into())?;
        self.length(body.0.len())?;
        self.put(array.array_index.to_le_bytes());
        self.string(&array.struct_name)?;
        self.put(array.guid);
        self.put([0]);
        self.put(body.0);
        Ok(())
    }

    /// Appends struct fields and the name that ends them.
    fn tags(&mut self, tags: &[Tag]) -> Result<(), Problem> {
        tags.iter().try_for_each(|tag| self.tag(tag))?;
        self.string(&END_OF_TAGS.into())
    }

    /// Appends one struct field.
    fn tag(&mut self, tag: &Tag) -> Result<(), Problem> {
        let mut header = Self::default();
        let mut body = Self::default();
        let type_name = match &tag.value {
            TagValue::Str(value) => {
                body.string(value)?;
                "StrProperty".into()
            }
            TagValue::Int(value) => {
                body.put(value.to_le_bytes());
                "IntProperty".into()
            }
            TagValue::Float(value) => {
                body.put(value.to_le_bytes());
                "FloatProperty".into()
            }
            TagValue::Structs(array) => {
                header.string(&STRUCT_TYPE.into())?;
                body.struct_array(array)?;
                "ArrayProperty".into()
            }
            TagValue::Opaque {
                type_name,
                type_header,
                body: bytes,
            } => {
                header.put(type_header);
                body.put(bytes);
                type_name.clone()
            }
        };
        self.string(&tag.name)?;
        self.string(&type_name)?;
        self.length(body.0.len())?;
        self.put(tag.array_index.to_le_bytes());
        self.put(header.0);
        self.put([0]);
        self.put(body.0);
        Ok(())
    }
}

/// Tests for the `.scen` codec.
#[cfg(test)]
mod tests {
    use super::*;

    /// Builds a property.
    fn record(name: &str, value: Value) -> Record {
        Record {
            name: name.into(),
            value,
        }
    }

    /// Builds a struct field.
    fn tag(name: &str, value: TagValue) -> Tag {
        Tag {
            name: name.into(),
            array_index: 0,
            value,
        }
    }

    /// Builds a struct array.
    fn structs(name: &str, elements: Vec<Vec<Tag>>) -> StructArray {
        StructArray {
            name: name.into(),
            array_index: 0,
            struct_name: "Entry".into(),
            guid: *b"0123456789abcdef",
            elements,
        }
    }

    /// Builds struct arrays nested `depth` levels deep.
    fn nested(depth: usize) -> StructArray {
        (1..depth).fold(structs("Events", vec![vec![]]), |inner, _| {
            structs("Events", vec![vec![tag("Inner", TagValue::Structs(inner))]])
        })
    }

    /// Builds a scenario from its properties.
    fn scenario(records: Vec<Record>) -> Scenario {
        Scenario {
            header: SaveHeader::default(),
            records,
        }
    }

    /// Builds a scenario with every kind of property and struct field.
    fn sample() -> Scenario {
        let opaque = TagValue::Opaque {
            type_name: STRUCT_TYPE.into(),
            type_header: b"\x05\0\0\0Quat\0fedcba9876543210".to_vec(),
            body: vec![9; 16],
        };
        let texts = TagValue::Opaque {
            type_name: "ArrayProperty".into(),
            type_header: b"\x0c\0\0\0StrProperty\0".to_vec(),
            body: b"\x01\0\0\0\x02\0\0\0A\0".to_vec(),
        };
        let name = TagValue::Opaque {
            type_name: "NameProperty".into(),
            type_header: Vec::new(),
            body: b"\x02\0\0\0B\0".to_vec(),
        };
        let triggered = structs(
            "EventsTriggered_28",
            vec![
                vec![tag("Weapon_15", TagValue::Str("PISTOL".into()))],
                vec![
                    tag("Rotation", opaque),
                    tag("Texts", texts),
                    tag("Id", name),
                ],
            ],
        );
        let event = vec![
            tag("EventTrigger_2", TagValue::Str("".into())),
            tag("SessionTime_9", TagValue::Int(45)),
            tag("EventChance_6", TagValue::Float(0.5)),
            tag("EventsTriggered_28", TagValue::Structs(triggered)),
        ];
        scenario(vec![
            record("ScenarioType", Value::Str("CLICKING".into())),
            record("Map", Value::Str("Zażółć".into())),
            record("TimeLimit", Value::Float(60.0)),
            record("OnlyHeadshot?", Value::Bool(true)),
            record("BotNumber", Value::Int(-3)),
            record(
                "SpawnOverlapProtectionBoxScale",
                Value::Vector([1.0, -2.5, 0.0]),
            ),
            record("Bots", Value::Strs(vec!["A".into(), "".into()])),
            record("BotsWeight", Value::Floats(vec![1.0, 0.25])),
            record("BotsGroups", Value::Ints(vec![1, 2])),
            record("Events", Value::Structs(structs("Events", vec![event]))),
            record("Added By A Newer Build", Value::Raw(vec![1, 2, 3])),
            record("Cycle Bot Profiles Only With Events?", Value::Bool(false)),
        ])
    }

    /// Encodes a scenario that must be valid.
    fn encode(scenario: &Scenario) -> Vec<u8> {
        scenario.encode().expect("the scenario is small")
    }

    /// Replaces the only occurrence of `from` with equally many bytes.
    fn patch(payload: &[u8], from: &[u8], to: &[u8]) -> (Vec<u8>, usize) {
        assert_eq!(from.len(), to.len());
        let mut found = (0..payload.len()).filter(|start| payload[*start..].starts_with(from));
        let start = found.next().expect("the bytes are in the payload");
        assert_eq!(found.next(), None, "the bytes are not unique");
        let mut patched = payload.to_vec();
        patched[start..start + to.len()].copy_from_slice(to);
        (patched, start)
    }

    /// Asserts that decoding reports a problem at a payload offset.
    fn assert_problem(payload: &[u8], offset: usize, message: &str) {
        let problem = Scenario::decode(payload).expect_err("the payload is invalid");
        assert_eq!(problem.location, Location::PayloadOffset(offset));
        assert!(problem.message.contains(message), "{problem}");
    }

    /// A minimal payload matches the layout in the spec byte for byte.
    #[test]
    fn encode_matches_the_spec() {
        let payload = encode(&scenario(vec![record(
            "ScenarioType",
            Value::Str("CLICKING".into()),
        )]));
        let expected = [
            b"\x94\0\0\0\x07\0\0\0\x0a\x02\0\0\x04\0\x1b\0\x02\0\0\0\0\0".as_slice(),
            b"\x13\0\0\0++UE4+Release-4.27\0\0\0\0\0\x01",
            b"\x28\0\0\0/Game/Aimbeast/SGOs/Scenario.Scenario_C\0",
            b"\x90\0\0\0\0\0\0\0\x01\0\0\0\0\0\0\0",
            b"\x0d\0\0\0ScenarioType\0\x90\0\0\0\0\0\0\0\x09\0\0\0CLICKING\0",
            b"\0\0\0\0",
        ]
        .concat();
        assert_eq!(payload, expected);
    }

    /// Every kind of value survives encoding and decoding.
    #[test]
    fn payload_round_trips() {
        let scenario = sample();
        let payload = encode(&scenario);
        assert_eq!(Scenario::decode(&payload), Ok(scenario));
    }

    /// Strings keep the form they were stored in, even one the engine would
    /// not choose itself.
    #[test]
    fn strings_keep_their_stored_form() {
        let forms = [
            FString::Narrow(vec![]),
            FString::Narrow(vec![0]),
            FString::Narrow(b"caf\xe9\0".to_vec()),
            FString::Wide(vec![0]),
            FString::Wide(vec![0x41, 0]),
            FString::Wide(vec![0xd800, 0]),
        ];
        for form in forms {
            let scenario = scenario(vec![record("Map", Value::Str(form))]);
            assert_eq!(Scenario::decode(&encode(&scenario)), Ok(scenario));
        }
        assert_eq!(FString::Narrow(b"caf\xe9\0".to_vec()).to_string(), "café");
        assert_eq!(FString::from("Zażółć").to_string(), "Zażółć");
    }

    /// A payload cut anywhere is a problem.
    #[test]
    fn truncated_payload_is_a_problem() {
        let payload = encode(&sample());
        for end in 0..payload.len() {
            assert!(Scenario::decode(&payload[..end]).is_err(), "cut at {end}");
        }
    }

    /// Any single changed byte gives either a problem or a payload that still
    /// encodes to the same bytes.
    #[test]
    fn changed_bytes_never_panic_or_get_lost() {
        let payload = encode(&sample());
        for index in 0..payload.len() {
            for byte in [0x00, 0x01, 0x7f, 0x80, 0xff, payload[index] ^ 1] {
                let mut changed = payload.clone();
                changed[index] = byte;
                if let Ok(scenario) = Scenario::decode(&changed) {
                    assert_eq!(encode(&scenario), changed, "byte {index} set to {byte}");
                }
            }
        }
    }

    /// Damaged fields are reported where they are.
    #[test]
    fn damaged_fields_give_their_offset() {
        let payload = encode(&sample());
        let (class, _) = patch(&payload, b"Scenario.Scenario_C", b"Scenario.Scenario_X");
        assert_problem(&class, 50, "is not the scenario class");
        let (terminator, start) = patch(&payload, b"\x09\0\0\0CLICKING\0", b"\x09\0\0\0CLICKING!");
        assert_problem(&terminator, start, "no closing zero");
        let (count, start) = patch(
            &payload,
            b"\x02\0\0\0\x02\0\0\0A\0",
            b"\xff\xff\xff\xff\x02\0\0\0A\0",
        );
        assert_problem(&count, start + 14, "expected 4 bytes");
        let (size, start) = patch(
            &payload,
            b"IntProperty\0\x04\0\0\0",
            b"IntProperty\0\xff\xff\xff\xff",
        );
        assert_problem(&size, start + 12, "the size -1 is negative");
        let (text, start) = patch(&payload, b"\x05\0\0\0Quat\0", b"\xff\xff\0\0Quat\0");
        assert_problem(&text, start + 4, "expected 65535 bytes");
        let mut tail = payload.clone();
        *tail.last_mut().expect("the payload has bytes") = 1;
        assert_problem(&tail, payload.len() - 4, "expected four zero bytes");
        assert_problem(&[payload, vec![0]].concat(), 0, "the payload size");
    }

    /// Nesting is limited, so a crafted file cannot exhaust the stack.
    #[test]
    fn deep_nesting_is_a_problem() {
        let deep = |depth| scenario(vec![record("Events", Value::Structs(nested(depth)))]);
        let allowed = deep(MAX_DEPTH);
        assert_eq!(Scenario::decode(&encode(&allowed)), Ok(allowed));
        let problem = Scenario::decode(&encode(&deep(MAX_DEPTH + 1))).expect_err("it is too deep");
        assert!(problem.message.contains("too many nested"), "{problem}");
    }

    /// Payloads are split at the chunk size and joined again.
    #[test]
    fn container_round_trips() {
        for (chunk_size, records) in [(4, 3), (5, 2), (10, 1), (100, 1)] {
            let container = Container {
                chunk_size: NonZeroUsize::new(chunk_size).expect("the size is not zero"),
                payload: b"0123456789".to_vec(),
            };
            let file = container.write().expect("memory does not fail");
            let magic = MAGIC.to_le_bytes();
            let found = file.windows(8).filter(|bytes| *bytes == magic).count();
            assert_eq!(found, records, "chunks of {chunk_size}");
            assert_eq!(Container::read(&file), Ok(container));
        }
    }

    /// A container cut anywhere, or with a damaged header or stream, is a
    /// problem.
    #[test]
    fn damaged_container_is_a_problem() {
        let container = Container {
            chunk_size: NonZeroUsize::new(100).expect("the size is not zero"),
            payload: b"0123456789".to_vec(),
        };
        let file = container.write().expect("memory does not fail");
        for end in 0..file.len() {
            assert!(Container::read(&file[..end]).is_err(), "cut at {end}");
        }
        for index in (0..file.len()).filter(|index| !(8..16).contains(index)) {
            let mut changed = file.clone();
            changed[index] ^= 0xff;
            assert_ne!(Container::read(&changed), Ok(container.clone()), "{index}");
        }
    }

    /// A compressed stream must be complete and fill its record.
    #[test]
    fn inflate_checks_the_whole_stream() {
        let mut stream = Vec::new();
        ZlibEncoder::new(b"0123456789".as_slice(), Compression::default())
            .read_to_end(&mut stream)
            .expect("memory does not fail");
        assert_eq!(inflate(&stream, 10), Ok(b"0123456789".to_vec()));
        assert!(inflate(&stream, 9).is_err());
        assert!(inflate(&stream, 11).is_err());
        assert!(inflate(&[stream.as_slice(), b"x"].concat(), 10).is_err());
        for end in 0..stream.len() {
            assert!(inflate(&stream[..end], 10).is_err(), "cut at {end}");
        }
    }
}
