//! Writes ZIP files.

use std::io::Write;

use flate2::write::DeflateEncoder;
use flate2::{Compression, Crc};

/// What comes before a file.
const FILE: u32 = 0x0403_4b50;

/// What comes before an entry of the list at the end.
const ENTRY: u32 = 0x0201_4b50;

/// What comes before the end of the list.
const END: u32 = 0x0605_4b50;

/// The version of the format that somebody needs to read it.
const VERSION: u16 = 20;

/// Says that names are in UTF-8.
const UNICODE: u16 = 1 << 11;

/// Says that files are compressed.
const DEFLATE: u16 = 8;

/// The first of January 1980 at midnight, because nobody asks for the time.
const DATE: u32 = 0x0021_0000;

/// Writes files with their paths, which have a `/` between two folders.
pub fn write(files: &[(String, Vec<u8>)]) -> Vec<u8> {
    let mut all = Vec::new();
    let mut list = Vec::new();
    for (path, content) in files {
        let start = all.len() as u32;
        let packed = deflate(content);
        let about = about(path, content, &packed);
        all.extend(FILE.to_le_bytes());
        all.extend(&about);
        all.extend(path.as_bytes());
        all.extend(packed);
        list.extend(ENTRY.to_le_bytes());
        list.extend(VERSION.to_le_bytes());
        list.extend(about);
        list.extend([0; 10]);
        list.extend(start.to_le_bytes());
        list.extend(path.as_bytes());
    }
    let count = (files.len() as u16).to_le_bytes();
    let (start, size) = (all.len() as u32, list.len() as u32);
    all.extend(list);
    all.extend(END.to_le_bytes());
    all.extend([0; 4]);
    all.extend([count, count].concat());
    all.extend(size.to_le_bytes());
    all.extend(start.to_le_bytes());
    all.extend([0; 2]);
    all
}

/// Writes what is known about a file, which is the same in front of it and in the list.
fn about(path: &str, content: &[u8], packed: &[u8]) -> Vec<u8> {
    let mut sum = Crc::new();
    sum.update(content);
    let words = [VERSION, UNICODE, DEFLATE].map(u16::to_le_bytes).concat();
    let sizes = [DATE, sum.sum(), packed.len() as u32, content.len() as u32];
    let lengths = [path.len() as u16, 0].map(u16::to_le_bytes).concat();
    [words, sizes.map(u32::to_le_bytes).concat(), lengths].concat()
}

/// Compresses the content of a file.
fn deflate(content: &[u8]) -> Vec<u8> {
    let mut encoder = DeflateEncoder::new(Vec::new(), Compression::default());
    let written = encoder.write_all(content);
    written
        .and_then(|()| encoder.finish())
        .expect("memory takes everything")
}
