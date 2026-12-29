//! The models of characters: their sizes, their bones, and what shots can hit on these (docs/porting-followup.md, C-110).

use super::animations::{self, Skeleton};
use super::bytes::Bytes;
use super::index::Archive;
use super::package::Package;
use super::values::Values;
use super::{open, split, wanted};
use crate::ARCHIVE;
use geometry::space::{Point, Rotation};
use kovaaks::models::{Capsule, Figure, Found, Motions};
use simulation::arena::skins::{Frame, Joint};
use std::collections::BTreeMap;
use std::sync::Arc;

/// The class of a model with bones. The others are made of the shapes of the body, and shots never hit them.
const JOINTED: &str = "MetaSkeletalCharacterModel";

/// The class of the file of such a model.
const FILE: &str = "MetaSkeletalCharacterModelDataAsset";

/// The class of a mesh with bones.
const MESH: &str = "SkeletalMesh";

/// The class of the bodies of a mesh.
const BODIES: &str = "PhysicsAsset";

/// The class of a model whose scale is the same in all directions, and that of all others.
const EVEN: [&str; 2] = [
    "AnimeSkeletalCharacterModelBP_C",
    "DefaultSkeletalCharacterModelBP_C",
];

/// What `ModelOffsetType` says if the feet of a model are at the bottom of its character.
const FLOOR: &str = "EModelOffsetType::Floor";

/// What `CollisionEnabled` says of a capsule that shots can hit.
const SOLID: &str = "ECollisionEnabled::QueryAndPhysics";

/// What a body could say about its middle: that it is somewhere else, and that it follows another scale. No model does, and AimPort does neither.
const MIDDLES: [&str; 2] = ["COMNudge", "bUpdateMassWhenScaleChanges"];

/// What models with the same class of animations, class of models and skeleton share.
type Shared = Result<Arc<Motions>, String>;

/// Reads models one after the other.
struct Reader<'a> {
    /// The archive that they are in.
    archive: &'a mut Archive,
    /// What moves those that have been read, by the paths of their classes of animations and their classes of models.
    shared: BTreeMap<[String; 2], Shared>,
}

/// Reads all models that have bones.
pub fn read(archive: &mut Archive) -> Found {
    let mut models = BTreeMap::new();
    let mut reader = Reader {
        archive,
        shared: BTreeMap::new(),
    };
    for pack in &ARCHIVE.packs {
        for path in listed(reader.archive, pack)? {
            let file = open(reader.archive, &path)?;
            if file.all_of(JOINTED).next().is_some() {
                let describe = |reason| format!("{path}: {reason}");
                let model = file.only(JOINTED).map_err(describe)?.values;
                let name = wanted(model.text("Name"), "Name").map_err(describe)?;
                models.insert(name, reader.figure(&file, &model));
            }
        }
    }
    Ok(models)
}

/// Returns the paths of the files of all models in a list.
pub fn listed(archive: &mut Archive, pack: &str) -> Result<Vec<String>, String> {
    let list = open(archive, pack)?;
    let describe = |reason| format!("{pack}: {reason}");
    let models = list
        .only("CharacterModelPackDataAsset")
        .and_then(|pack| pack.values.objects("Models"));
    let files = models
        .map_err(describe)?
        .into_iter()
        .map(|model| list.file_of(model).map(str::to_owned));
    let files: Option<Vec<_>> = files.collect();
    files
        .filter(|files| !files.is_empty())
        .ok_or_else(|| describe("it lists no files".to_owned()))
}

impl Reader<'_> {
    /// Reads a model by the settings in its file.
    fn figure(&mut self, file: &Package, model: &Values) -> Result<Figure, String> {
        let class = wanted(
            file.only(FILE)?.values.path("CharacterModelBlueprintClass"),
            "CharacterModelBlueprintClass",
        )?;
        let (_, class) = split(&class)?;
        if !EVEN.contains(&class) {
            return Err(format!("it has the unknown class {class}"));
        }
        let mesh = wanted(model.path(MESH), MESH)?;
        let (mesh, _) = split(&mesh)?;
        let mesh = open(self.archive, mesh)?;
        let (bounds, bones) = skeleton(&mesh)?;
        let capsules = match bodies_of(model, &mesh)? {
            Some(bodies) => capsules(&open(self.archive, &bodies)?, &bones)?,
            None => Vec::new(),
        };
        let motions = model
            .path("AnimationBlueprintClass")?
            .map(|path| self.motions(&path, class, &mesh, &bones));
        let (motions, fixed) = motions.map_or((None, Vec::new()), |(motions, fixed)| {
            (Some(motions), fixed)
        });
        let named = motions.iter().flatten().flat_map(|motions| named(motions));
        let (capsules, bones) = needed(capsules, bones, &named.collect::<Vec<_>>());
        let [pitch, yaw, roll] = wanted(model.numbers("FixupMeshRotation"), "FixupMeshRotation")?;
        Ok(Figure {
            width: wanted(model.number("MeshBodyDiameter"), "MeshBodyDiameter")?,
            height: wanted(model.number("MeshFullHeight"), "MeshFullHeight")?,
            stands: stands(model)?,
            lift: lift(model)?,
            bounds,
            turn: [roll, pitch, yaw],
            is_even: class == EVEN[0],
            fixed: fixed
                .into_iter()
                .filter(|name| bones.iter().any(|bone| bone.name == *name))
                .collect(),
            motions,
            head: model.text("HeadShotBoneName")?,
            capsules,
            bones,
        })
    }

    /// Reads what moves a model with some bones, by the path of its class of animations, its own class and its mesh. It also returns the names of
    /// the bones that keep their places meanwhile.
    fn motions(
        &mut self,
        path: &str,
        class: &str,
        mesh: &Package,
        bones: &[Joint],
    ) -> (Shared, Vec<String>) {
        let skeleton = mesh
            .only(MESH)
            .and_then(|object| Skeleton::read(self.archive, mesh, &object.values));
        let skeleton = match skeleton {
            Ok(skeleton) => skeleton,
            Err(reason) => return (Err(reason), Vec::new()),
        };
        let key = [path, class].map(str::to_owned);
        let archive = &mut *self.archive;
        let shared = self
            .shared
            .entry(key)
            .or_insert_with(|| animations::motions(archive, path, class, &skeleton).map(Arc::new));
        let shared = shared.clone().and_then(|motions| {
            let missing = named(&motions)
                .into_iter()
                .find(|name| bones.iter().all(|bone| bone.name != *name))
                .map(str::to_owned);
            missing.map_or(Ok(motions), |name| {
                Err(format!("its mesh has no bone {name}"))
            })
        });
        let fixed = bones.iter().filter(|bone| skeleton.fixes(&bone.name));
        (shared, fixed.map(|bone| bone.name.clone()).collect())
    }
}

/// Returns the names of the bones that an animation needs besides those with capsules.
fn named(motions: &Motions) -> Vec<&str> {
    let shifts = motions.shifts.iter().map(|shift| &shift.bone);
    let names = [&motions.hand, &motions.target, &motions.hold.0]
        .into_iter()
        .chain(shifts);
    names.map(String::as_str).collect()
}

/// Tells whether the feet of a model are at the bottom of its character.
fn stands(model: &Values) -> Result<bool, String> {
    match model.text("ModelOffsetType")?.as_deref() {
        None => Ok(false),
        Some(FLOOR) => Ok(true),
        Some(other) => Err(format!("it stands in an unknown way ({other})")),
    }
}

/// Returns how far a model is above the middle of its character.
fn lift(model: &Values) -> Result<f64, String> {
    let [ahead, aside, up] = model
        .numbers("FixupMeshPositionalOffset")?
        .unwrap_or_default();
    let is_inside = ahead == 0.0 && aside == 0.0;
    is_inside
        .then_some(up)
        .ok_or_else(|| "it stands beside its character".to_owned())
}

/// Returns the path of the file with the bodies of a model, or else with those of its mesh, if it has any.
fn bodies_of(model: &Values, mesh: &Package) -> Result<Option<String>, String> {
    if let Some(path) = model.path(BODIES)? {
        return split(&path).map(|(file, _)| Some(file.to_owned()));
    }
    let Some(bodies) = mesh.only(MESH)?.values.object(BODIES)? else {
        return Ok(None);
    };
    let file = mesh.file_of(bodies).map(str::to_owned);
    file.map(Some)
        .ok_or_else(|| "its bodies are in no file".to_owned())
}

/// Reads the frame around a mesh and its bones.
fn skeleton(mesh: &Package) -> Result<(Frame, Vec<Joint>), String> {
    let mut rest = mesh.only(MESH)?.rest()?;
    let bounds = bounds(&mut rest)?;
    skip_looks(&mut rest)?;
    let bones =
        joints(mesh, &mut rest).map_err(|reason| format!("the bones of its mesh: {reason}"))?;
    Ok((bounds, bones))
}

/// Reads the frame around a mesh, behind two flags for what was left out.
fn bounds(rest: &mut Bytes) -> Result<Frame, String> {
    rest.take(2)?;
    let [x, y, z, ahead, right, up, radius] = rest.floats::<7>()?.map(f64::from);
    Ok(Frame {
        middle: Point::new(x, y, z),
        half: Point::new(ahead, right, up),
        radius,
    })
}

/// Skips the materials of a mesh, which come before its bones. Each of these has an object, a name, maybe a second name, and the sizes of its
/// pictures.
fn skip_looks(rest: &mut Bytes) -> Result<(), String> {
    for _ in 0..rest.count()? {
        rest.take(4 + 8)?;
        if rest.flag()? {
            rest.take(8)?;
        }
        rest.take(4 + 4 + 4 * 4)?;
    }
    Ok(())
}

/// Reads bones: a list of their names and what they hang on, one of their places, and one of their numbers by their names.
pub fn joints(mesh: &Package, rest: &mut Bytes) -> Result<Vec<Joint>, String> {
    let count = rest.count()?;
    let mut bones = Vec::with_capacity(count);
    for index in 0..count {
        let name = mesh.name(rest)?;
        let parent = rest.signed()?;
        let parent = if index == 0 && parent == -1 {
            None
        } else {
            Some(usize::try_from(parent).unwrap_or(index))
        };
        if parent.is_some_and(|parent| parent >= index) {
            return Err(format!("{name} hangs on nothing before it"));
        }
        bones.push(Joint {
            name,
            parent,
            place: Point::default(),
            turn: Rotation::default(),
            scale: Point::default(),
        });
    }
    if rest.count()? != count {
        return Err("not each one has a place".to_owned());
    }
    for bone in &mut bones {
        let [x, y, z, w] = rest.floats()?.map(f64::from);
        bone.turn = Rotation { x, y, z, w };
        bone.place = Point::from(rest.floats()?.map(f64::from));
        bone.scale = Point::from(rest.floats()?.map(f64::from));
    }
    let numbers = rest.count()?;
    for _ in 0..numbers {
        let name = mesh.name(rest)?;
        let number = rest.number()? as usize;
        if bones.get(number).is_none_or(|bone| bone.name != name) {
            return Err(format!("{name} has two numbers"));
        }
    }
    Ok(bones)
}

/// Reads all capsules on some bones, in the order of these.
fn capsules(bodies: &Package, bones: &[Joint]) -> Result<Vec<Capsule>, String> {
    let mut all = Vec::new();
    for body in bodies.only(BODIES)?.values.objects("SkeletalBodySetups")? {
        let body = bodies.object(body)?.values;
        let name = wanted(body.text("BoneName"), "BoneName")?;
        let bone = bones.iter().position(|bone| bone.name == name);
        let bone = bone.ok_or_else(|| format!("its mesh has no bone {name}"))?;
        let own = body.inside("DefaultInstance")?;
        if own
            .iter()
            .flat_map(Values::names)
            .any(|name| MIDDLES.contains(&name))
        {
            return Err(format!("the body of {name} has its middle somewhere else"));
        }
        let shapes = wanted(body.inside("AggGeom"), "AggGeom")?;
        if let Some(other) = shapes.names().find(|shapes| *shapes != "SphylElems") {
            return Err(format!("{name} has other shapes than capsules ({other})"));
        }
        for shape in shapes.parts("SphylElems")? {
            all.push(capsule(bone, &shape).map_err(|reason| format!("{name}: {reason}"))?);
        }
    }
    all.sort_by_key(|capsule| capsule.bone);
    Ok(all)
}

/// Reads a capsule on a bone.
fn capsule(bone: usize, shape: &Values) -> Result<Capsule, String> {
    let kind = shape.text("CollisionEnabled")?;
    if kind.is_some_and(|kind| kind != SOLID) {
        return Err("one of its capsules is not solid".to_owned());
    }
    if shape.switch("bContributeToMass") == Some(false) {
        return Err("one of its capsules does not count for the middle of its body".to_owned());
    }
    let [pitch, yaw, roll] = shape.numbers("Rotation")?.unwrap_or_default();
    Ok(Capsule {
        bone,
        middle: Point::from(shape.numbers("Center")?.unwrap_or_default()),
        turn: [roll, pitch, yaw],
        radius: wanted(shape.number("Radius"), "Radius")?,
        length: wanted(shape.number("Length"), "Length")?,
    })
}

/// Leaves out all bones that neither have a name in a list nor carry a capsule, also not through others.
fn needed(
    mut capsules: Vec<Capsule>,
    bones: Vec<Joint>,
    names: &[&str],
) -> (Vec<Capsule>, Vec<Joint>) {
    let mut is_needed: Vec<_> = bones
        .iter()
        .map(|bone| names.contains(&bone.name.as_str()))
        .collect();
    for capsule in &capsules {
        is_needed[capsule.bone] = true;
    }
    for (index, bone) in bones.iter().enumerate().rev() {
        if let Some(parent) = bone.parent.filter(|_| is_needed[index]) {
            is_needed[parent] = true;
        }
    }
    let number = |index: usize| {
        is_needed[..index]
            .iter()
            .filter(|is_needed| **is_needed)
            .count()
    };
    for capsule in &mut capsules {
        capsule.bone = number(capsule.bone);
    }
    let kept = bones
        .into_iter()
        .zip(&is_needed)
        .filter(|(_, is_needed)| **is_needed);
    let kept = kept.map(|(bone, _)| Joint {
        parent: bone.parent.map(number),
        ..bone
    });
    (capsules, kept.collect())
}
