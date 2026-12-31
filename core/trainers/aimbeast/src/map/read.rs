//! Reads the map of a scenario from a `.map` file.

pub(crate) mod containers;

use std::collections::BTreeMap;

use crate::AIMBEAST;
use crate::common::blocks::INVISIBLE;
use crate::common::listed::Thing;
use crate::common::meshes::{is_simplified, mesh, parts};
use crate::common::places;
use crate::file::files::{Profile, Purpose};
use crate::file::format::Value;
use crate::map::grounds::is_known;
use containers::CONTAINERS;
use contracts::report::Report;
use geometry::mesh::{Part, Placement};
use geometry::solid::{Shape, Solid, Surface};
use physics::obstacles::{Mesh, made_scale};
use support::settings::shorten;

/// Reason for blocks whose shape or effect is not known.
const UNKNOWN: &str = "AimPort does not know what this block looks like or does";

/// Reason for blocks with a negative size that look different then.
const MIRRORED: &str = "a mirrored block with this shape is not converted yet";

/// Reason for containers, which change while the scenario is played.
const CHANGING: &str = "containers of blocks are not converted yet";

/// Reason for pictures.
const PICTURE: &str = "its picture is not converted, so it is a plain wall";

/// The lists of blocks in a map, and what these stop if their kind does not decide it.
const LISTS: [(&str, Surface); 2] = [
    ("Objects", Surface::Wall),
    ("InvisibleWalls", Surface::Glass),
];

/// The list of the pictures of a map.
const PICTURES: &str = "Image Planes";

/// The field that says where a picture is.
const PICTURE_PLACE: &str = "Transform_6_0A7E11564FA1A33CB5CFB49A8907B44A";

/// Reads everything solid in a map, and what differs about it. Reports what is left out. Blocks whose triangles are known only show where they are if
/// somebody plays the map, because everybody meets the triangles then.
pub(crate) fn solids(
    profile: &Profile,
    purpose: Purpose,
    report: &mut Report,
) -> (Vec<Solid>, Vec<&'static str>) {
    let mut caveats = Vec::new();
    let mut solids = Vec::new();
    let mut left_out = BTreeMap::new();
    for (objects, surface) in LISTS {
        for (kind, place) in places::blocks(profile, objects) {
            let is_shown = purpose.runs() && is_known(&kind);
            let surface = if is_shown {
                Surface::Scenery
            } else {
                stops(&kind, surface)
            };
            match placed(&kind, &place, surface, profile.is_exact()) {
                Ok(parts) => solids.extend(parts),
                Err(reason) => *left_out.entry((shorten(&kind), reason)).or_default() += 1,
            }
            if is_simplified(&kind) {
                caveats.push("some blocks become simpler ones that differ a little");
            }
        }
    }
    caveats.dedup();
    solids.extend(pictures(profile));
    for (objects, reason) in [(CONTAINERS, CHANGING), (PICTURES, PICTURE)] {
        if let Some(Value::Structs(found)) = profile.value(objects)
            && !found.elements.is_empty()
        {
            left_out.insert((objects.to_owned(), reason), found.elements.len());
        }
    }
    report_left_out(&profile.source, &left_out, report);
    (solids, caveats)
}

/// Returns the meshes of all solids of a map, in the order of these. Pictures come last and have none. The game makes the body of a block when that already
/// has its scale (`Main_GI` 57960 and 58083), so one of 0 leaves a thin body (0x142eb4d50).
pub(crate) fn meshes(profile: &Profile) -> Vec<Option<Mesh>> {
    let blocks = LISTS.iter().flat_map(|(objects, surface)| {
        let blocks = places::blocks(profile, objects).zip(places::turns(profile, objects));
        blocks.map(|(block, turn)| (block, turn, *surface))
    });
    let meshes = blocks
        .enumerate()
        .flat_map(|(number, ((kind, place), turn, surface))| {
            let count =
                placed(&kind, &place, surface, profile.is_exact()).map_or(0, |parts| parts.len());
            let made = made_scale(place.scale).map(|scale| Placement { scale, ..place });
            std::iter::repeat_n(
                made.and_then(|made| mesh(number, &kind, &made, turn)),
                count,
            )
        });
    meshes.collect()
}

/// Returns what a block stops. Its kind decides about shots, and its list whether somebody sees it (`SwitchToPlayMode` 1676 to 1702 in
/// `Main_GI`, and the answers of `Invisible_Block` to the channels of looks and of shots).
fn stops(kind: &str, surface: Surface) -> Surface {
    if kind == INVISIBLE.name {
        Surface::CharacterClip
    } else {
        surface
    }
}

/// Builds the plates of the pictures of a map (`SwitchToPlayMode` 1862 to 1870 in `Main_GI`).
fn pictures(profile: &Profile) -> impl Iterator<Item = Solid> {
    let [low, high] = AIMBEAST.map_read.picture;
    let plate = Part::new(Shape::Box, low, high);
    let pictures = Thing::all(profile, PICTURES, PICTURE_PLACE).into_iter();
    pictures.map(move |picture| plate.place(&picture.place, Surface::Wall))
}

/// Reports the things that are left out, with their number.
fn report_left_out(
    source: &str,
    left_out: &BTreeMap<(String, &'static str), usize>,
    report: &mut Report,
) {
    for ((name, reason), count) in left_out {
        report.add(&[format!("{source}: {count} x {name}")], None, &[reason]);
    }
}

/// Builds the solids of a block. In the game, each one can be mirrored (`Main_GI` 57960 to 58083).
fn placed(
    kind: &str,
    place: &Placement,
    surface: Surface,
    is_exact: bool,
) -> Result<Vec<Solid>, &'static str> {
    let parts = parts(kind).ok_or(UNKNOWN)?;
    let is_mirrored = place.scale.axes().iter().any(|length| *length < 0.0);
    if is_mirrored && !is_exact && !parts.iter().all(Part::is_even) {
        return Err(MIRRORED);
    }
    Ok(parts
        .iter()
        .map(|part| part.place(place, surface))
        .collect())
}
