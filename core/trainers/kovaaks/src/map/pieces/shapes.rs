//! Coloured shapes and many spawn points at once (docs/builder.md).

#[cfg(test)]
mod tests;

use crate::common::teams::Teams;
use crate::file::json::LENGTH;
use crate::file::objects::vector_text;
use crate::map::pieces::{Form, Pieces, Shown};
use crate::map::write::object_text;
use contracts::draft::Coat;
use geometry::space::{Point, bounds};
use serde_json::json;

/// Reason for a shape in a map that cannot have any.
const NO_MESHES: &str = "this map is in the old format of Reflex, which has no meshes, so a shape can only become spawn points";

/// Reason for a shape without triangles, or with corners that it does not have.
const EMPTY: &str = "this shape has no area";

/// Reason for spawn points that cannot be made.
const NO_SPAWNS: &str = "the spawn points of this map are too unusual to repeat";

/// Most indices in a line of the file.
const LINE: usize = 60;

/// What stands for the mesh until the rest of its object is written.
const MESH: &str = "@mesh";

impl Pieces<'_> {
    /// Puts a shape that stops nothing behind all other objects, as one brush with a part for each colour. Like the cut
    /// cubes of the game, its mesh is as long as a cube, and the brush stretches it.
    pub(crate) fn draw(&mut self, coats: &[Coat]) -> Result<(), &'static str> {
        if !self.is_open || matches!(self.form, Form::Reflex) {
            return Err(NO_MESHES);
        }
        let is_whole = |coat: &Coat| {
            let mut corners = coat.triangles.iter().flatten();
            !coat.triangles.is_empty() && corners.all(|index| *index < coat.corners.len())
        };
        if coats.is_empty() || !coats.iter().all(is_whole) {
            return Err(EMPTY);
        }
        let corners = coats.iter().flat_map(|coat| &coat.corners);
        let corners: Vec<_> = corners.copied().map(Point::from).collect();
        let (low, high) = bounds(&corners);
        let longest = (high - low).axes().into_iter().fold(0.0, f64::max);
        if longest <= 0.0 {
            return Err(EMPTY);
        }
        let colours: Vec<_> = coats.iter().map(|coat| coat.colour.as_str()).collect();
        let paints = self.paint(&colours)?;
        let paints = paints.iter();
        let paints = paints.map(|it| json!({"group": it.group, "surface": it.surface}));
        let object = json!({
            "location": vector_text(low * (1.0 / self.scale)),
            "materialSets": paints.collect::<Vec<_>>(),
            "mesh": "Cube",
            "name": "DefaultNoCollision",
            "procedural": MESH,
            "rotation": vector_text(Point::default()),
            "scale": vector_text(Point::new(1.0, 1.0, 1.0) * (longest / self.scale / LENGTH)),
            "type": "brush",
        });
        let shrink = LENGTH / (self.scale * longest);
        let sections = coats.iter().map(|coat| section(coat, low, shrink));
        let mesh = format!("[\r\n{}\r\n]", sections.collect::<Vec<_>>().join(",\r\n"));
        self.push(object_text(&object).replace(&format!("\"{MESH}\""), &mesh));
        Ok(())
    }

    /// Puts spawn points for bots at some places, which take over everything else from the first one that the map has. It
    /// knows the numbers of the teams of the player and of a bot.
    pub(crate) fn spread(&mut self, places: &[[f64; 3]], teams: [&str; 2]) -> Result<(), String> {
        let team = match Teams::of(teams[1]).0 {
            0 => 0b10,
            team => team,
        };
        let mut all = self.all.iter();
        let first = all.position(|piece| self.form.serves(&piece.text, team));
        for middle in places {
            match first {
                Some(first) => self.repeat(first, *middle)?,
                None => self.add("bots", *middle, teams)?,
            }
        }
        Ok(())
    }

    /// Puts a copy of the object with a number somewhere, behind all others.
    fn repeat(&mut self, index: usize, middle: [f64; 3]) -> Result<(), String> {
        let (_, Shown { body, .. }) = self.find(&index.to_string())?;
        let old = body.item(String::new(), "spawn", String::new(), self.scale);
        let place = body.put([middle, old.size, old.turn], self.scale)?;
        let text = self.form.put(&self.all[index].text, &body, &place);
        self.push(text.ok_or(NO_SPAWNS)?);
        Ok(())
    }
}

/// Writes the part of a mesh with one colour in few lines, seen from a corner of the whole shape. A long file makes each
/// restart of a run hitch.
fn section(coat: &Coat, low: Point, shrink: f64) -> String {
    let indices: Vec<_> = coat
        .triangles
        .iter()
        .flatten()
        .map(usize::to_string)
        .collect();
    let indices = indices.chunks(LINE).map(|line| line.join(","));
    let normals = normals(coat);
    let vertices = coat.corners.iter().zip(normals).map(|(corner, normal)| {
        let place = (Point::from(*corner) - low) * shrink;
        let [place, normal] = [place, normal].map(short);
        format!(r#"{{"location":"{place}","normal":"{normal}"}}"#)
    });
    format!(
        "{{\"indices\":[\r\n{}\r\n],\"vertices\":[\r\n{}\r\n]}}",
        indices.collect::<Vec<_>>().join(",\r\n"),
        vertices.collect::<Vec<_>>().join(",\r\n")
    )
}

/// Writes a vector with four decimals.
fn short(vector: Point) -> String {
    let [x, y, z] = vector.axes().map(|it| format!("{:.4}", it + 0.0));
    format!("{x}, {y}, {z}")
}

/// Returns the direction out of the shape at each corner: against (b − a) × (c − a) of its triangles.
fn normals(coat: &Coat) -> Vec<Point> {
    let mut normals = vec![Point::default(); coat.corners.len()];
    for triangle in &coat.triangles {
        let [a, b, c] = triangle.map(|index| Point::from(coat.corners[index]));
        let out = (c - a).cross(b - a);
        for index in triangle {
            normals[*index] = normals[*index] + out;
        }
    }
    normals.into_iter().map(Point::unit).collect()
}
