//! The archive of a game (`.pak`) in the format 11 of the engine (docs/porting-followup.md, C-110).
//!
//! At its end is a foot that says where the index is. The index has a list of folders and their files, and a few bytes for each file that say
//! where it begins. There, a head comes first with the same facts in full, and then the content.

use super::ARCHIVE;
use super::bytes::Bytes;
use super::pieces::Pieces;
use flate2::bufread::ZlibDecoder;
use std::collections::HashMap;
use std::io::Read;

/// The length of the foot: the number of a key, a flag, two numbers, the place, the size and the hash of the index, and the names of five ways
/// to compress.
const FOOT: u64 = 16 + 1 + 4 + 4 + 8 + 8 + HASH as u64 + 5 * WAY as u64;

/// The number in the foot of each archive.
const MARK: u32 = 0x5A6F_12E1;

/// The only format that is known.
const FORMAT: u32 = 11;

/// The length of a hash.
const HASH: usize = 20;

/// The length of the name of a way to compress.
const WAY: usize = 32;

/// The way to compress that is known.
const ZLIB: &str = "Zlib";

/// The length of the first part of the head of a file: its place, both sizes, the way in which it is compressed, and its hash.
const HEAD: u64 = 8 + 8 + 8 + 4 + HASH as u64;

/// The length of the last part of this head: its flags and the length of its blocks. The list of the blocks is between both parts if it is
/// compressed.
const TAIL: u64 = 1 + 4;

/// The part of the first number of a file in the index that says how long its blocks are. If all bits are set, a number of its own does.
const BLOCK: u32 = 0x3F;

/// The bit of this number that says whether the file is encrypted.
const SECRET: u32 = 1 << 22;

/// The bit of this number that says whether its place has four bytes and not eight.
const NEAR: u32 = 1 << 31;

/// An archive whose index has been read.
#[derive(Debug)]
pub struct Archive {
    /// The archive itself.
    file: Box<dyn Pieces>,
    /// The part of it that was read last, with everything around that was read with it.
    window: Window,
    /// Its length.
    length: u64,
    /// The names of the ways to compress, of which the first one has the number 1.
    ways: Vec<String>,
    /// For each file, by its path in small letters, where its facts are in the next list.
    files: HashMap<String, i32>,
    /// The facts about all files.
    facts: Vec<u8>,
}

/// A part of an archive.
#[derive(Debug, Default)]
struct Window {
    /// Where it begins.
    start: u64,
    /// What is in it.
    bytes: Vec<u8>,
}

/// What the head of a file says.
#[derive(Debug, PartialEq)]
struct Head {
    /// How many bytes it has.
    size: u64,
    /// The number of the way in which it is compressed, or 0.
    way: usize,
    /// Where each of its blocks begins and ends, seen from its head.
    blocks: Vec<[u64; 2]>,
}

impl Window {
    /// Returns the bytes from one place to another, if it has all of them.
    fn part(&self, place: u64, end: u64) -> Option<&[u8]> {
        let [from, to] = [place, end].map(|place| {
            place
                .checked_sub(self.start)
                .and_then(|place| usize::try_from(place).ok())
        });
        self.bytes.get(from?..to?)
    }
}

impl Archive {
    /// Reads the index of an archive.
    pub fn open(file: impl Pieces + 'static) -> Result<Self, String> {
        let length = file.length();
        let start = length
            .checked_sub(FOOT)
            .ok_or("it is too short for an archive")?;
        let mut archive = Self {
            file: Box::new(file),
            window: Window::default(),
            length,
            ways: Vec::new(),
            files: HashMap::new(),
            facts: Vec::new(),
        };
        let foot = archive.part(start, FOOT)?;
        let [place, size] = archive.read_foot(&mut Bytes::new(&foot))?;
        let index = archive.part(place, size)?;
        archive.read_index(&mut Bytes::new(&index))?;
        Ok(archive)
    }

    /// Reads the foot, and returns where the index is and how long it is.
    fn read_foot(&mut self, foot: &mut Bytes) -> Result<[u64; 2], String> {
        foot.take(16)?;
        let is_secret = foot.byte()? != 0;
        if foot.number()? != MARK {
            return Err("it is no archive that AimPort knows".to_owned());
        }
        let format = foot.number()?;
        if format != FORMAT {
            return Err(format!(
                "the archive has the format {format}, and AimPort only knows {FORMAT}"
            ));
        }
        if is_secret {
            return Err("the index of the archive is encrypted".to_owned());
        }
        let index = [foot.long()?, foot.long()?];
        foot.take(HASH)?;
        while foot.left() > 0 {
            let name = foot.take(WAY)?.split(|letter| *letter == 0).next();
            self.ways
                .push(String::from_utf8_lossy(name.unwrap_or_default()).into_owned());
        }
        Ok(index)
    }

    /// Reads the index: where all files begin, how many there are, and where the list of the folders is.
    fn read_index(&mut self, index: &mut Bytes) -> Result<(), String> {
        let start = index.text()?;
        let start = start.trim_start_matches("../").to_lowercase();
        let count = index.number()? as usize;
        index.long()?;
        if index.flag()? {
            index.take(8 + 8 + HASH)?;
        }
        if !index.flag()? {
            return Err("the archive has no list of its folders".to_owned());
        }
        let [place, size] = [index.long()?, index.long()?];
        index.take(HASH)?;
        let facts = index.count()?;
        self.facts = index.take(facts)?.to_vec();
        let folders = self.part(place, size)?;
        self.read_folders(&start, &mut Bytes::new(&folders))?;
        if self.files.len() != count {
            return Err(format!(
                "the archive has {count} files, but names {}",
                self.files.len()
            ));
        }
        Ok(())
    }

    /// Reads the list of the folders with the names of all files.
    fn read_folders(&mut self, start: &str, folders: &mut Bytes) -> Result<(), String> {
        for _ in 0..folders.count()? {
            let folder = folders.text()?.to_lowercase();
            let folder = folder.trim_start_matches('/');
            for _ in 0..folders.count()? {
                let name = folders.text()?.to_lowercase();
                self.files
                    .insert(format!("{start}{folder}{name}"), folders.signed()?);
            }
        }
        Ok(())
    }

    /// Reads a part of the archive.
    fn part(&mut self, place: u64, size: u64) -> Result<Vec<u8>, String> {
        let end = place.checked_add(size).filter(|end| *end <= self.length);
        let end = end.ok_or("it names a part of the archive that is not there")?;
        if self.window.part(place, end).is_none() {
            self.look(place, size)?;
        }
        let part = self.window.part(place, end);
        part.map(<[u8]>::to_vec)
            .ok_or_else(|| "it names a part that is longer than the memory".to_owned())
    }

    /// Reads a part of the archive and what comes after it, up to the usual number of bytes.
    fn look(&mut self, place: u64, size: u64) -> Result<(), String> {
        let size = size.max(ARCHIVE.window as u64).min(self.length - place);
        let mut bytes = std::mem::take(&mut self.window).bytes;
        bytes.resize(
            usize::try_from(size).map_err(|_| "it names a part that is longer than the memory")?,
            0,
        );
        self.file.read(place, &mut bytes)?;
        self.window = Window {
            start: place,
            bytes,
        };
        Ok(())
    }

    /// Tells whether there is a file with a path. The engine does not care about capital letters.
    pub fn has(&self, path: &str) -> bool {
        self.files.contains_key(&path.to_lowercase())
    }

    /// Reads the file with a path.
    pub fn read(&mut self, path: &str) -> Result<Vec<u8>, String> {
        let facts = self.files.get(&path.to_lowercase()).copied();
        let facts = facts.ok_or_else(|| format!("{path} is not in the archive"))?;
        self.content(facts)
            .map_err(|reason| format!("{path}: {reason}"))
    }

    /// Reads the file with facts at a place in their list.
    fn content(&mut self, facts: i32) -> Result<Vec<u8>, String> {
        let facts = usize::try_from(facts)
            .map_err(|_| "the archive describes it in a way that AimPort does not know")?;
        let place = place(&mut Bytes::at(&self.facts, facts)?)?;
        let head = self.head(place)?;
        if head.way == 0 {
            return self.part(place.saturating_add(HEAD + TAIL), head.size);
        }
        let way = self.ways.get(head.way - 1).map_or("", String::as_str);
        if way != ZLIB {
            return Err(format!(
                "it is compressed with \"{way}\", which AimPort cannot read"
            ));
        }
        self.unpack(place, &head)
    }

    /// Reads the head of the file at a place.
    fn head(&mut self, place: u64) -> Result<Head, String> {
        let known = self.part(place, HEAD)?;
        let mut known = Bytes::new(&known);
        known.long()?;
        let [packed, size] = [known.long()?, known.long()?];
        let way = known.number()? as usize;
        if way == 0 && packed != size {
            return Err("its head has two different sizes".to_owned());
        }
        let blocks = if way == 0 {
            Vec::new()
        } else {
            self.blocks(place.saturating_add(HEAD), packed)?
        };
        Ok(Head { size, way, blocks })
    }

    /// Reads where the blocks of a file with a number of bytes begin and end. Their list begins at a place.
    fn blocks(&mut self, place: u64, packed: u64) -> Result<Vec<[u64; 2]>, String> {
        let count = self.part(place, 4)?;
        let count = u64::from(Bytes::new(&count).number()?);
        if count > packed {
            return Err("it has more blocks than bytes".to_owned());
        }
        let all = self.part(place.saturating_add(4), count * 16)?;
        let mut all = Bytes::new(&all);
        (0..count).map(|_| Ok([all.long()?, all.long()?])).collect()
    }

    /// Reads a file that begins at a place and is compressed with zlib in blocks.
    fn unpack(&mut self, place: u64, head: &Head) -> Result<Vec<u8>, String> {
        let mut content = Vec::new();
        for [start, end] in &head.blocks {
            let size = end
                .checked_sub(*start)
                .ok_or("one of its blocks ends before it begins")?;
            let block = self.part(place.saturating_add(*start), size)?;
            let room = head.size - content.len() as u64;
            let mut block = ZlibDecoder::new(block.as_slice()).take(room);
            block
                .read_to_end(&mut content)
                .map_err(|error| error.to_string())?;
        }
        let is_whole = content.len() as u64 == head.size;
        is_whole
            .then_some(content)
            .ok_or_else(|| "its blocks have another size than it says".to_owned())
    }
}

/// Returns where a file begins by its facts, unless it is encrypted.
fn place(facts: &mut Bytes) -> Result<u64, String> {
    let first = facts.number()?;
    if first & SECRET != 0 {
        return Err("it is encrypted".to_owned());
    }
    if first & BLOCK == BLOCK {
        facts.number()?;
    }
    if first & NEAR != 0 {
        facts.number().map(u64::from)
    } else {
        facts.long()
    }
}
