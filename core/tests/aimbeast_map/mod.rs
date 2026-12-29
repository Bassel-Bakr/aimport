//! Checks the maps of new Aimbeast scenarios against the rules of
//! docs/aimbeast-sgo-format.md, section 12.5. It knows the shapes of the blocks
//! by itself, so that it does not repeat a mistake of the writer.

use geometry::maths::Maths;
use std::collections::BTreeSet;

use aimbeast::file::format::{SaveObject, Tag, TagValue, Value};

mod zones;

/// Records of the newest maps, in their order.
const RECORDS: [&str; 14] = [
    "Objects",
    "ObjectsTransform",
    "InvisibleWalls",
    "InvisibleWallsTransform",
    "AISpawnPoints",
    "AISpawnPointsTransform",
    "AISpawnPointsGroups",
    "PSpawnPoints",
    "PSpawnPointsTransform",
    "JumpPads",
    "Teleporters",
    "Containers",
    "LastEdited",
    "GameVersion",
];

/// Half the height of the player in centimetres.
const HALF_PLAYER: f64 = 85.0;

/// Number of heights at which a block is searched.
const SAMPLES: u32 = 4000;

/// Height in centimetres of the lowest body from which on blocks may go below 0.
const DEEPEST: f64 = 50_000.0;

/// Number of steps along each side of a block in which its lowest point is searched.
const STEPS: usize = 20;

/// Depth in centimetres below 0 that only comes from rounding numbers.
const ROUNDING: f64 = 0.1;

/// The same as a share of the distances in a block, which are large in odd maps.
const ROUNDING_SHARE: f64 = 1e-6;

/// Three distances.
pub type Vector = [f64; 3];

/// A block in a map.
pub struct Block {
    /// Name of its class.
    kind: String,
    /// Where its origin is.
    pub position: Vector,
    /// How it is turned, as a quaternion.
    pub rotation: [f64; 4],
    /// How much longer than its mesh it is in each direction.
    scale: Vector,
}

/// Turns a vector by a quaternion.
pub fn turn([x, y, z, w]: [f64; 4], v: Vector) -> Vector {
    let cross = |a: Vector, b: Vector| {
        [
            a[1] * b[2] - a[2] * b[1],
            a[2] * b[0] - a[0] * b[2],
            a[0] * b[1] - a[1] * b[0],
        ]
    };
    let once = cross([x, y, z], v);
    let twice = cross([x, y, z], once);
    [0, 1, 2].map(|axis| v[axis] + 2.0 * (w * once[axis] + twice[axis]))
}

/// Returns the box around a mesh, or nothing if a writer never uses it.
fn mesh_box(kind: &str) -> Option<[Vector; 2]> {
    Some(match kind {
        "SM_Cube_1x1" | "Invisible_Block" | "SM_Angle_1x1_A" | "SM_Angle_1x1_D" => {
            [[0.0, -100.0, 0.0], [100.0, 0.0, 100.0]]
        }
        "SM_Platform_2x2_R_In" | "SM_Platform_2x2_R_Out" => {
            [[0.0, -200.0, 0.0], [200.0, 0.0, 100.0]]
        }
        "SM_Cylinder_2x2" | "SM_Tube_2x2" => [[-100.0, -100.0, 0.0], [100.0, 100.0, 100.0]],
        "SM_Sphere_2x2" => [[-100.0; 3], [100.0; 3]],
        _ => return None,
    })
}

impl Block {
    /// Tells whether a point of the map is in the block.
    pub fn contains(&self, point: Vector) -> bool {
        let [x, y, z, w] = self.rotation;
        let step = [0, 1, 2].map(|axis| point[axis] - self.position[axis]);
        let local = turn([-x, -y, -z, w], step);
        self.fills([0, 1, 2].map(|axis| local[axis] / self.scale[axis]))
    }

    /// Tells whether a point of the mesh is in the block.
    fn fills(&self, [x, y, z]: Vector) -> bool {
        let Some([low, high]) = mesh_box(&self.kind) else {
            return false;
        };
        let is_in_box = (0..3).all(|axis| (low[axis]..=high[axis]).contains(&[x, y, z][axis]));
        let radius = x.hypotenuse(y);
        is_in_box
            && match self.kind.as_str() {
                "SM_Angle_1x1_A" => x - y <= 100.0,
                "SM_Angle_1x1_D" => radius <= 100.0 - z,
                "SM_Cylinder_2x2" => radius <= 100.0,
                "SM_Tube_2x2" => (75.0..=100.0).contains(&radius),
                "SM_Sphere_2x2" => radius.hypotenuse(z) <= 100.0,
                "SM_Platform_2x2_R_Out" => radius <= 200.0,
                "SM_Platform_2x2_R_In" => (x - 200.0).hypotenuse(y + 200.0) >= 200.0,
                _ => true,
            }
    }

    /// Returns the lowest and highest corner of the box around the block.
    fn bounds(&self) -> [Vector; 2] {
        let corners = mesh_box(&self.kind).unwrap_or_default();
        let mut bounds = [[f64::INFINITY; 3], [f64::NEG_INFINITY; 3]];
        for corner in 0..8 {
            let local = [0, 1, 2].map(|axis| corners[corner >> axis & 1][axis] * self.scale[axis]);
            let turned = turn(self.rotation, local);
            for axis in 0..3 {
                let distance = self.position[axis] + turned[axis];
                bounds[0][axis] = bounds[0][axis].min(distance);
                bounds[1][axis] = bounds[1][axis].max(distance);
            }
        }
        bounds
    }

    /// Tells whether a part of the block is below 0 although the lowest body is not far above that.
    /// A turned block may not fill the lowest corner of the box around its mesh, so points throughout
    /// that box count then.
    fn is_too_low(&self, body: f64) -> bool {
        let [low, high] = self.bounds();
        let size = low.iter().chain(&high).map(|axis| axis.abs());
        let rounding = ROUNDING + ROUNDING_SHARE * size.fold(0.0, f64::max);
        let [from, to] = mesh_box(&self.kind).unwrap_or_default();
        let mut points = (0..(STEPS + 1).pow(3)).map(|index| {
            let steps = [0, 1, 2].map(|axis| index / (STEPS + 1).pow(axis) % (STEPS + 1));
            let share = steps.map(|step| step as f64 / STEPS as f64);
            [0, 1, 2].map(|axis| from[axis] + (to[axis] - from[axis]) * share[axis])
        });
        let is_low = |point: Vector| {
            let local = [0, 1, 2].map(|axis| point[axis] * self.scale[axis]);
            self.position[2] + turn(self.rotation, local)[2] < -rounding && self.fills(point)
        };
        body < DEEPEST - rounding && low[2] < -rounding && points.any(is_low)
    }

    /// Lists heights at which the block is above or below a point.
    fn heights(&self, x: f64, y: f64) -> Vec<f64> {
        let [low, high] = self.bounds();
        if !(low[0]..=high[0]).contains(&x) || !(low[1]..=high[1]).contains(&y) {
            return Vec::new();
        }
        let step = (high[2] - low[2]) / f64::from(SAMPLES);
        let heights = (0..=SAMPLES).map(|index| low[2] + step * f64::from(index));
        heights.filter(|z| self.contains([x, y, *z])).collect()
    }
}

/// Returns a record.
fn record<'a>(map: &'a SaveObject, name: &str) -> Result<&'a Value, String> {
    let mut records = map.records.iter();
    let record = records.find(|record| record.name.to_string() == name);
    Ok(&record.ok_or(format!("the map has no {name}"))?.value)
}

/// Returns a list of whole numbers.
pub fn numbers(object: &SaveObject, name: &str) -> Result<Vec<i32>, String> {
    match record(object, name)? {
        Value::Ints(numbers) => Ok(numbers.clone()),
        _ => Err(format!("{name} is no list of numbers")),
    }
}

/// Returns the blocks of two lists, which must be equally long.
pub fn blocks(map: &SaveObject, name: &str) -> Result<Vec<Block>, String> {
    let transforms = format!("{name}Transform");
    let (Value::Strs(classes), Value::Structs(transforms)) =
        (record(map, name)?, record(map, &transforms)?)
    else {
        return Err(format!("{name} has the wrong type"));
    };
    if classes.len() != transforms.elements.len() {
        return Err(format!("{name} has lists of different lengths"));
    }
    let classes = classes.iter().map(ToString::to_string);
    let blocks = classes.zip(&transforms.elements);
    blocks.map(|(class, tags)| block(&class, tags)).collect()
}

/// Reads one block, whose numbers must be usable.
fn block(class: &str, tags: &[Tag]) -> Result<Block, String> {
    let kind = class.rsplit(['/', '.']).next().unwrap_or_default();
    let kind = kind.strip_suffix("_C").unwrap_or_default().to_owned();
    if class != format!("/Game/Aimbeast/Editor/Blocks/{kind}.{kind}_C") {
        return Err(format!("{class} is no block"));
    }
    let names: Vec<_> = tags.iter().map(|tag| tag.name.to_string()).collect();
    let values: Vec<_> = tags.iter().map(|tag| &tag.value).collect();
    let [
        TagValue::Quat(rotation),
        TagValue::Vector(position),
        TagValue::Vector(scale),
    ] = values.as_slice()
    else {
        return Err(format!("{class} has other fields"));
    };
    let length: f32 = rotation.iter().map(|part| part * part).sum();
    let is_usable = (length - 1.0).abs() < 1e-3
        && position.iter().all(|axis| axis.is_finite())
        && scale.iter().all(|axis| axis.is_finite() && *axis > 0.0);
    if names != ["Rotation", "Translation", "Scale3D"] || !is_usable {
        return Err(format!("{class} is at {position:?} {rotation:?} {scale:?}"));
    }
    Ok(Block {
        kind,
        position: position.map(f64::from),
        rotation: rotation.map(f64::from),
        scale: scale.map(f64::from),
    })
}

/// Checks a map for bots with these groups of spawn points, and returns what is
/// worth counting.
pub fn check(map: &SaveObject, groups: &[i32]) -> Result<BTreeSet<String>, String> {
    let names: Vec<_> = map.records.iter().map(|r| r.name.to_string()).collect();
    if names != RECORDS {
        return Err(format!("the map has the records {names:?}"));
    }
    let mut solids = blocks(map, "Objects")?;
    let zones = zones::check(map, &mut solids)?;
    let invisible = blocks(map, "InvisibleWalls")?;
    let counts = [solids.len(), invisible.len()];
    if invisible
        .iter()
        .any(|block| block.kind != "Invisible_Block")
    {
        return Err("an invisible wall is no box".to_owned());
    }
    solids.extend(invisible);
    if let Some(unknown) = solids.iter().find(|block| mesh_box(&block.kind).is_none()) {
        return Err(format!("{} is no known block", unknown.kind));
    }
    let bots = blocks(map, "AISpawnPoints")?;
    let players = blocks(map, "PSpawnPoints")?;
    let is_marker =
        |block: &Block, kind| block.kind == kind && block.scale == [f64::from(0.2_f32); 3];
    let [player] = players.as_slice() else {
        return Err(format!("the player has {} spawn points", players.len()));
    };
    if !is_marker(player, "P_Spawn") || !bots.iter().all(|bot| is_marker(bot, "AI_Spawn")) {
        return Err("a spawn point has the wrong kind or size".to_owned());
    }
    let feet = player.position[2] - HALF_PLAYER;
    let place = bots.iter().map(|bot| bot.position[2]).fold(feet, f64::min);
    if place < -ROUNDING {
        return Err(format!("somebody appears at {place}, which is below 0"));
    }
    if let Some(block) = solids.iter().find(|block| block.is_too_low(place)) {
        let [low, high] = block.bounds();
        return Err(format!(
            "a {} from {low:?} to {high:?} is below 0, and somebody appears at {place}",
            block.kind
        ));
    }
    let point_groups = numbers(map, "AISpawnPointsGroups")?;
    let used: BTreeSet<_> = groups.iter().collect();
    if point_groups.len() != bots.len() || point_groups.iter().collect::<BTreeSet<_>>() != used {
        return Err(format!("bots use the groups {used:?}"));
    }
    let mut outcomes = BTreeSet::from([
        format!("Map: {} blocks", size_class(counts[0])),
        format!("Map: {} invisible walls", size_class(counts[1])),
    ]);
    outcomes.extend(zones);
    outcomes.extend(check_player(player, &solids));
    Ok(outcomes)
}

/// Says between which powers of ten a number is.
pub fn size_class(count: usize) -> &'static str {
    match count {
        0 => "     no",
        1..=99 => "    <100",
        100..=999 => "  <1,000",
        1000..=9999 => " <10,000",
        _ => "more",
    }
}

/// Says what is wrong with the player's place.
fn check_player(player: &Block, solids: &[Block]) -> Vec<String> {
    let [x, y, z] = player.position;
    let mut heights = solids.iter().flat_map(|block| block.heights(x, y));
    let body = z - HALF_PLAYER..=z + HALF_PLAYER;
    let mut outcomes = Vec::new();
    if heights.clone().any(|height| body.contains(&height)) {
        outcomes.push("Map: the player is in a block".to_owned());
    }
    if !heights.any(|height| height < *body.start()) {
        outcomes.push("Map: there is nothing below the player".to_owned());
    }
    outcomes
}
