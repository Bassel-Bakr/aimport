//! Reads the launch pads and teleporters of a map.

use crate::AIMBEAST;
use crate::common::listed::Thing;
use crate::common::portals::{EXIT, PORTAL, SOCKET};
use crate::file::files::Profile;
use crate::zone::things::{PAD, PAD_FIELDS, PADS, PORTAL_FIELDS, PORTALS};
use contracts::scenario::map::{Effect, Exit, Gate, Launch, Pad, Passage, Zone};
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

/// All reasons that only concern launch pads and teleporters.
pub(crate) const REASONS: [&str; 4] = [VISIBLE, RANDOM, SEVERAL, FAST];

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

/// Reads the launch pads and teleporters of a map for a scenario that is played, with all ways out of the teleporters. The number of a
/// teleporter is its place in the list.
pub(crate) fn played(profile: &Profile) -> (Vec<Zone>, Vec<Exit>) {
    let pads = Thing::all(profile, PADS.name, PAD_FIELDS[0]);
    let portals = Thing::all(profile, PORTALS.name, PORTAL_FIELDS[0]);
    let version = AIMBEAST.zone_read.turned_angles as f32;
    let is_turned = profile.number("GameVersion") as f32 >= version;
    let mut zones: Vec<_> = pads.iter().map(|pad| thrower(pad, is_turned)).collect();
    let mut exits = Vec::new();
    for (place, portal) in portals.iter().enumerate() {
        let first = exits.len();
        exits.extend(ways_out((place, portal), &portals, pads.len()));
        let numbers = &AIMBEAST.zone_read;
        let effect = Effect::Gate(Gate {
            exits: [first, exits.len() - first],
            is_random: portal.is_on(PORTAL_FIELDS[3]),
            speed: portal.is_on(PORTAL_FIELDS[2]).then_some(numbers.gate_speed),
            pause: numbers.gate_pause,
        });
        zones.push(portal.zone(PORTAL, effect));
    }
    (zones, exits)
}

/// Reads a launch pad that draws each of its throws (`LaunchPad` 1079–2248).
fn thrower(pad: &Thing, is_turned: bool) -> Zone {
    let numbers: [f64; 9] = std::array::from_fn(|index| pad.number(PAD_FIELDS[index + 2]));
    let [low, high, x, most_x, y, most_y, roll, pitch, yaw] = numbers;
    let range = |min: f64, max: f64| Range::new(min, max.max(min));
    let effect = Effect::Pad(Pad {
        rotation: pad.place.rotation,
        direction: Rotation::from_degrees(roll, pitch, yaw),
        speed: range(low, high),
        angles: [range(x, most_x), range(y, most_y)],
        push: (!is_turned).then_some(AIMBEAST.zone_read.angle_speed),
    });
    pad.zone(PAD, effect)
}

/// Reads the ways out of a teleporter (`Refresh Teleporter` and `GetRandomPortalID` in `Teleporter`). Chance only ever chooses the first one if there are
/// fewer than two weights, and it can choose a weight without a way, which leads nowhere. A way to the number that the file gives the teleporter leads to
/// the one after that, because the game only numbers them by their places after it has read the ways (4306 to 4812, then 52 to 296). None leads to itself (3012).
fn ways_out((place, portal): (usize, &Thing), all: &[Thing], before: usize) -> Vec<Exit> {
    let own = portal.whole(PORTAL_FIELDS[5]);
    let weights = portal.list(PORTAL_FIELDS[7]).into_iter();
    let least = AIMBEAST.zone_read.least_weight;
    let weights: Vec<_> = weights
        .map(|bytes| f64::from(f32::from_le_bytes(bytes)).max(least))
        .collect();
    let weigh = |index: usize| match weights.as_slice() {
        [] | [_] => f64::from(u8::from(index == 0)),
        several => several.get(index).copied().unwrap_or_default(),
    };
    let ways = portal.list(PORTAL_FIELDS[6]);
    let count = if portal.is_on(PORTAL_FIELDS[3]) {
        weights.len()
    } else {
        0
    };
    let strays = ways.len()..count;
    let stray = |index| Exit {
        gate: None,
        place: portal.place.position,
        rotation: portal.place.rotation,
        weight: weigh(index),
    };
    let strays: Vec<_> = strays.map(stray).collect();
    let ways = ways.into_iter().enumerate();
    let ways = ways.map(|(index, bytes)| {
        let to = i32::from_le_bytes(bytes);
        let to = if to == own { own + 1 } else { to };
        let number = usize::try_from(to)
            .ok()
            .and_then(|to| to.checked_sub(1))
            .filter(|number| *number != place);
        let out = number.and_then(|number| Some((number, all.get(number)?.place)));
        let place = out.map(|(_, place)| place).unwrap_or(portal.place);
        Exit {
            gate: out.map(|(number, _)| before + number),
            place: place.position + place.rotation.apply(SOCKET.scaled(place.scale) + EXIT),
            rotation: place.rotation,
            weight: weigh(index),
        }
    });
    ways.chain(strays).collect()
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
