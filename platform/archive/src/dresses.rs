//! The meshes of the models that are made of the shapes of the body (docs/porting-followup.md, C-114).

use super::index::Archive;
use super::models::listed;
use super::values::Values;
use super::{meshes, open, split, wanted};
use crate::ARCHIVE;
use geometry::space::{Point, Rotation};
use kovaaks::dresses::Found;
use kovaaks::prepared::Cuboid;
use simulation::SIMULATION;
use simulation::arena::bodies::{Cloth, Dress};
use std::collections::BTreeMap;

/// The class of a model that is made of the shapes.
const SHAPED: &str = "MetaStaticCharacterModel";

/// The name of the model whose file does not say one.
const NAMELESS: &str = "None";

/// Reads the meshes of all models that are made of the shapes.
pub fn read(archive: &mut Archive) -> Found {
    let mut dresses = BTreeMap::new();
    for pack in &ARCHIVE.packs {
        for path in listed(archive, pack)? {
            let file = open(archive, &path)?;
            if file.all_of(SHAPED).next().is_some() {
                let describe = |reason| format!("{path}: {reason}");
                let model = file.only(SHAPED).map_err(describe)?.values;
                let name = model.text("Name").map_err(describe)?;
                dresses.insert(
                    name.unwrap_or_else(|| NAMELESS.to_owned()),
                    dress(archive, &model),
                );
            }
        }
    }
    Ok(dresses)
}

/// Reads all meshes of a model. The game puts the mesh for the head of a box on its body, and that for its body on its head.
fn dress(archive: &mut Archive, model: &Values) -> Result<Dress, String> {
    let mut part =
        |name: &str| cloth(archive, model, name).map_err(|reason| format!("{name}: {reason}"));
    Ok(Dress {
        block: [part("CubeHead")?, part("CubeBody")?],
        ball: [part("SphereBody")?, part("SphereHead")?],
        cylinder: [
            part("CylinderBody")?,
            part("CylinderHead")?,
            part("CylinderTop")?,
            part("CylinderBottom")?,
        ],
    })
}

/// Reads the mesh for a part of a model, unless its body is the usual box.
fn cloth(archive: &mut Archive, model: &Values, part: &str) -> Result<Option<Cloth>, String> {
    let name = format!("{part}Mesh");
    let path = wanted(model.path(&name), &name)?;
    let file = open(archive, split(&path)?.0)?;
    let mut prepared = meshes::bodies(&file)?;
    if prepared.is_hollow || prepared.boxes.len() + prepared.hulls.len() != 1 {
        return Err("its body is not made of one shape".to_owned());
    }
    if let Some([hull, _]) = prepared.hulls.pop() {
        let cloth = Cloth::new(hull, turn(model, part)?);
        return cloth
            .map(Some)
            .ok_or_else(|| "its body has too many corners".to_owned());
    }
    let is_usual = prepared.boxes.iter().all(is_usual);
    is_usual
        .then_some(None)
        .ok_or_else(|| "its box is not like the usual one".to_owned())
}

/// Tells whether a box is like that of the usual mesh.
fn is_usual(own: &Cuboid) -> bool {
    let length = SIMULATION.arena_bodies.mesh;
    let size = Point::new(length, length, length);
    own.middle == Point::default() && own.turn == Rotation::default() && own.size == size
}

/// Reads how the mesh for a part of a model is turned. The game replaces its place and its scale later.
fn turn(model: &Values, part: &str) -> Result<Rotation, String> {
    let Some(offset) = model.inside(&format!("{part}Offset"))? else {
        return Ok(Rotation::default());
    };
    if let Some(other) = offset.names().find(|name| *name != "Rotation") {
        return Err(format!("it is moved in an unknown way ({other})"));
    }
    let [x, y, z, w] = wanted(offset.numbers("Rotation"), "Rotation")?;
    Ok(Rotation { x, y, z, w })
}
