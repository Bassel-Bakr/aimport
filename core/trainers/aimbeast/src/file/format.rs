//! Codec of Aimbeast save files: scenarios (docs/aimbeast-scen-format.md), bots,
//! characters, weapons and maps (docs/aimbeast-sgo-format.md).
//!
//! A file is a [`Container`] of compressed chunks around one payload, and the
//! payload is a [`SaveObject`]. Sizes, counts and offsets are checked on reading
//! and recomputed on writing; everything else is kept as stored, so decoding
//! and encoding a payload gives back the same bytes.

#[cfg(test)]
mod tests;

use crate::AIMBEAST;
use std::cell::RefCell;
use std::io::Read;
use std::num::NonZeroUsize;
use std::{fmt, io};

use crate::file::schema::{Class, Kind, SCENARIO};
use contracts::problem::{Location, Problem};
use flate2::bufread::ZlibDecoder;
use flate2::{Compress, Compression, FlushCompress, Status};

/// First eight bytes of every container record, read as a little-endian number.
const MAGIC: u64 = 0x9E2A_83C1;

/// Name that ends a list of tags.
const END_OF_TAGS: &str = "None";

/// Type name of a struct tag, and of the elements of a struct array.
const STRUCT_TYPE: &str = "StructProperty";

/// Identifier of the structs that belong to the engine.
const NO_GUID: [u8; 16] = [0; 16];

/// Name of the struct for a point.
const POINT: &str = "Vector2D";

/// Structs that the engine stores as bare numbers instead of fields.
const BARE_STRUCTS: [&str; 4] = [POINT, "Vector", "Rotator", "Quat"];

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
        let mut file = Writer(Vec::with_capacity(self.payload.len() / 4 + 128));
        for chunk in self.payload.chunks(self.chunk_size.get()) {
            file.put(MAGIC.to_le_bytes());
            file.put((self.chunk_size.get() as u64).to_le_bytes());
            let sizes = file.gap::<32>();
            let start = file.0.len();
            deflate(chunk, &mut file.0)?;
            let compressed = (file.0.len() - start) as u64;
            for (index, size) in [compressed, chunk.len() as u64]
                .repeat(2)
                .iter()
                .enumerate()
            {
                file.fill(sizes + 8 * index, size.to_le_bytes());
            }
        }
        Ok(file.0)
    }
}

thread_local! {
    /// The compressor of this thread. Most files are so small that a new one for each would take
    /// longer than its work.
    static COMPRESSOR: RefCell<Compress> =
        RefCell::new(Compress::new(Compression::default(), true));
}

/// Compresses bytes into one zlib stream at the end of a file.
fn deflate(bytes: &[u8], file: &mut Vec<u8>) -> io::Result<()> {
    COMPRESSOR.with_borrow_mut(|compressor| {
        compressor.reset();
        let mut rest = bytes;
        while compressor.compress_vec(rest, file, FlushCompress::Finish)? != Status::StreamEnd {
            rest = &bytes[compressor.total_in() as usize..];
            file.reserve(file.len().max(64));
        }
        Ok(())
    })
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

/// Tells whether the game makes an object of a class from a file (`RamaSave_LoadStaticDataFromFile`, 0x1408787c0). It only needs the beginning for that, and starts with what it could read if
/// anything further on is damaged.
pub(crate) fn opens(file: &[u8], class: &Class) -> bool {
    let payload = beginning(file).unwrap_or_default();
    let mut reader = Reader::new(&payload, Location::PayloadOffset);
    reader.begins(class).unwrap_or_default()
}

/// Returns the payload of the first compressed record without its size, up to the first damage. A file that does not begin like a compressed one is a payload itself (0x1408756d0).
fn beginning(file: &[u8]) -> Result<Vec<u8>, Problem> {
    let mut reader = Reader::new(file, Location::FileOffset);
    if reader.u64()? != MAGIC {
        return Ok(file.to_vec());
    }
    let [_, _, _, _, size] = [(); 5].map(|()| reader.u64());
    let mut decoder = ZlibDecoder::new(reader.rest).take(size?);
    let mut content = Vec::new();
    let mut byte = [0];
    while matches!(decoder.read(&mut byte), Ok(1)) {
        content.extend(byte);
    }
    let mut reader = Reader::new(&content, Location::PayloadOffset);
    let size = reader.length()?;
    Ok(reader.rest.iter().copied().take(size).collect())
}

/// A decoded payload.
#[derive(Debug, Clone, PartialEq)]
pub struct SaveObject {
    /// Engine and class information before the records.
    pub header: SaveHeader,
    /// Properties in file order.
    pub records: Vec<Record>,
}

impl SaveObject {
    /// Decodes a decompressed payload, which must be of the given class.
    pub fn decode(payload: &[u8], class: &Class) -> Result<Self, Problem> {
        let mut reader = Reader::new(payload, Location::PayloadOffset);
        let size = payload.len() as u64;
        reader.expect_size(size, 4, |reader| reader.u32().map(u64::from))?;
        let header = reader.save_header(class)?;
        reader.expect_size(size, 8, Reader::u64)?;
        let count = reader.u64()?;
        let records = (0..count)
            .map(|_| reader.record(class))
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
        let mut writer = Writer::default();
        let size = writer.gap::<4>();
        let start = writer.0.len();
        writer.save_header(&self.header)?;
        let long_size = writer.gap::<8>();
        writer.put((self.records.len() as u64).to_le_bytes());
        for record in &self.records {
            writer.record(record)?;
        }
        writer.put([0; 4]);
        writer.fill_size(size, start)?;
        writer.fill(long_size, (writer.0.len() as u64 - 8).to_le_bytes());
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
    /// Builds the header that the newest known scenarios have.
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
            class_path: SCENARIO.path.into(),
        }
    }
}

/// One property.
#[derive(Debug, Clone, PartialEq)]
pub struct Record {
    /// Property name, with its exact spelling.
    pub name: FString,
    /// Property value.
    pub value: Value,
}

/// Value of a property. The class and the property's name decide its type.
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
    /// Fields of each struct. One of [`BARE_STRUCTS`] has none, so it is one [`Tag::bare`].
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

impl Tag {
    /// Builds a struct without fields in a list of them, which has no name.
    fn bare(value: TagValue) -> Self {
        Self {
            name: FString::from(""),
            array_index: 0,
            value,
        }
    }

    /// Builds a point in a list of them.
    pub fn point(axes: [f32; 2]) -> Self {
        Self::bare(TagValue::Point(axes))
    }
}

/// Value of a struct field. The file states its type.
#[derive(Debug, Clone, PartialEq)]
pub enum TagValue {
    /// True or false.
    Bool(bool),
    /// Text.
    Str(FString),
    /// Whole number.
    Int(i32),
    /// Decimal number.
    Float(f32),
    /// X and Y.
    Point([f32; 2]),
    /// X, Y and Z.
    Vector([f32; 3]),
    /// A rotation as pitch, yaw and roll in degrees.
    Rotator([f32; 3]),
    /// A rotation as X, Y, Z and W.
    Quat([f32; 4]),
    /// Fields of a rotation, a translation and a scale.
    Transform(Vec<Tag>),
    /// List of structs.
    Structs(StructArray),
    /// Any other type, kept as bytes.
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
#[derive(Debug, Clone, Eq)]
pub enum FString {
    /// ASCII text of this program, which is not empty and has no closing zero. Files are never read
    /// into it.
    Known(&'static str),
    /// One byte per character.
    Narrow(Vec<u8>),
    /// UTF-16 units.
    Wide(Vec<u16>),
}

impl FString {
    /// Stores text the way the engine does: ASCII as bytes, the rest as UTF-16.
    pub fn new(text: &str) -> Self {
        if text.is_empty() {
            Self::Narrow(Vec::new())
        } else if text.is_ascii() {
            Self::Narrow([text.as_bytes(), &[0]].concat())
        } else {
            Self::Wide(text.encode_utf16().chain([0]).collect())
        }
    }

    /// Tells whether it is some text, in any case of its ASCII letters.
    pub fn is(&self, text: &str) -> bool {
        match self {
            Self::Known(own) => own.eq_ignore_ascii_case(text),
            Self::Narrow(bytes) if text.is_ascii() => {
                let own = bytes.strip_suffix(b"\0").unwrap_or(bytes);
                own.eq_ignore_ascii_case(text.as_bytes())
            }
            Self::Narrow(_) | Self::Wide(_) => self.to_string().eq_ignore_ascii_case(text),
        }
    }

    /// Returns the text of a narrow ASCII string, which all known names are,
    /// and an empty text for any other string.
    fn known_name(&self) -> &str {
        match self {
            Self::Known(text) => text,
            Self::Narrow(bytes) => bytes
                .strip_suffix(b"\0")
                .filter(|text| text.is_ascii())
                .and_then(|text| str::from_utf8(text).ok())
                .unwrap_or_default(),
            Self::Wide(_) => "",
        }
    }
}

impl From<&'static str> for FString {
    /// Stores text of this program, without a copy if it is ASCII.
    fn from(text: &'static str) -> Self {
        if text.is_empty() || !text.is_ascii() {
            Self::new(text)
        } else {
            Self::Known(text)
        }
    }
}

impl PartialEq for FString {
    /// Compares what is stored in a file.
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Known(text), Self::Known(other)) => text == other,
            (Self::Narrow(bytes), Self::Narrow(other)) => bytes == other,
            (Self::Wide(units), Self::Wide(other)) => units == other,
            (Self::Known(text), Self::Narrow(bytes)) | (Self::Narrow(bytes), Self::Known(text)) => {
                bytes.strip_suffix(b"\0") == Some(text.as_bytes())
            }
            _ => false,
        }
    }
}

impl fmt::Display for FString {
    /// Writes the text without its closing zero.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let text: String = match self {
            Self::Known(text) => return f.write_str(text),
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

    /// Reads `N` 32-bit decimal numbers.
    fn numbers<const N: usize>(&mut self) -> Result<[f32; N], Problem> {
        let mut numbers = [0.0; N];
        for number in &mut numbers {
            *number = self.f32()?;
        }
        Ok(numbers)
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
    fn save_header(&mut self, class: &Class) -> Result<SaveHeader, Problem> {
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
            class_path: self.class_path(class)?,
        })
    }

    /// Reads the beginning of a payload without its size like the game, and tells whether an object of a class follows: the versions, a list of texts, whether there is an object, and the path
    /// of its class, which the game finds in any case.
    fn begins(&mut self, class: &Class) -> Result<bool, Problem> {
        self.u32()?;
        self.u32()?;
        self.u16()?;
        self.u16()?;
        self.u16()?;
        self.u32()?;
        self.string()?;
        self.list(Self::string)?;
        Ok(self.u8()? != 0 && self.string()?.is(class.path))
    }

    /// Reads the class path, which must be the one of the class.
    fn class_path(&mut self, class: &Class) -> Result<FString, Problem> {
        let offset = self.offset;
        let class_path = self.string()?;
        if class_path.known_name() == class.path {
            return Ok(class_path);
        }
        let extension = class.extension;
        let message = format!("\"{class_path}\" is not the class of .{extension} files");
        Err(self.problem_at(offset, message))
    }

    /// Reads one property. Its stored position is four less than its end.
    fn record(&mut self, class: &Class) -> Result<Record, Problem> {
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
        let value = body.value(class.kind(name.known_name()))?;
        body.finish()?;
        Ok(Record { name, value })
    }

    /// Reads a value of some type. Without one, it keeps all bytes.
    fn value(&mut self, kind: Option<Kind>) -> Result<Value, Problem> {
        match kind {
            Some(Kind::Bool) => self.bool().map(Value::Bool),
            Some(Kind::Int) => self.i32().map(Value::Int),
            Some(Kind::Float) => self.f32().map(Value::Float),
            Some(Kind::Str) => self.string().map(Value::Str),
            Some(Kind::Vector) => self.numbers().map(Value::Vector),
            Some(Kind::Ints) => self.list(Self::i32).map(Value::Ints),
            Some(Kind::Floats) => self.list(Self::f32).map(Value::Floats),
            Some(Kind::Strs) => self.list(Self::string).map(Value::Strs),
            Some(Kind::Structs) => self
                .struct_array(AIMBEAST.file_format.max_depth)
                .map(Value::Structs),
            None => Ok(Value::Raw(self.take_rest())),
        }
    }

    /// Reads a list of structs, with `depth` levels of structs at most.
    fn struct_array(&mut self, depth: usize) -> Result<StructArray, Problem> {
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
            .map(|_| body.element(struct_name.known_name(), depth))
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

    /// Reads one struct of a list: the numbers of one without fields, or else its fields.
    fn element(&mut self, struct_name: &str, depth: usize) -> Result<Vec<Tag>, Problem> {
        let value = match struct_name {
            POINT => TagValue::Point(self.numbers()?),
            "Vector" => TagValue::Vector(self.numbers()?),
            "Rotator" => TagValue::Rotator(self.numbers()?),
            "Quat" => TagValue::Quat(self.numbers()?),
            _ => return self.tags(depth),
        };
        Ok(vec![Tag::bare(value)])
    }

    /// Reads struct fields up to the name that ends them. There may be `depth`
    /// levels of structs, with this one.
    fn tags(&mut self, depth: usize) -> Result<Vec<Tag>, Problem> {
        let depth = depth
            .checked_sub(1)
            .ok_or_else(|| self.problem("too many nested structs"))?;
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
        let has_no_guid = type_header.ends_with(&NO_GUID);
        let value = match (type_name.known_name(), inner_type.known_name()) {
            ("BoolProperty", _) => TagValue::Bool(type_header == [1]),
            ("StrProperty", _) => TagValue::Str(body.string()?),
            ("IntProperty", _) => TagValue::Int(body.i32()?),
            ("FloatProperty", _) => TagValue::Float(body.f32()?),
            ("ArrayProperty", STRUCT_TYPE) => TagValue::Structs(body.struct_array(depth)?),
            (STRUCT_TYPE, POINT) if has_no_guid => TagValue::Point(body.numbers()?),
            (STRUCT_TYPE, "Vector") if has_no_guid => TagValue::Vector(body.numbers()?),
            (STRUCT_TYPE, "Quat") if has_no_guid => TagValue::Quat(body.numbers()?),
            (STRUCT_TYPE, "Transform") if has_no_guid => TagValue::Transform(body.tags(depth)?),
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
    /// them with the type name they start with, if any. For a bool, they are
    /// the value itself.
    fn type_header(&mut self, type_name: &str) -> Result<(Vec<u8>, FString), Problem> {
        let start = self.rest;
        let mut inner_type = FString::from("");
        match type_name {
            "BoolProperty" => _ = self.bool()?,
            "ArrayProperty" | "ByteProperty" | "EnumProperty" => inner_type = self.string()?,
            STRUCT_TYPE => {
                inner_type = self.string()?;
                self.array::<16>()?;
            }
            _ => {}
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
            FString::Known(text) => self.text(text)?,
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

    /// Appends text as a string.
    fn text(&mut self, text: &str) -> Result<(), Problem> {
        if text.is_empty() || !text.is_ascii() {
            return self.string(&FString::new(text));
        }
        self.length(text.len() + 1)?;
        self.put(text);
        self.put([0]);
        Ok(())
    }

    /// Appends zeros for something that is only known later, and returns where they start.
    fn gap<const SIZE: usize>(&mut self) -> usize {
        self.put([0; SIZE]);
        self.0.len() - SIZE
    }

    /// Writes into an earlier gap.
    fn fill<const SIZE: usize>(&mut self, gap: usize, bytes: [u8; SIZE]) {
        self.0[gap..gap + SIZE].copy_from_slice(&bytes);
    }

    /// Writes the size of everything since `start` into an earlier gap.
    fn fill_size(&mut self, gap: usize, start: usize) -> Result<(), Problem> {
        let size = self.checked_length(self.0.len() - start)?;
        self.fill(gap, size.to_le_bytes());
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

    /// Appends one property.
    fn record(&mut self, record: &Record) -> Result<(), Problem> {
        self.string(&record.name)?;
        let end = self.gap::<8>();
        self.value(&record.value)?;
        let last = self.0.len() - 4;
        self.fill(end, (last as u64).to_le_bytes());
        Ok(())
    }

    /// Appends a property value.
    fn value(&mut self, value: &Value) -> Result<(), Problem> {
        match value {
            Value::Bool(value) => self.put([u8::from(*value)]),
            Value::Int(value) => self.put(value.to_le_bytes()),
            Value::Float(value) => self.put(value.to_le_bytes()),
            Value::Str(value) => self.string(value)?,
            Value::Vector(axes) => self.numbers(axes),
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
        self.length(array.elements.len())?;
        self.string(&array.name)?;
        self.text(STRUCT_TYPE)?;
        let size = self.gap::<4>();
        self.put(array.array_index.to_le_bytes());
        self.string(&array.struct_name)?;
        self.put(array.guid);
        self.put([0]);
        let start = self.0.len();
        let mut elements = array.elements.iter();
        if BARE_STRUCTS.contains(&array.struct_name.known_name()) {
            let mut values = elements.flatten();
            values.try_for_each(|tag| self.tag_value(&tag.value))?;
        } else {
            elements.try_for_each(|element| self.tags(element))?;
        }
        self.fill_size(size, start)
    }

    /// Appends decimal numbers without their count.
    fn numbers(&mut self, numbers: &[f32]) {
        numbers.iter().for_each(|it| self.put(it.to_le_bytes()));
    }

    /// Appends the name and identifier of a struct that belongs to the engine.
    fn engine_struct(&mut self, name: &str) -> Result<(), Problem> {
        self.text(name)?;
        self.put(NO_GUID);
        Ok(())
    }

    /// Appends struct fields and the name that ends them.
    fn tags(&mut self, tags: &[Tag]) -> Result<(), Problem> {
        tags.iter().try_for_each(|tag| self.tag(tag))?;
        self.text(END_OF_TAGS)
    }

    /// Appends one struct field.
    fn tag(&mut self, tag: &Tag) -> Result<(), Problem> {
        self.string(&tag.name)?;
        self.type_name(&tag.value)?;
        let size = self.gap::<4>();
        self.put(tag.array_index.to_le_bytes());
        self.type_header(&tag.value)?;
        self.put([0]);
        let start = self.0.len();
        self.tag_value(&tag.value)?;
        self.fill_size(size, start)
    }

    /// Appends the name of the type of a struct field.
    fn type_name(&mut self, value: &TagValue) -> Result<(), Problem> {
        self.text(match value {
            TagValue::Bool(_) => "BoolProperty",
            TagValue::Str(_) => "StrProperty",
            TagValue::Int(_) => "IntProperty",
            TagValue::Float(_) => "FloatProperty",
            TagValue::Point(_)
            | TagValue::Vector(_)
            | TagValue::Rotator(_)
            | TagValue::Quat(_)
            | TagValue::Transform(_) => STRUCT_TYPE,
            TagValue::Structs(_) => "ArrayProperty",
            TagValue::Opaque { type_name, .. } => return self.string(type_name),
        })
    }

    /// Appends the bytes that only some types have before the value of a struct field.
    fn type_header(&mut self, value: &TagValue) -> Result<(), Problem> {
        match value {
            TagValue::Bool(value) => self.put([u8::from(*value)]),
            TagValue::Point(_) => self.engine_struct(POINT)?,
            TagValue::Vector(_) => self.engine_struct("Vector")?,
            TagValue::Rotator(_) => self.engine_struct("Rotator")?,
            TagValue::Quat(_) => self.engine_struct("Quat")?,
            TagValue::Transform(_) => self.engine_struct("Transform")?,
            TagValue::Structs(_) => self.text(STRUCT_TYPE)?,
            TagValue::Opaque { type_header, .. } => self.put(type_header),
            TagValue::Str(_) | TagValue::Int(_) | TagValue::Float(_) => {}
        }
        Ok(())
    }

    /// Appends the value of a struct field. That of a bool is in front of it.
    fn tag_value(&mut self, value: &TagValue) -> Result<(), Problem> {
        match value {
            TagValue::Bool(_) => {}
            TagValue::Str(value) => self.string(value)?,
            TagValue::Int(value) => self.put(value.to_le_bytes()),
            TagValue::Float(value) => self.put(value.to_le_bytes()),
            TagValue::Point(axes) => self.numbers(axes),
            TagValue::Vector(axes) => self.numbers(axes),
            TagValue::Rotator(angles) => self.numbers(angles),
            TagValue::Quat(axes) => self.numbers(axes),
            TagValue::Transform(tags) => self.tags(tags)?,
            TagValue::Structs(array) => self.struct_array(array)?,
            TagValue::Opaque { body, .. } => self.put(body),
        }
        Ok(())
    }
}
