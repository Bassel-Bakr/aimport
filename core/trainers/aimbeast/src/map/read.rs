//! Reads the map of a scenario from a `.map` file.

use std::collections::BTreeMap;

use crate::common::meshes::{is_simplified, parts};
use crate::common::places;
use crate::file::files::Profile;
use crate::file::format::Value;
use contracts::report::Report;
use geometry::mesh::{Part, Placement};
use geometry::solid::{Solid, Surface};
use support::settings::shorten;

/// Reason for blocks whose shape or effect is not known.
const UNKNOWN: &str = "AimPort does not know what this block looks like or does";

/// Reason for blocks with a negative size that look different then.
const MIRRORED: &str = "a mirrored block with this shape is not converted yet";

/// Things of a map that are not converted, with the reason.
const LEFT_OUT: [(&str, &str); 2] = [
    ("Containers", "containers of blocks are not converted yet"),
    ("Image Planes", "it is only for decoration"),
];

/// Reads everything solid in a map, and what differs about it. Reports what is left out.
pub(crate) fn solids(profile: &Profile, report: &mut Report) -> (Vec<Solid>, Vec<&'static str>) {
    let mut caveats = Vec::new();
    let mut solids = Vec::new();
    let mut left_out = BTreeMap::new();
    for (objects, surface) in [
        ("Objects", Surface::Wall),
        ("InvisibleWalls", Surface::CharacterClip),
    ] {
        for (kind, place) in places::blocks(profile, objects) {
            match placed(&kind, &place, surface) {
                Ok(parts) => solids.extend(parts),
                Err(reason) => *left_out.entry((shorten(&kind), reason)).or_default() += 1,
            }
            if is_simplified(&kind) {
                caveats.push("some blocks become simpler ones that differ a little");
            }
        }
    }
    caveats.dedup();
    for (objects, reason) in LEFT_OUT {
        if let Some(Value::Structs(found)) = profile.value(objects)
            && !found.elements.is_empty()
        {
            left_out.insert((objects.to_owned(), reason), found.elements.len());
        }
    }
    report_left_out(&profile.source, &left_out, report);
    (solids, caveats)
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

/// Builds the solids of a block.
fn placed(kind: &str, place: &Placement, surface: Surface) -> Result<Vec<Solid>, &'static str> {
    let parts = parts(kind).ok_or(UNKNOWN)?;
    let is_mirrored = place.scale.axes().iter().any(|length| *length < 0.0);
    if is_mirrored && !parts.iter().all(Part::is_even) {
        return Err(MIRRORED);
    }
    Ok(parts
        .iter()
        .map(|part| part.place(place, surface))
        .collect())
}
