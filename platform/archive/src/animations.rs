//! What moves the models: the classes of animations with their sequences and blend spaces, the skeletons, and where weapons are in the hands
//! (docs/porting-followup.md, C-111).

use super::index::Archive;
use super::models::joints;
use super::package::Package;
use super::values::Values;
use super::{open, sequences, split, wanted};
use crate::ARCHIVE;
use geometry::space::{Point, Rotation};
use kovaaks::models::{Grid, Grip, Motions, Shift};
use simulation::arena::skins::{Bone, Joint};
use simulation::poses::sequences::Sequence;
use simulation::poses::spaces::{Axis, Corner};
use std::collections::BTreeMap;
use std::sync::Arc;

/// The class of a blend space.
const GRID: &str = "BlendSpace";

/// The class of a skeleton.
const SKELETON: &str = "Skeleton";

/// The class of a place on a bone that has a name.
const SOCKET: &str = "SkeletalMeshSocket";

/// The class of such a place on a mesh without bones.
const SPOT: &str = "StaticMeshSocket";

/// The class of a table.
const TABLE: &str = "DataTable";

/// How the name of the object begins that has the nodes of an animation.
const NODES: &str = "Default__";

/// The node that lets a hand reach for something.
const REACH: &str = "AnimGraphNode_TwoBoneIK";

/// How the names of the nodes begin that move a bone.
const SHIFT: &str = "AnimGraphNode_ModifyBone";

/// The name of the place that carries the weapon.
const HOLD: &str = "HoldRight";

/// The name of the place on a weapon that the other hand reaches.
const HANDLE: &str = "LeftGrip";

/// What the skeleton says of a bone whose place comes from the sequences, and of one that keeps its own.
const MODES: [&str; 2] = [
    "EBoneTranslationRetargetingMode::Animation",
    "EBoneTranslationRetargetingMode::Skeleton",
];

/// What a node says that sees a bone from the model.
const WHOLE: &str = "BCS_ComponentSpace";

/// What a node does with a part of a bone: nothing, put its own in the place of it, or add its own to it.
const DEEDS: [&str; 3] = ["BMM_Ignore", "BMM_Replace", "BMM_Additive"];

/// The skeleton that several models can share.
pub struct Skeleton {
    /// The path of its file.
    path: String,
    /// Its bones.
    bones: Vec<Joint>,
    /// Whether each of them keeps the place that it has in a model.
    is_fixed: Vec<bool>,
    /// The bone that carries the weapon, and where this is on it.
    hold: (String, Bone),
}

impl Skeleton {
    /// Reads the skeleton that an object of a file names.
    pub fn read(archive: &mut Archive, file: &Package, values: &Values) -> Result<Self, String> {
        let path = skeleton_of(file, values)?;
        let file = open(archive, &path)?;
        let (bones, is_fixed) = bones(&file).map_err(|reason| format!("{path}: {reason}"))?;
        let hold = hold(&file).map_err(|reason| format!("{path}: {reason}"))?;
        Ok(Self {
            path,
            bones,
            is_fixed,
            hold,
        })
    }

    /// Tells whether a bone keeps the place that it has in a model.
    pub fn fixes(&self, name: &str) -> bool {
        let mut bones = self.bones.iter().zip(&self.is_fixed);
        bones.any(|(bone, is_fixed)| *is_fixed && bone.name == name)
    }
}

/// Returns the path of the skeleton that an object names.
fn skeleton_of(file: &Package, values: &Values) -> Result<String, String> {
    let skeleton = wanted(values.object(SKELETON), SKELETON)?;
    let path = file.file_of(skeleton).map(str::to_owned);
    path.ok_or_else(|| "its skeleton is in no file".to_owned())
}

/// Reads the bones of a skeleton, and which of them keep their places.
fn bones(file: &Package) -> Result<(Vec<Joint>, Vec<bool>), String> {
    let skeleton = file.only(SKELETON)?;
    let bones = joints(file, &mut skeleton.rest()?)?;
    let modes = skeleton.values.parts("BoneTree")?;
    let is_fixed = modes.iter().map(|bone| {
        let mode = wanted(
            bone.text("TranslationRetargetingMode"),
            "TranslationRetargetingMode",
        )?;
        let index = MODES.iter().position(|known| *known == mode);
        index
            .map(|index| index == 1)
            .ok_or_else(|| format!("a bone gets its place in an unknown way ({mode})"))
    });
    let is_fixed = is_fixed.collect::<Result<Vec<_>, _>>()?;
    let is_whole = is_fixed.len() == bones.len();
    is_whole
        .then_some((bones, is_fixed))
        .ok_or_else(|| "not each bone says where its place is from".to_owned())
}

/// Finds the bone that carries the weapon, and where this is on it. What the file does not say changes nothing (0x142f7c8e0).
fn hold(file: &Package) -> Result<(String, Bone), String> {
    for socket in file.all_of(SOCKET) {
        let socket = file.object(socket)?.values;
        if socket.text("SocketName")?.as_deref() == Some(HOLD) {
            let [pitch, yaw, roll] = socket.numbers("RelativeRotation")?.unwrap_or_default();
            let bone = Bone {
                place: Point::from(socket.numbers("RelativeLocation")?.unwrap_or_default()),
                turn: Rotation::from_degrees(roll, pitch, yaw),
                scale: Point::from(socket.numbers("RelativeScale")?.unwrap_or([1.0; 3])),
            };
            return Ok((wanted(socket.text("BoneName"), "BoneName")?, bone));
        }
    }
    Err(format!("{HOLD} is missing"))
}

/// Reads a class of animations by its path, with everything that it plays, and the weapons of the class of a model.
pub fn motions(
    archive: &mut Archive,
    path: &str,
    model: &str,
    skeleton: &Skeleton,
) -> Result<Motions, String> {
    let (path, class) = split(path)?;
    let file = open(archive, path)?;
    let nodes = file.begins(NODES)?.values;
    let reach = wanted(nodes.inside(REACH), REACH)?;
    let target = wanted(reach.inside("EffectorTarget"), "EffectorTarget")?;
    let shifts = nodes.names().filter(|name| name.starts_with(SHIFT));
    let shifts = shifts.map(|name| {
        shift(&wanted(nodes.inside(name), name)?).map_err(|reason| format!("{name}: {reason}"))
    });
    let mut paths = file.foreign_of(sequences::CLASS);
    let mut grids = BTreeMap::new();
    for path in file.foreign_of(GRID) {
        let file = open(archive, &path)?;
        paths.extend(file.foreign_of(sequences::CLASS));
        grids.insert(
            name_of(&path).to_owned(),
            grid(&file).map_err(|reason| format!("{path}: {reason}"))?,
        );
    }
    let mut all = BTreeMap::new();
    for path in paths {
        if !all.contains_key(name_of(&path)) {
            let file = open(archive, &path)?;
            all.insert(
                name_of(&path).to_owned(),
                Arc::new(sequence(&file, skeleton).map_err(|reason| format!("{path}: {reason}"))?),
            );
        }
    }
    Ok(Motions {
        class: class.to_owned(),
        sequences: all,
        grids,
        hand: named(&reach, "IKBone")?,
        target: named(&target, "BoneReference")?,
        shifts: shifts.collect::<Result<_, _>>()?,
        hold: skeleton.hold.clone(),
        weapons: weapons(archive, model)?,
        bare: grip(archive, &ARCHIVE.bare)?,
    })
}

/// Returns the last part of a path.
fn name_of(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

/// Reads a sequence, which has to be for a skeleton.
fn sequence(file: &Package, skeleton: &Skeleton) -> Result<Sequence, String> {
    let own = skeleton_of(file, &file.only(sequences::CLASS)?.values)?;
    if own != skeleton.path {
        return Err("it is for another skeleton".to_owned());
    }
    let bones: Vec<_> = skeleton
        .bones
        .iter()
        .map(|bone| bone.name.as_str())
        .collect();
    sequences::read(file, &bones)
}

/// Returns the name of the bone in a setting.
fn named(node: &Values, name: &str) -> Result<String, String> {
    wanted(
        wanted(node.inside(name), name)?.text("BoneName"),
        "BoneName",
    )
}

/// Reads a node that moves a bone. It has to give the bone a new place, and may turn it further, both seen from the model.
fn shift(node: &Values) -> Result<Shift, String> {
    let text = |name| wanted(node.text(name), name);
    let [none, instead, more] = DEEDS;
    let [place, turn, scale] = [
        text("TranslationMode")?,
        text("RotationMode")?,
        text("ScaleMode")?,
    ];
    let turns = turn == more && text("RotationSpace")? == WHOLE;
    if place != instead
        || text("TranslationSpace")? != WHOLE
        || !turns && turn != none
        || scale != none
    {
        return Err(format!(
            "it moves its bone in an unknown way ({place}, {turn}, {scale})"
        ));
    }
    let [pitch, yaw, roll] = if turns {
        wanted(node.numbers("Rotation"), "Rotation")?
    } else {
        [0.0; 3]
    };
    Ok(Shift {
        bone: named(node, "BoneToModify")?,
        place: Point::from(wanted(node.numbers("Translation"), "Translation")?),
        turn: [roll, pitch, yaw],
    })
}

/// Reads a blend space. AimPort knows none that is smooth or scales its sequences.
fn grid(file: &Package) -> Result<Grid, String> {
    let values = file.only(GRID)?.values;
    let known = [
        "BlendParameters",
        "BlendParameters[1]",
        "GridSamples",
        "SampleData",
        SKELETON,
    ];
    if let Some(other) = values.names().find(|name| !known.contains(name)) {
        return Err(format!("it has the unknown setting {other}"));
    }
    let samples = values.parts("SampleData")?;
    let samples = samples.iter().map(|sample| {
        let sequence = wanted(sample.object("Animation"), "Animation")?;
        let path = file
            .file_of(sequence)
            .ok_or("one of its sequences is in no file")?;
        Ok((
            name_of(path).to_owned(),
            wanted(sample.number("RateScale"), "RateScale")?,
        ))
    });
    let samples = samples.collect::<Result<Vec<_>, String>>()?;
    let corners = values.parts("GridSamples")?;
    let corners = corners.iter().map(|corner| {
        let part = |index| part(corner, index, samples.len());
        Ok([part(0)?, part(1)?, part(2)?])
    });
    let corners = corners.collect::<Result<Vec<Corner>, String>>()?;
    let axes = [
        axis(&values, "BlendParameters")?,
        axis(&values, "BlendParameters[1]")?,
    ];
    let [across, along] = axes.map(|axis| axis.parts.saturating_add(1));
    if across.checked_mul(along) != Some(corners.len()) {
        return Err("its axes are for another number of corners".to_owned());
    }
    Ok(Grid {
        axes,
        corners,
        sequences: samples,
    })
}

/// Returns the number of a sequence at a corner, and how much there is of it, if there is one. There are only so many. All parts of a corner but
/// the first one have their number in brackets.
fn part(corner: &Values, index: usize, count: usize) -> Result<Option<(usize, f64)>, String> {
    let name = |name: &str| {
        if index == 0 {
            name.to_owned()
        } else {
            format!("{name}[{index}]")
        }
    };
    let [number, weight] = [name("Indices"), name("Weights")];
    let sequence = wanted(corner.whole(&number), &number)?;
    if sequence == -1 {
        return Ok(None);
    }
    let sequence = usize::try_from(sequence)
        .ok()
        .filter(|sequence| *sequence < count);
    let sequence = sequence.ok_or("a corner has a sequence that is not there")?;
    Ok(Some((sequence, wanted(corner.number(&weight), &weight)?)))
}

/// Reads an axis of a blend space. What it does not say is as the program of the game sets it first (0x142a810e0).
fn axis(values: &Values, name: &str) -> Result<Axis, String> {
    let axis = wanted(values.inside(name), name)?;
    let usual = &ARCHIVE.axis;
    let [least, most] = usual.ends;
    let parts = axis.whole("GridNum")?.unwrap_or(usual.parts);
    Ok(Axis {
        ends: [
            axis.number("Min")?.unwrap_or(least),
            axis.number("Max")?.unwrap_or(most),
        ],
        parts: usize::try_from(parts).map_err(|_| format!("{name} has fewer than no parts"))?,
    })
}

/// Reads where all weapons are in the hands of the models of a class.
fn weapons(archive: &mut Archive, model: &str) -> Result<BTreeMap<String, Grip>, String> {
    let path = ARCHIVE
        .tables
        .get(model)
        .ok_or_else(|| format!("nobody knows the weapons of {model}"))?;
    let table = open(archive, path)?;
    let mut grips = BTreeMap::new();
    for (name, weapon) in rows(&table).map_err(|reason| format!("{path}: {reason}"))? {
        let mesh = ARCHIVE
            .meshes
            .get(&name)
            .ok_or_else(|| format!("{path}: nobody knows the weapon {name}"))?;
        let place = grip(archive, mesh)?;
        grips.insert(name, Grip { weapon, place });
    }
    Ok(grips)
}

/// Reads the rows of a table, each with its name and with one place that has a turn and a scale.
fn rows(table: &Package) -> Result<Vec<(String, Bone)>, String> {
    let mut rest = table.only(TABLE)?.rest()?;
    let rows = (0..rest.count()?).map(|_| {
        let name = table.name(&mut rest)?;
        let row = Values::read(table, &mut rest)?;
        let place = row
            .names()
            .next()
            .map_or(Ok(None), |only| row.inside(only))?;
        let place = place.ok_or_else(|| format!("{name} has no place"))?;
        let [x, y, z, w] = wanted(place.numbers("Rotation"), "Rotation")?;
        let bone = Bone {
            place: Point::from(wanted(place.numbers("Translation"), "Translation")?),
            turn: Rotation { x, y, z, w },
            scale: Point::from(wanted(place.numbers("Scale3D"), "Scale3D")?),
        };
        Ok((name, bone))
    });
    rows.collect()
}

/// Reads the place that the other hand reaches on the weapon with a path.
fn grip(archive: &mut Archive, mesh: &str) -> Result<Point, String> {
    let file = open(archive, mesh)?;
    handle(&file).map_err(|reason| format!("{mesh}: {reason}"))
}

/// Finds the place on a weapon that the other hand reaches.
fn handle(mesh: &Package) -> Result<Point, String> {
    for spot in mesh.all_of(SPOT) {
        let spot = mesh.object(spot)?.values;
        if spot.text("SocketName")?.as_deref() == Some(HANDLE) {
            return Ok(Point::from(
                spot.numbers("RelativeLocation")?.unwrap_or_default(),
            ));
        }
    }
    Err(format!("{HANDLE} is missing"))
}
