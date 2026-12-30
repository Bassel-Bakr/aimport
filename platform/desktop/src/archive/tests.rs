//! Tests of the archive of an installed game.

use super::unlock;
use crate::steam::Steam;
use archive::ARCHIVE;
use archive::meshes::Shelf;
use kovaaks::Kovaaks;
use kovaaks::prepared::{Name, Prepared};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

/// A computer without the game has no models, and the reason is one that a player understands.
#[test]
fn a_missing_game_gives_a_reason() {
    let found = unlock(Path::new("there/is/no/such/archive.pak"));
    assert!(found.is_err_and(|reason| reason.contains("not installed")));
}

/// The text with what the game says of its brushes, which the numbers without another source are compared with (docs/constants.md, "Where a number comes from").
const BRUSHES: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../decompiled/kovaaks-files/brushes.txt"
);

/// Returns a place in a mesh in hundredths of a centimetre. A brush of the size 1 is 100 cm long.
fn fine(place: f64) -> i64 {
    (place * 100.0).round() as i64
}

/// Describes the triangles of a brush: how many corners are at most at one place of each axis, how many steps its height has and how many of them are in a half, how near its corners come to the upright
/// axis as a part of the farthest, and all numbers in its corners as parts of its size.
fn told(name: &str, body: &Prepared) -> String {
    let corners = body
        .net
        .corners
        .iter()
        .map(|corner| corner.axes().map(fine));
    let corners: BTreeSet<_> = corners.collect();
    let [x, y, z] = [0, 1, 2].map(|axis| {
        let mut places = BTreeMap::new();
        for corner in &corners {
            *places.entry(corner[axis]).or_insert(0) += 1;
        }
        places
    });
    let most = [&x, &y, &z].map(|places| places.values().max().copied().unwrap_or(0));
    let steps = z.len() - 1;
    let raw = body.net.corners.iter();
    let away = raw.map(|corner| corner.x.hypot(corner.y));
    let [least, farthest] = [
        away.clone().fold(f64::INFINITY, f64::min),
        away.fold(0.0, f64::max),
    ];
    let part = (least / farthest * 1e4).round() / 1e4;
    let places: BTreeSet<_> = corners.iter().flatten().collect();
    let places = places
        .iter()
        .map(|place| format!("{}", **place as f64 / 1e4));
    let places = places.collect::<Vec<_>>().join(" ");
    format!(
        "{name}  corners at a place of x {}, of y {}, of z {}, steps {steps}, in a half {}, nearest {part}, at {places}",
        most[0],
        most[1],
        most[2],
        steps / 2
    )
}

/// The text about the brushes is that of the installed game. It is written if there is none.
#[test]
#[ignore = "reads the archive of the installed KovaaKs"]
fn the_brushes_are_those_of_the_installed_game() {
    let file = Steam::find().of(&Kovaaks).join(&ARCHIVE.file);
    let mut archive = unlock(&file).expect("the game is installed");
    let shelf = Shelf::open(&mut archive).expect("the game has brushes");
    let names = shelf.names().into_iter().filter_map(|name| match name {
        Name::Brush(name) => Some(name),
        Name::Prop(_) => None,
    });
    let lines = names.collect::<BTreeSet<_>>().into_iter().map(|name| {
        let body = shelf.read(&mut archive, &Name::Brush(name.clone()));
        told(&name, &body.expect("the brush is readable"))
    });
    let found = lines.collect::<Vec<_>>().join("\n") + "\n";
    let known = fs::read_to_string(BRUSHES);
    if known.is_err() {
        fs::write(BRUSHES, &found).expect("the folder is there");
    }
    assert_eq!(known.unwrap_or_else(|_| found.clone()), found);
}
