//! What the library of shapes has prepared of the bodies of a mesh, as it writes and reads that itself (docs/porting-followup.md, C-113): convex
//! bodies (0x18009d810, 0x18009ddd0 and 0x18009c910 in the `PhysX3Common_x64.dll` of KovaaKs), and triangles with their tree (0x1800192a0 and
//! 0x18010ccc0).

use super::bytes::Bytes;
use super::numbers::ARCHIVE;
use geometry::space::Point;
use kovaaks::prepared::{Flat, Hull, Net};
use std::array;

/// What every body begins with. The number after it says that its bytes go from the lowest to the highest.
const START: [u8; 4] = *b"NXS\x01";

/// What a part of a convex body begins with.
const PART: [u8; 4] = *b"ICE\x01";

/// The formats of a convex body, of its corners and sides, and of triangles that are known.
const FORMATS: [u32; 3] = [13, 8, 14];

/// The bit of the number of edges that says whether the corners of each edge are listed too.
const EDGES: u32 = 0x8000;

/// The kind of tree that is known.
const TREE: u32 = 0;

/// The flag of triangles of which each one has a material.
const MATERIALS: u32 = 1;

/// The flag of triangles that are in another order than in the mesh, with a list of their places there.
const ORDER: u32 = 2;

/// The flag of triangles whose corners have numbers of one byte.
const BYTE: u32 = 4;

/// The flag of those whose corners have numbers of two bytes.
const SHORT: u32 = 8;

/// The flag of triangles with a list of their neighbours.
const NEIGHBOURS: u32 = 16;

/// The flag of triangles with a copy for a graphics card.
const COPY: u32 = 32;

/// The bits of a triangle that say which of its edges stick out.
const SHARP: [u8; 3] = [8, 16, 32];

/// How many bytes a page of the tree has.
const PAGE: usize = 0x70;

/// A page of the tree: which of its four places lead to something, and what that is.
type Page = [Option<u32>; 4];

/// Reads the head of something, and returns its format.
fn head(bytes: &mut Bytes, start: [u8; 4], name: &[u8; 4]) -> Result<u32, String> {
    if bytes.take(4)? != start || bytes.take(4)? != name {
        return Err(format!(
            "it has no {} where one has to be",
            String::from_utf8_lossy(name)
        ));
    }
    bytes.number()
}

/// Reads the head of something whose format has to be a known one.
fn known(bytes: &mut Bytes, start: [u8; 4], name: &[u8; 4], format: u32) -> Result<(), String> {
    let own = head(bytes, start, name)?;
    let describe = || {
        format!(
            "its {} has the format {own}, and AimPort only knows {format}",
            String::from_utf8_lossy(name)
        )
    };
    (own == format).then_some(()).ok_or_else(describe)
}

/// Reads how many things follow, of which each one has some bytes.
fn count(bytes: &mut Bytes, size: usize) -> Result<usize, String> {
    let count = bytes.number()? as usize;
    let fits = count
        .checked_mul(size)
        .is_some_and(|size| size <= bytes.left());
    fits.then_some(count)
        .ok_or_else(|| format!("it says that {count} things follow, which it has no room for"))
}

/// Reads some places.
fn points(bytes: &mut Bytes, count: usize) -> Result<Vec<Point>, String> {
    (0..count)
        .map(|_| {
            bytes
                .floats()
                .map(|place| Point::from(place.map(f64::from)))
        })
        .collect()
}

/// Reads a convex body.
pub fn hull(bytes: &mut Bytes) -> Result<Hull, String> {
    known(bytes, START, b"CVXM", FORMATS[0])?;
    bytes.number()?;
    head(bytes, PART, b"CLHL")?;
    known(bytes, PART, b"CVHL", FORMATS[1])?;
    let [corners, edges, sides, around] = [
        bytes.number()?,
        bytes.number()?,
        bytes.number()?,
        bytes.number()?,
    ]
    .map(|number| number as usize);
    let corners = points(bytes, corners)?;
    let sides: Vec<_> = (0..sides).map(|_| side(bytes)).collect::<Result<_, _>>()?;
    let around = bytes.take(around)?;
    let sides = sides.into_iter().map(|(side, [first, count])| {
        let own = around
            .get(first..first + count)
            .ok_or("one of its sides has corners that it does not have")?;
        let own: Vec<_> = own.iter().map(|corner| usize::from(*corner)).collect();
        let is_fine = own.len() > 2 && own.iter().all(|corner| *corner < corners.len());
        is_fine
            .then_some(Flat {
                corners: own,
                ..side
            })
            .ok_or("one of its sides is none")
    });
    let sides = sides.collect::<Result<Vec<_>, _>>()?;
    let has_list = edges & EDGES as usize != 0;
    let edges = edges & !(EDGES as usize);
    bytes.take(2 * edges)?;
    let meets = corners.iter().map(|_| {
        Ok(<[u8; 3]>::try_from(bytes.take(3)?)
            .unwrap_or_default()
            .map(usize::from))
    });
    let meets = meets.collect::<Result<Vec<_>, String>>()?;
    if meets.iter().flatten().any(|side| *side >= sides.len()) {
        return Err("less than three sides meet at one of its corners".to_owned());
    }
    if has_list {
        bytes.take(4 * edges)?;
    }
    let middle = middle(bytes)?;
    let [_, inner @ ..] = bytes.floats::<4>()?;
    Ok(Hull {
        corners,
        sides,
        meets,
        inner: Point::from(inner.map(f64::from)),
        middle,
    })
}

/// Reads a side of a convex body without its corners, and where those begin in the list of all sides and how many it has.
fn side(bytes: &mut Bytes) -> Result<(Flat, [usize; 2]), String> {
    let [x, y, z, distance] = bytes.floats()?.map(f64::from);
    let (first, count) = (bytes.short()?, bytes.byte()?);
    bytes.byte()?;
    let side = Flat {
        normal: Point::new(x, y, z),
        distance: -distance,
        corners: Vec::new(),
    };
    Ok((side, [first.into(), count.into()]))
}

/// Reads the middle of the volume of a convex body, which comes after its box, its mass and nine numbers about how hard it is to turn. If the library has not
/// worked these out, it takes the origin (0x18009d810 and 0x18009dc20).
fn middle(bytes: &mut Bytes) -> Result<Point, String> {
    let [.., mass] = bytes.floats::<8>()?;
    let mut middle = Point::default();
    if mass != ARCHIVE.missing {
        bytes.floats::<9>()?;
        middle = Point::from(bytes.floats()?.map(f64::from));
    }
    skip_samples(bytes)?;
    Ok(middle)
}

/// Skips what the library has for convex bodies with many corners.
fn skip_samples(bytes: &mut Bytes) -> Result<(), String> {
    if bytes.float()? == ARCHIVE.missing {
        return Ok(());
    }
    head(bytes, PART, b"SUPM")?;
    head(bytes, PART, b"GAUS")?;
    bytes.number()?;
    let samples = bytes.number()? as usize;
    bytes.take(2 * (samples & 0xFFFF))?;
    head(bytes, PART, b"VALE")?;
    let [corners, neighbours] = [bytes.number()? as usize, bytes.number()? as usize];
    let size = if bytes.number()? <= 0xFF { 1 } else { 2 };
    bytes.take(corners.saturating_mul(size))?;
    bytes.take(neighbours).map(|_| ())
}

/// Reads triangles.
pub fn net(bytes: &mut Bytes) -> Result<Net, String> {
    known(bytes, START, b"MESH", FORMATS[2])?;
    let tree = bytes.number()?;
    let flags = bytes.number()?;
    if tree != TREE || flags & COPY != 0 {
        return Err(format!(
            "its triangles have a tree of the unknown kind {tree}, or the unknown flags {flags:#x}"
        ));
    }
    let [places, all] = [bytes.number()?, bytes.number()?].map(|number| number as usize);
    let corners = points(bytes, places)?;
    let triangles = (0..all)
        .map(|_| triangle(bytes, flags, places))
        .collect::<Result<Vec<_>, _>>()?;
    skip_facts(bytes, flags, all)?;
    let [ahead, around] = walks(&pages(bytes)?, all)?;
    let border = bytes.float()?;
    bytes.floats::<6>()?;
    let marks = count(bytes, 1)?;
    let marks = bytes.take(marks)?;
    if marks.len() != all {
        return Err("not each of its triangles says which of its edges stick out".to_owned());
    }
    let mut numbers = vec![0; all];
    for (number, place) in ahead.iter().enumerate() {
        numbers[*place] = number;
    }
    Ok(Net {
        corners,
        triangles: ahead.iter().map(|place| triangles[*place]).collect(),
        sharp: ahead
            .iter()
            .map(|place| SHARP.map(|bit| marks[*place] & bit != 0))
            .collect(),
        around: around.iter().map(|place| numbers[*place]).collect(),
        border: border.into(),
    })
}

/// Reads the numbers of the corners of a triangle, of which there are some.
fn triangle(bytes: &mut Bytes, flags: u32, corners: usize) -> Result<[usize; 3], String> {
    let mut own = [0; 3];
    for corner in &mut own {
        *corner = match flags & (BYTE | SHORT) {
            BYTE => bytes.byte()?.into(),
            SHORT => bytes.short()?.into(),
            _ => bytes.number()? as usize,
        };
    }
    let is_fine = own.iter().all(|corner| *corner < corners);
    is_fine
        .then_some(own)
        .ok_or_else(|| "one of its triangles has a corner that it does not have".to_owned())
}

/// Skips what each triangle has besides its corners.
fn skip_facts(bytes: &mut Bytes, flags: u32, count: usize) -> Result<(), String> {
    if flags & MATERIALS != 0 {
        bytes.take(2 * count)?;
    }
    if flags & ORDER != 0 {
        let size = match bytes.number()? {
            0..=0xFF => 1,
            0x100..=0xFFFF => 2,
            _ => 4,
        };
        bytes.take(size * count)?;
    }
    if flags & NEIGHBOURS != 0 {
        bytes.take(3 * 4 * count)?;
    }
    Ok(())
}

/// Reads the pages of the tree of some triangles, and how many of them are at its root. All of its numbers go from the highest byte to the lowest.
fn pages(bytes: &mut Bytes) -> Result<(Vec<Page>, usize), String> {
    let start = bytes.take(4)?;
    let [format, ..] = numbers::<17>(bytes)?;
    let [_, roots, _, _, count, _] = numbers::<6>(bytes)?;
    if start != b"RTRE" || format != 1 {
        return Err("its triangles have an unknown tree".to_owned());
    }
    let (count, roots) = (count as usize, roots as usize);
    if roots > count || count.saturating_mul(PAGE) > bytes.left() {
        return Err("its tree has more pages than room".to_owned());
    }
    let pages = (0..count).map(|_| {
        let page = numbers::<{ PAGE / 4 }>(bytes)?;
        let [low, high] = [0, 12].map(|first| {
            page[first..first + 4]
                .iter()
                .map(|side| f32::from_bits(*side))
        });
        let is_used: Vec<_> = low.zip(high).map(|(low, high)| low <= high).collect();
        Ok(array::from_fn(|place| {
            is_used[place].then_some(page[24 + place])
        }))
    });
    Ok((pages.collect::<Result<_, String>>()?, roots))
}

/// Reads some numbers that go from the highest byte to the lowest.
fn numbers<const COUNT: usize>(bytes: &mut Bytes) -> Result<[u32; COUNT], String> {
    let mut numbers = [0; COUNT];
    for number in &mut numbers {
        *number = bytes.number()?.swap_bytes();
    }
    Ok(numbers)
}

/// Returns the two orders in which the library goes through some triangles: along a way (0x18010e760 and 0x18010e390), and for something that stays
/// where it is (0x18010d830 and 0x18010da10). It works through a pile of pages, and the first takes the triangles of a page from there too, but the
/// second takes them at once.
fn walks((pages, roots): &(Vec<Page>, usize), count: usize) -> Result<[Vec<usize>; 2], String> {
    let mut walks = [false, true].map(|_| Vec::with_capacity(count));
    for (is_around, walk) in [false, true].into_iter().zip(&mut walks) {
        let mut pile: Vec<_> = (0..*roots).rev().map(|page| (page * PAGE) as u32).collect();
        while let Some(next) = pile.pop() {
            if walk.len() > count {
                return Err("its tree has a triangle twice".to_owned());
            }
            if next & 1 != 0 {
                walk.extend(leaf(next));
                continue;
            }
            let page = pages
                .get(next as usize / PAGE)
                .ok_or("its tree leads to a page that it does not have")?;
            for own in page.iter().flatten() {
                if is_around && own & 1 != 0 {
                    walk.extend(leaf(*own))
                } else {
                    pile.push(*own)
                }
            }
        }
    }
    let is_whole = walks.iter().all(|walk| {
        let mut sorted = walk.clone();
        sorted.sort_unstable();
        sorted.into_iter().eq(0..count)
    });
    is_whole
        .then_some(walks)
        .ok_or_else(|| "its tree does not have each triangle once".to_owned())
}

/// Returns the numbers of the triangles at an end of the tree.
fn leaf(end: u32) -> impl Iterator<Item = usize> {
    let first = (end >> 5) as usize;
    first..=first + (end >> 1 & 0xF) as usize
}
