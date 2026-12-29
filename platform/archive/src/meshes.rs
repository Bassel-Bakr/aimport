//! The bodies of the meshes of brushes and props (docs/porting-followup.md, C-113).

use super::bytes::Bytes;
use super::index::Archive;
use super::package::Package;
use super::values::Values;
use super::{open, shapes};
use crate::ARCHIVE;
use geometry::space::{Point, Rotation};
use kovaaks::prepared::{Cuboid, Hull, Name, Prepared};
use std::collections::HashMap;

/// The class of a table, which has a row for each brush or prop.
const TABLE: &str = "DataTable";

/// The class of the bodies of a mesh.
const BODIES: &str = "BodySetup";

/// What `CollisionTraceFlag` says if everything meets the triangles of a mesh.
const HOLLOW: &str = "CTF_UseComplexAsSimple";

/// What `CollisionEnabled` says of a part that stops something.
const SOLID: &str = "ECollisionEnabled::QueryAndPhysics";

/// The name of the format of the prepared bodies.
const FORMAT: &str = "PhysXPC";

/// The flag of a pack of bytes that follows its head at once.
const INLINE: u32 = 0x40;

/// The name of the list of the boxes of a mesh.
const BOXES: &str = "BoxElems";

/// The name of the list of its convex bodies.
const HULLS: &str = "ConvexElems";

/// The names of all meshes.
#[derive(Debug)]
pub struct Shelf {
    /// The paths of the meshes of all brushes, by their names in small letters.
    brushes: HashMap<String, String>,
    /// The paths of those of all props.
    props: HashMap<String, String>,
}

/// Returns a setting that has to be there.
fn wanted<T>(value: Result<Option<T>, String>, name: &str) -> Result<T, String> {
    value?.ok_or_else(|| format!("{name} is missing"))
}

impl Shelf {
    /// Reads the names of all meshes in an archive.
    pub fn open(archive: &mut Archive) -> Result<Self, String> {
        let mut list = |tables: &[String]| {
            let mut all = HashMap::new();
            for table in tables {
                let rows = open(archive, table).and_then(|file| rows(&file));
                all.extend(rows.map_err(|reason| format!("{table}: {reason}"))?);
            }
            Ok::<_, String>(all)
        };
        let (brushes, props) = (list(&ARCHIVE.brushes)?, list(&ARCHIVE.props)?);
        Ok(Self { brushes, props })
    }

    /// Reads what is prepared of a mesh in the archive with these names.
    pub fn read(&self, archive: &mut Archive, name: &Name) -> Result<Prepared, String> {
        let (list, name) = match name {
            Name::Brush(name) => (&self.brushes, name),
            Name::Prop(name) => (&self.props, name),
        };
        let path = list
            .get(&name.to_lowercase())
            .ok_or_else(|| format!("the game has no mesh \"{name}\""))?;
        let file = open(archive, path)?;
        bodies(&file).map_err(|reason| format!("{name}: {reason}"))
    }

    /// Returns the names of all meshes.
    pub fn names(&self) -> Vec<Name> {
        let brushes = self.brushes.keys().cloned().map(Name::Brush);
        brushes
            .chain(self.props.keys().cloned().map(Name::Prop))
            .collect()
    }
}

/// Reads which mesh each row of a table has, by the name of that in small letters. A row without one is left out.
fn rows(file: &Package) -> Result<Vec<(String, String)>, String> {
    let mut rest = file.only(TABLE)?.rest()?;
    let mut all = Vec::new();
    for _ in 0..rest.count()? {
        let name = file.name(&mut rest)?;
        let row = Values::read(file, &mut rest)?;
        let mesh = row
            .object("StaticMesh")
            .map_err(|reason| format!("{name}: {reason}"))?;
        all.extend(
            mesh.and_then(|mesh| file.file_of(mesh))
                .map(|path| (name.to_lowercase(), path.to_owned())),
        );
    }
    Ok(all)
}

/// Reads the bodies of a mesh.
pub fn bodies(file: &Package) -> Result<Prepared, String> {
    let body = file.only(BODIES)?;
    let is_hollow = match body.values.text("CollisionTraceFlag")?.as_deref() {
        None => false,
        Some(HOLLOW) => true,
        Some(other) => return Err(format!("it stops things in an unknown way ({other})")),
    };
    if body
        .values
        .names()
        .any(|name| name == "bDoubleSidedGeometry")
    {
        return Err("its triangles work from both sides".to_owned());
    }
    let shapes = body.values.inside("AggGeom")?;
    if let Some(other) = shapes
        .iter()
        .flat_map(Values::names)
        .find(|shapes| ![BOXES, HULLS].contains(shapes))
    {
        return Err(format!(
            "it has other shapes than boxes and convex bodies ({other})"
        ));
    }
    let parts = |name: &str| {
        shapes
            .as_ref()
            .map_or_else(|| Ok(Vec::new()), |shapes| shapes.parts(name))
    };
    let mut rest = body.rest()?;
    let mut pack = unpack(file, &mut rest)?;
    let convex = parts(HULLS)?;
    convex.iter().try_for_each(is_solid)?;
    let hulls = hulls(&mut pack)?;
    if !is_hollow && hulls.len() != convex.len() {
        return Err(format!(
            "{} of its {} bodies are prepared",
            hulls.len(),
            convex.len()
        ));
    }
    let prepared = Prepared {
        boxes: parts(BOXES)?.iter().map(cuboid).collect::<Result<_, _>>()?,
        hulls,
        net: shapes::net(&mut pack)?,
        is_hollow,
    };
    for _ in 0..3 {
        if pack.number()? != 0 {
            return Err(
                "its prepared bodies have the places of pictures, which AimPort does not know"
                    .to_owned(),
            );
        }
    }
    (pack.left() == 0)
        .then_some(prepared)
        .ok_or_else(|| "its prepared bodies have more in them than AimPort knows".to_owned())
}

/// Returns the pack with the prepared bodies of a mesh. A number that names them, two flags, the number of formats and the name of the only one are
/// before it, and then its own head: its flags, its size twice and its place.
fn unpack<'a>(file: &Package, rest: &mut Bytes<'a>) -> Result<Bytes<'a>, String> {
    rest.take(16)?;
    if !(rest.flag()? && rest.flag()?) || rest.number()? != 1 || file.name(rest)? != FORMAT {
        return Err("its bodies are not prepared for the library that AimPort knows".to_owned());
    }
    let flags = rest.number()?;
    let sizes = [rest.number()?, rest.number()?];
    rest.long()?;
    if flags & INLINE == 0 || sizes[0] != sizes[1] {
        return Err(format!(
            "its prepared bodies are packed in an unknown way ({flags:#x})"
        ));
    }
    let mut pack = Bytes::new(rest.take(sizes[0] as usize)?);
    (pack.byte()? == 1)
        .then_some(pack)
        .ok_or_else(|| "its prepared bodies are for another kind of computer".to_owned())
}

/// Reads the full bodies in a pack, and each one again mirrored. A mesh whose triangles count for everything has none. After them comes one list of
/// triangles.
fn hulls(pack: &mut Bytes) -> Result<Vec<[Hull; 2]>, String> {
    let [count, mirrored, nets] =
        [pack.number()?, pack.number()?, pack.number()?].map(|count| count as usize);
    if count != mirrored || nets != 1 || count > pack.left() {
        return Err(format!(
            "it has {count} bodies, {mirrored} mirrored ones and {nets} lists of triangles"
        ));
    }
    let mut all = (0..2 * count)
        .map(|_| hull(pack))
        .collect::<Result<Vec<_>, _>>()?;
    let mirrored = all.split_off(count);
    Ok(all
        .into_iter()
        .zip(mirrored)
        .map(|(own, mirrored)| [own, mirrored])
        .collect())
}

/// Reads a full body with the flag before it that says whether it could be prepared.
fn hull(pack: &mut Bytes) -> Result<Hull, String> {
    if pack.byte()? == 0 {
        return Err("one of its bodies could not be prepared".to_owned());
    }
    shapes::hull(pack)
}

/// Makes sure that a shape of a mesh stops everything.
fn is_solid(shape: &Values) -> Result<(), String> {
    let kind = shape.text("CollisionEnabled")?;
    let is_solid = kind.is_none_or(|kind| kind == SOLID);
    is_solid
        .then_some(())
        .ok_or_else(|| "one of its shapes is not solid".to_owned())
}

/// Reads a box.
fn cuboid(shape: &Values) -> Result<Cuboid, String> {
    is_solid(shape)?;
    let [pitch, yaw, roll] = shape.numbers("Rotation")?.unwrap_or_default();
    Ok(Cuboid {
        middle: Point::from(shape.numbers("Center")?.unwrap_or_default()),
        turn: Rotation::from_degrees(roll, pitch, yaw),
        size: Point::new(
            wanted(shape.number("X"), "X")?,
            wanted(shape.number("Y"), "Y")?,
            wanted(shape.number("Z"), "Z")?,
        ),
    })
}
