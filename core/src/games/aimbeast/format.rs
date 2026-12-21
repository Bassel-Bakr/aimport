//! Codec of Aimbeast save files: scenarios (docs/aimbeast-scen-format.md), bots,
//! characters, weapons and maps (docs/aimbeast-sgo-format.md).
//!
//! A file is a [`Container`] of compressed chunks around one payload, and the
//! payload is a [`SaveObject`]. Sizes, counts and offsets are checked on reading
//! and recomputed on writing; everything else is kept as stored, so decoding
//! and encoding a payload gives back the same bytes.

use std::cell::RefCell;
use std::fmt;
use std::io::{self, Read};
use std::num::NonZeroUsize;

use flate2::bufread::ZlibDecoder;
use flate2::{Compress, Compression, FlushCompress, Status};

use super::schema::{Class, Kind, SCENARIO};
use crate::problem::{Location, Problem};

/// First eight bytes of every container record, read as a little-endian number.
const MAGIC: u64 = 0x9E2A_83C1;

/// Name that ends a list of tags.
const END_OF_TAGS: &str = "None";

/// Type name of a struct tag, and of the elements of a struct array.
const STRUCT_TYPE: &str = "StructProperty";

/// Identifier of the structs that belong to the engine.
const NO_GUID: [u8; 16] = [0; 16];

/// Structs that the engine stores as bare numbers instead of fields. No known
/// file has a list of them that is not empty.
const BARE_STRUCTS: [&str; 3] = ["Vector", "Rotator", "Quat"];

/// The only one of these structs that this codec has lists of. They stand for
/// points.
const POINT: &str = "Vector2D";

/// Most structs that may be nested in each other. Known files nest two.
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
    /// Fields of each struct. A point has none, so it is one [`Tag::point`].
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
    /// Builds a point in a list of them, which has no name.
    pub fn point(axes: [f32; 2]) -> Self {
        Self {
            name: FString::from(""),
            array_index: 0,
            value: TagValue::Point(axes),
        }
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
            Some(Kind::Structs) => self.struct_array(MAX_DEPTH).map(Value::Structs),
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
        let struct_offset = self.offset;
        let struct_name = self.string()?;
        if count > 0 && BARE_STRUCTS.contains(&struct_name.known_name()) {
            let message = format!("lists of {struct_name} structs are not supported");
            return Err(self.problem_at(struct_offset, message));
        }
        let guid = self.array()?;
        self.no_property_guid()?;
        let mut body = self.region(size)?;
        let are_points = struct_name.known_name() == POINT;
        let elements = (0..count)
            .map(|_| match are_points {
                true => Ok(vec![Tag::point(body.numbers()?)]),
                false => body.tags(depth),
            })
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
        if array.struct_name.known_name() == POINT {
            let mut points = elements.flatten();
            points.try_for_each(|point| self.tag_value(&point.value))?;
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
            TagValue::Quat(axes) => self.numbers(axes),
            TagValue::Transform(tags) => self.tags(tags)?,
            TagValue::Structs(array) => self.struct_array(array)?,
            TagValue::Opaque { body, .. } => self.put(body),
        }
        Ok(())
    }
}

/// Tests for the codec of save files.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::games::aimbeast::schema::{CLASSES, MAP, MOVEMENT, WEAPON};

    /// Builds a property.
    fn record(name: &'static str, value: Value) -> Record {
        Record {
            name: name.into(),
            value,
        }
    }

    /// Builds a struct field.
    fn tag(name: &'static str, value: TagValue) -> Tag {
        Tag {
            name: name.into(),
            array_index: 0,
            value,
        }
    }

    /// Builds a struct array.
    fn structs(name: &'static str, elements: Vec<Vec<Tag>>) -> StructArray {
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

    /// Builds a transform that only moves.
    fn transform(translation: [f32; 3]) -> TagValue {
        TagValue::Transform(vec![
            tag("Rotation", TagValue::Quat([0.0, 0.0, 0.0, 1.0])),
            tag("Translation", TagValue::Vector(translation)),
            tag("Scale3D", TagValue::Vector([1.0; 3])),
        ])
    }

    /// Builds a save object of a class.
    fn object(class: &Class, records: Vec<Record>) -> SaveObject {
        let mut object = scenario(records);
        object.header.class_path = class.path.into();
        object
    }

    /// Builds a scenario from its properties.
    fn scenario(records: Vec<Record>) -> SaveObject {
        SaveObject {
            header: SaveHeader::default(),
            records,
        }
    }

    /// Builds a scenario with every kind of property and struct field.
    fn sample() -> SaveObject {
        let opaque = TagValue::Opaque {
            type_name: STRUCT_TYPE.into(),
            type_header: b"\x05\0\0\0Axis\0fedcba9876543210".to_vec(),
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
        let choice = TagValue::Opaque {
            type_name: "ByteProperty".into(),
            type_header: b"\x06\0\0\0EEase\0".to_vec(),
            body: b"\x04\0\0\0Out\0".to_vec(),
        };
        let triggered = structs(
            "EventsTriggered_28",
            vec![
                vec![tag("Weapon_15", TagValue::Str("PISTOL".into()))],
                vec![
                    tag("Rotation", opaque),
                    tag("Texts", texts),
                    tag("Id", name),
                    tag("Ease", choice),
                    tag("IsOn?", TagValue::Bool(true)),
                    tag("IsOff?", TagValue::Bool(false)),
                    tag("Transform_2", transform([1.0, -2.0, 0.5])),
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
    fn encode(scenario: &SaveObject) -> Vec<u8> {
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
        let problem = SaveObject::decode(payload, &SCENARIO).expect_err("the payload is invalid");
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
        assert_eq!(SaveObject::decode(&payload, &SCENARIO), Ok(scenario));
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
            assert_eq!(
                SaveObject::decode(&encode(&scenario), &SCENARIO),
                Ok(scenario)
            );
        }
        assert_eq!(FString::Narrow(b"caf\xe9\0".to_vec()).to_string(), "café");
        assert_eq!(FString::from("Zażółć").to_string(), "Zażółć");
    }

    /// Text of the program is equal to the same text from a file, and to nothing else.
    #[test]
    fn known_text_is_like_stored_text() {
        for text in ["", "Map", "Zażółć"] {
            let [known, stored] = [FString::from(text), FString::new(text)];
            assert_eq!(known, stored);
            assert_eq!(stored, known);
            assert_eq!(known.to_string(), text);
            assert_eq!(known.known_name(), stored.known_name());
        }
        let known = FString::from("Map");
        assert_eq!(known, FString::Known("Map"));
        for other in [
            FString::Known("map"),
            FString::Narrow(b"Map".to_vec()),
            FString::Narrow(b"Maps\0".to_vec()),
            FString::Wide(vec![0x4d, 0x61, 0x70, 0]),
        ] {
            assert_ne!(known, other);
            assert_ne!(other, known);
        }
    }

    /// A payload cut anywhere is a problem.
    #[test]
    fn truncated_payload_is_a_problem() {
        let payload = encode(&sample());
        for end in 0..payload.len() {
            assert!(
                SaveObject::decode(&payload[..end], &SCENARIO).is_err(),
                "cut at {end}"
            );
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
                if let Ok(scenario) = SaveObject::decode(&changed, &SCENARIO) {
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
        assert_problem(&class, 50, "is not the class of .scen files");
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
        let (text, start) = patch(&payload, b"\x05\0\0\0Axis\0", b"\xff\xff\0\0Axis\0");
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
        assert_eq!(
            SaveObject::decode(&encode(&allowed), &SCENARIO),
            Ok(allowed)
        );
        let problem = SaveObject::decode(&encode(&deep(MAX_DEPTH + 1)), &SCENARIO)
            .expect_err("it is too deep");
        assert!(problem.message.contains("too many nested"), "{problem}");
    }

    /// Transforms may hold other structs, so they count as a level.
    #[test]
    fn deep_transforms_are_a_problem() {
        let deep = |depth| {
            let inner = (1..depth).fold(Vec::new(), |inner, _| {
                vec![tag("Inner", TagValue::Transform(inner))]
            });
            let events = structs("Events", vec![inner]);
            scenario(vec![record("Events", Value::Structs(events))])
        };
        let decode = |object: &SaveObject| SaveObject::decode(&encode(object), &SCENARIO);
        let allowed = deep(MAX_DEPTH);
        assert_eq!(decode(&allowed), Ok(allowed));
        assert!(decode(&deep(MAX_DEPTH + 1)).is_err());
    }

    /// Structs of maps have the layout in the spec, and their sizes.
    #[test]
    fn map_structs_match_the_spec() {
        let TagValue::Transform(fields) = transform([0.0; 3]) else {
            panic!("it is a transform");
        };
        let mut writer = Writer::default();
        writer.tags(&fields).expect("the transform is small");
        assert_eq!(writer.0.len(), 253);
        let rotation = [
            b"\x09\0\0\0Rotation\0\x0f\0\0\0StructProperty\0\x10\0\0\0\0\0\0\0".as_slice(),
            b"\x05\0\0\0Quat\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0",
            b"\0\0\0\0\0\0\0\0\0\0\0\0\0\0\x80\x3f",
        ];
        assert!(writer.0.starts_with(&rotation.concat()));
        let mut writer = Writer::default();
        let flag = tag("On?", TagValue::Bool(true));
        writer.tag(&flag).expect("the flag is small");
        let expected = b"\x04\0\0\0On?\0\x0d\0\0\0BoolProperty\0\0\0\0\0\0\0\0\0\x01\0";
        assert_eq!(writer.0, expected);
    }

    /// The class decides the type of a property, and only its own files can be
    /// read.
    #[test]
    fn classes_have_their_own_properties() {
        let transforms = StructArray {
            struct_name: "Transform".into(),
            guid: NO_GUID,
            ..structs("ObjectsTransform", Vec::new())
        };
        let map = object(
            &MAP,
            vec![
                record("Objects", Value::Strs(vec!["/Game/A.A_C".into()])),
                record("ObjectsTransform", Value::Structs(transforms)),
                record("AISpawnPointsGroups", Value::Ints(vec![1])),
                record("TimeLimit", Value::Raw(vec![0; 4])),
                record("GameVersion", Value::Float(1.8)),
            ],
        );
        let payload = encode(&map);
        assert_eq!(SaveObject::decode(&payload, &MAP), Ok(map));
        for class in CLASSES.iter().filter(|class| class.extension != "map") {
            let problem = SaveObject::decode(&payload, class).expect_err("it is a map");
            assert_eq!(problem.location, Location::PayloadOffset(50));
        }
    }

    /// A number is stored in the same way if its name has spaces. No known file has such a number,
    /// but the game reads some.
    #[test]
    fn names_may_have_spaces() {
        let names = ["CrouchHeightMultiplier", "FB Swap Pause Time Max"];
        let [plain, spaced] = names.map(|name| {
            let file = object(&MOVEMENT, vec![record(name, Value::Float(0.5))]);
            let payload = encode(&file);
            assert_eq!(SaveObject::decode(&payload, &MOVEMENT), Ok(file));
            payload
        });
        let start = plain.windows(22).position(|it| it == names[0].as_bytes());
        let start = start.expect("the name is in the file");
        let renamed = [&plain[..start], names[1].as_bytes(), &plain[start + 22..]].concat();
        assert_eq!(spaced, renamed);
    }

    /// A list of points has two numbers for each, and nothing else after its header.
    #[test]
    fn points_have_no_fields() {
        let points = |points: &[[f32; 2]]| {
            let points = StructArray {
                struct_name: "Vector2D".into(),
                guid: NO_GUID,
                ..structs(
                    "RecoilPattern",
                    points.iter().map(|it| vec![Tag::point(*it)]).collect(),
                )
            };
            object(
                &WEAPON,
                vec![record("RecoilPattern", Value::Structs(points))],
            )
        };
        let [empty, filled] = [&[][..], &[[0.0, 1.5], [-2.0, 3.0]]].map(points);
        let payloads = [&empty, &filled].map(encode);
        assert_eq!(payloads[1].len(), payloads[0].len() + 16);
        let numbers: Vec<_> = [0.0_f32, 1.5, -2.0, 3.0]
            .into_iter()
            .flat_map(f32::to_le_bytes)
            .collect();
        let has_numbers = payloads[1].windows(16).any(|bytes| bytes == numbers);
        assert!(has_numbers);
        for (payload, file) in payloads.iter().zip([empty, filled]) {
            assert_eq!(SaveObject::decode(payload, &WEAPON), Ok(file));
        }
        for end in 0..payloads[1].len() {
            assert!(SaveObject::decode(&payloads[1][..end], &WEAPON).is_err());
        }
    }

    /// Other structs without fields can only be in empty lists.
    #[test]
    fn bare_structs_are_a_problem() {
        let pattern = |elements| StructArray {
            struct_name: "Vector".into(),
            ..structs("RecoilPattern", elements)
        };
        let weapon = |elements| {
            let pattern = Value::Structs(pattern(elements));
            object(&WEAPON, vec![record("RecoilPattern", pattern)])
        };
        let empty = weapon(Vec::new());
        assert_eq!(SaveObject::decode(&encode(&empty), &WEAPON), Ok(empty));
        let payload = encode(&weapon(vec![Vec::new()]));
        let problem = SaveObject::decode(&payload, &WEAPON).expect_err("it has a struct");
        let message = "lists of Vector structs are not supported";
        assert_eq!(problem.message, message);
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
        deflate(b"0123456789", &mut stream).expect("bytes can be compressed");
        assert_eq!(inflate(&stream, 10), Ok(b"0123456789".to_vec()));
        assert!(inflate(&stream, 9).is_err());
        assert!(inflate(&stream, 11).is_err());
        assert!(inflate(&[stream.as_slice(), b"x"].concat(), 10).is_err());
        for end in 0..stream.len() {
            assert!(inflate(&stream[..end], 10).is_err(), "cut at {end}");
        }
    }
}
