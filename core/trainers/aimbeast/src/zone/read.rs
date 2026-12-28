//! Reads the launch pads and teleporters of a map.

use crate::AIMBEAST;
use crate::common::blocks::Kind;
use crate::common::places::{find_tag, placement};
use crate::file::files::Profile;
use crate::file::format::{Tag, TagValue, Value};
use crate::zone::things::{EXIT, PAD, PAD_FIELDS, PADS, PORTAL, PORTAL_FIELDS, PORTALS, SOCKET};
use contracts::scenario::map::{Effect, Launch, Passage, Zone};
use contracts::scenario::profiles::Range;
use geometry::mesh::Placement;
use geometry::space::{Point, Rotation};

/// Reason for things that look different.
const VISIBLE: &str = "launch pads and teleporters that can be seen are invisible";

/// Reason for launch pads that throw into random directions.
const RANDOM: &str = "launch pads with a random direction always use the middle one";

/// Reason for teleporters with several ways out.
const SEVERAL: &str = "a teleporter with several ways out always uses the first one";

/// Reason for teleporters that do not stop characters.
const FAST: &str = "whoever leaves a teleporter stands still and looks along the way out";

/// A thing in a list of a map.
struct Thing<'a> {
    /// Its fields.
    fields: &'a [Tag],
    /// Where it is.
    place: Placement,
}

impl<'a> Thing<'a> {
    /// Reads a list of a map. The first field of each thing says where it is.
    fn all(profile: &'a Profile, list: &str, place: &str) -> Vec<Self> {
        let Some(Value::Structs(found)) = profile.value(list) else {
            return Vec::new();
        };
        let things = found.elements.iter().map(|fields| Thing {
            fields,
            place: match find_tag(fields, place) {
                Some(TagValue::Transform(transform)) => placement(transform),
                _ => placement(&[]),
            },
        });
        things.collect()
    }

    /// Reads a number, which is 0 if it is missing.
    fn number(&self, name: &str) -> f64 {
        match find_tag(self.fields, name) {
            Some(TagValue::Float(number)) if number.is_finite() => f64::from(*number),
            _ => 0.0,
        }
    }

    /// Tells whether something is on.
    fn is_on(&self, name: &str) -> bool {
        matches!(find_tag(self.fields, name), Some(TagValue::Bool(true)))
    }

    /// Returns the first number of a list, and how many there are.
    fn first(&self, name: &str) -> Option<(i32, u32)> {
        let Some(TagValue::Opaque { body, .. }) = find_tag(self.fields, name) else {
            return None;
        };
        let (count, rest) = body.split_first_chunk()?;
        let first = rest.first_chunk()?;
        Some((i32::from_le_bytes(*first), u32::from_le_bytes(*count)))
    }

    /// Builds a zone in which the box of a block does something.
    fn zone(&self, kind: Kind, effect: Effect) -> Zone {
        let (position, size) = kind.filled(&self.place);
        Zone {
            position,
            rotation: self.place.rotation,
            size,
            effect,
        }
    }
}

/// Reads all zones of a map, and what differs about them. A teleporter without a way out does nothing.
pub(crate) fn read(profile: &Profile) -> (Vec<Zone>, Vec<&'static str>) {
    let mut caveats = Vec::new();
    let pads = Thing::all(profile, PADS.name, PAD_FIELDS[0]);
    let portals = Thing::all(profile, PORTALS.name, PORTAL_FIELDS[0]);
    let version = AIMBEAST.zone_read.turned_angles as f32;
    let is_turned = profile.number("GameVersion") as f32 >= version;
    let zones = pads.iter().map(|pad| launch(pad, is_turned, &mut caveats));
    let mut zones: Vec<_> = zones.collect();
    let ways = portals.iter().zip(1..);
    zones.extend(ways.filter_map(|(portal, id)| passage(portal, id, &portals, &mut caveats)));
    let is_visible = |thing: &Thing, name| thing.is_on(name);
    let are_visible = pads.iter().any(|it| is_visible(it, PAD_FIELDS[1]))
        || portals.iter().any(|it| is_visible(it, PORTAL_FIELDS[1]));
    caveats.extend(are_visible.then_some(VISIBLE));
    (zones, caveats)
}

/// Returns the speed of a throw before the pad and its direction turn it. Its angles turn that in newer maps
/// and add a speed to the sides in older ones.
fn throw(height: f64, [x, y]: [f64; 2], is_turned: bool) -> Point {
    if is_turned {
        let [_, _, up] = Rotation::from_degrees(y, x, 0.0).axes();
        up * height
    } else {
        let aside = AIMBEAST.zone_read.angle_speed;
        Point::new(-x * aside, y * aside, height)
    }
}

/// Reads a launch pad, whose angles turn its throw or not.
fn launch(pad: &Thing, is_turned: bool, caveats: &mut Vec<&'static str>) -> Zone {
    let numbers: [f64; 9] = std::array::from_fn(|index| pad.number(PAD_FIELDS[index + 2]));
    let [low, high, x, most_x, y, most_y, roll, pitch, yaw] = numbers;
    let high = high.max(low);
    let angles = [(x + most_x) / 2.0, (y + most_y) / 2.0];
    let bends = !is_turned && angles != [0.0; 2] && low != high;
    let is_random = x != most_x || y != most_y || bends;
    if is_random && !caveats.contains(&RANDOM) {
        caveats.push(RANDOM);
    }
    let direction = Rotation::from_degrees(roll, pitch, yaw);
    let speeds = [low, (low + high) / 2.0, high].map(|height| throw(height, angles, is_turned));
    let effect = Effect::Launch(Launch {
        way: pad.place.rotation.apply(direction.apply(speeds[1].unit())),
        speed: Range::new(speeds[0].length(), speeds[2].length()),
    });
    pad.zone(PAD, effect)
}

/// Reads a teleporter with a number. It can only lead to another one.
fn passage(
    portal: &Thing,
    id: i32,
    all: &[Thing],
    caveats: &mut Vec<&'static str>,
) -> Option<Zone> {
    let (to, count) = portal.first(PORTAL_FIELDS[6])?;
    let to = if to == id { id + 1 } else { to };
    let out = all.get(usize::try_from(to).ok()?.checked_sub(1)?)?;
    let keeps_speed = !portal.is_on(PORTAL_FIELDS[2]) || !portal.is_on(PORTAL_FIELDS[4]);
    for (is_true, reason) in [(count > 1, SEVERAL), (keeps_speed, FAST)] {
        if is_true && !caveats.contains(&reason) {
            caveats.push(reason);
        }
    }
    let Placement {
        position,
        rotation,
        scale,
    } = out.place;
    let effect = Effect::Move(Passage {
        place: position + rotation.apply(SOCKET.scaled(scale) + EXIT),
        rise: 0.0,
        rotation: rotation.upright(),
        delay: 0.0,
    });
    Some(portal.zone(PORTAL, effect))
}
