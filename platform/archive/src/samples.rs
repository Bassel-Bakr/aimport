//! Files of the engine that tests make up. Nothing in them is from a game.

use super::ARCHIVE;
use super::pieces::Pieces;
use flate2::Compression;
use flate2::write::ZlibEncoder;
use std::collections::BTreeMap;
use std::io::Write;

/// An archive in memory.
#[derive(Debug)]
pub struct Memory(pub Vec<u8>);

impl Pieces for Memory {
    /// Returns how many bytes it has.
    fn length(&self) -> u64 {
        self.0.len() as u64
    }

    /// Copies a piece of it.
    fn read(&mut self, place: u64, piece: &mut [u8]) -> Result<(), String> {
        let start = usize::try_from(place).map_err(|error| error.to_string())?;
        let own = self
            .0
            .get(start..start + piece.len())
            .ok_or("the reader asked for bytes that are not there")?;
        piece.copy_from_slice(own);
        Ok(())
    }
}

/// A file with objects that a test puts together.
#[derive(Default)]
pub struct Draft {
    /// Its names.
    names: Vec<String>,
    /// The names of the objects of other files, each with the number of its owner.
    foreign: Vec<(String, i32)>,
    /// Its own objects: their names, the numbers of their classes, and their content.
    own: Vec<(String, i32, Vec<u8>)>,
}

/// Writes a text with its length and the 0 at its end.
pub fn text(text: &str) -> Vec<u8> {
    let length = text.len() as u32 + 1;
    [&length.to_le_bytes(), text.as_bytes(), &[0]].concat()
}

/// Writes whole numbers.
pub fn numbers<const COUNT: usize>(numbers: [i32; COUNT]) -> Vec<u8> {
    numbers
        .iter()
        .flat_map(|number| number.to_le_bytes())
        .collect()
}

/// Writes numbers with a point.
pub fn floats<const COUNT: usize>(floats: [f32; COUNT]) -> Vec<u8> {
    floats
        .iter()
        .flat_map(|float| float.to_le_bytes())
        .collect()
}

impl Draft {
    /// Writes a name.
    pub fn name(&mut self, name: &str) -> Vec<u8> {
        let known = self.names.iter().position(|known| known == name);
        let index = known.unwrap_or_else(|| {
            self.names.push(name.to_owned());
            self.names.len() - 1
        });
        numbers([index as i32, 0])
    }

    /// Adds an object of another file, and returns its number.
    pub fn foreign(&mut self, name: &str, owner: i32) -> i32 {
        self.name(name);
        self.foreign.push((name.to_owned(), owner));
        -(self.foreign.len() as i32)
    }

    /// Adds an object of a class with its settings and what follows after them, and returns its number.
    pub fn own(&mut self, name: &str, class: i32, settings: &[Vec<u8>], rest: &[u8]) -> i32 {
        self.name(name);
        let content = [settings.concat(), self.name("None"), rest.to_vec()].concat();
        self.own.push((name.to_owned(), class, content));
        self.own.len() as i32
    }

    /// Writes a setting. Some types have a name of what is in them.
    pub fn setting(
        &mut self,
        name: &str,
        kind: &str,
        inner: Option<&str>,
        content: &[u8],
    ) -> Vec<u8> {
        let head = [
            self.name(name),
            self.name(kind),
            numbers([content.len() as i32, 0]),
        ]
        .concat();
        let mut inner = inner.map(|inner| self.name(inner)).unwrap_or_default();
        if kind == "StructProperty" {
            inner.extend([0; 16]);
        }
        [&head, &inner, &[0][..], content].concat()
    }

    /// Writes a setting with settings inside.
    pub fn inside(&mut self, name: &str, settings: &[Vec<u8>]) -> Vec<u8> {
        let content = [settings.concat(), self.name("None")].concat();
        self.setting(name, "StructProperty", Some("Made"), &content)
    }

    /// Writes a setting with a list of parts, each with its settings.
    pub fn parts(&mut self, name: &str, parts: &[Vec<Vec<u8>>]) -> Vec<u8> {
        let end = self.name("None");
        let parts: Vec<_> = parts
            .iter()
            .map(|part| [part.concat(), end.clone()].concat())
            .collect();
        let tag = self.setting(name, "StructProperty", Some("Made"), &[]);
        let content = [numbers([parts.len() as i32]), tag, parts.concat()].concat();
        self.setting(name, "ArrayProperty", Some("StructProperty"), &content)
    }

    /// Writes both parts of the file.
    pub fn files(mut self) -> [Vec<u8>; 2] {
        let foreign: Vec<_> = self.foreign.clone();
        let foreign = foreign.iter().map(|(name, owner)| {
            let name = self.name(name);
            [vec![0; 16], numbers([*owner]), name].concat()
        });
        let foreign = foreign.collect::<Vec<_>>().concat();
        let names = self
            .names
            .iter()
            .map(|name| [text(name), vec![0; 4]].concat());
        let names = names.collect::<Vec<_>>().concat();
        let head = |length: usize| {
            let places = [
                length,
                length + names.len(),
                length + names.len() + foreign.len(),
            ];
            let [names, foreign, own] = places.map(|place| place as i32);
            let counts =
                [self.names.len(), self.own.len(), self.foreign.len()].map(|count| count as i32);
            let start = numbers([0x9E2A_83C1_u32 as i32, -7, 0, 0, 0, 0, 0]);
            let lists = numbers([counts[0], names, 0, 0, counts[1], own, counts[2], foreign]);
            [start, text("None"), numbers([i32::MIN]), lists].concat()
        };
        let length = head(0).len();
        let mut start = length + names.len() + foreign.len() + 104 * self.own.len();
        let mut own = Vec::new();
        for (name, class, content) in &self.own {
            let index = self
                .names
                .iter()
                .position(|known| known == name)
                .unwrap_or_default();
            let size = (content.len() as u64).to_le_bytes();
            let place = (start as u64).to_le_bytes();
            let entry = [
                numbers([*class, 0, 0, 0, index as i32, 0, 0]),
                [size, place].concat(),
            ]
            .concat();
            own.extend([entry, vec![0; 60]].concat());
            start += content.len();
        }
        let content: Vec<_> = self
            .own
            .iter()
            .map(|(_, _, content)| content.as_slice())
            .collect();
        [
            [head(length), names, foreign, own].concat(),
            content.concat(),
        ]
    }
}

/// Puts files into an archive, by their paths as the game knows them. They can be compressed in blocks of 100 bytes.
pub fn archive(files: Vec<(&str, [Vec<u8>; 2])>, is_packed: bool) -> Vec<u8> {
    let mut archive = Vec::new();
    let mut facts = Vec::new();
    let mut folders = BTreeMap::<String, Vec<u8>>::new();
    let mut counts = BTreeMap::<String, i32>::new();
    let mut count = 0;
    for (path, parts) in files {
        let path = path.replace("/Game/", &ARCHIVE.content[0]);
        let (folder, name) = path.rsplit_once('/').expect("the path has a folder");
        for (content, ending) in parts.iter().zip([".uasset", ".uexp"]) {
            let entry = [
                text(&format!("{name}{ending}")),
                numbers([facts.len() as i32]),
            ]
            .concat();
            folders
                .entry(format!("{folder}/"))
                .or_default()
                .extend(entry);
            *counts.entry(format!("{folder}/")).or_default() += 1;
            count += 1;
            facts.extend(numbers([
                i32::MIN | i32::from(is_packed) << 23,
                archive.len() as i32,
            ]));
            archive.extend(if is_packed {
                packed(content)
            } else {
                plain(content)
            });
        }
    }
    let listed = folders
        .iter()
        .map(|(folder, files)| [text(folder), numbers([counts[folder]]), files.clone()].concat());
    let listed = [
        numbers([folders.len() as i32]),
        listed.collect::<Vec<_>>().concat(),
    ]
    .concat();
    let place = long(archive.len());
    let size = long(listed.len());
    archive.extend(listed);
    let start = [
        text("../../../"),
        numbers([count, 0, 0, 0, 1]),
        place,
        size,
        vec![0; 20],
    ]
    .concat();
    let index = [start, numbers([facts.len() as i32]), facts, numbers([0])].concat();
    let foot = [
        vec![0; 17],
        numbers([0x5A6F_12E1, 11]),
        long(archive.len()),
        long(index.len()),
        vec![0; 20],
    ]
    .concat();
    let mut ways = [0; 160];
    ways[..4].copy_from_slice(b"Zlib");
    [archive, index, foot, ways.to_vec()].concat()
}

/// Writes a number with eight bytes.
fn long(number: usize) -> Vec<u8> {
    (number as u64).to_le_bytes().to_vec()
}

/// Writes a file into an archive as it is.
fn plain(content: &[u8]) -> Vec<u8> {
    let size = long(content.len());
    [&long(0)[..], &size, &size, &[0; 4 + 20 + 5], content].concat()
}

/// Writes a file into an archive in blocks that are compressed.
fn packed(content: &[u8]) -> Vec<u8> {
    let blocks: Vec<_> = content
        .chunks(100)
        .map(|block| {
            let mut encoder = ZlibEncoder::new(Vec::new(), Compression::default());
            encoder.write_all(block).expect("memory takes everything");
            encoder.finish().expect("memory takes everything")
        })
        .collect();
    let mut end = 8 + 8 + 8 + 4 + 20 + 4 + 16 * blocks.len() + 5;
    let mut places = Vec::new();
    for block in &blocks {
        places.extend([long(end), long(end + block.len())].concat());
        end += block.len();
    }
    let blocks_size = long(blocks.iter().map(Vec::len).sum());
    let head = [
        long(0),
        blocks_size,
        long(content.len()),
        numbers([1]),
        vec![0; 20],
    ]
    .concat();
    [
        head,
        numbers([blocks.len() as i32]),
        places,
        vec![0; 5],
        blocks.concat(),
    ]
    .concat()
}
