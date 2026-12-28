//! Coloured shapes and many spawn points at once (docs/builder.md).

#[cfg(test)]
mod tests;

use crate::KOVAAKS;
use crate::file::objects::vector_text;
use crate::map::light;
use crate::map::pieces::{Form, Piece, Pieces, Shown, masks};
use crate::map::write::object_text;
use contracts::draft::Coat;
use geometry::space::{Point, Rotation, bounds};
use serde_json::json;

/// Reason for a shape in a map that cannot have any.
pub(super) const NO_MESHES: &str = "this map is in the old format of Reflex, which has no meshes, so a shape can only become spawn points";

/// Reason for a shape without triangles, or with corners that it does not have.
const EMPTY: &str = "this shape has no area";

/// Reason for spawn points that cannot be made.
const NO_SPAWNS: &str = "the spawn points of this map are too unusual to repeat";

/// Reason to keep the old spawn points.
const SHARED: &str = "the player and the bots are in the same team here and share their spawn points, so the old ones have to stay";

/// What stands for the mesh until the rest of its object is written.
const MESH: &str = "@mesh";

impl Pieces<'_> {
    /// Puts a shape behind all other objects, and then somewhere else if it was moved. It keeps the settings that it was
    /// made with.
    pub(crate) fn shape(
        &mut self,
        coats: &[Coat],
        place: Option<[[f64; 3]; 3]>,
        note: Option<&str>,
    ) -> Result<(), String> {
        let [roll, pitch, yaw] = place.map_or([0.0; 3], |[_, _, turn]| turn);
        self.draw(coats, Rotation::from_degrees(roll, pitch, yaw))?;
        let index = self.all.len() - 1;
        self.all[index].note = note.map(str::to_owned);
        place.map_or(Ok(()), |place| self.place(&index.to_string(), place))
    }

    /// Puts a shape that stops nothing behind all other objects, as one brush with a part for each colour. Like the cut
    /// cubes of the game, its mesh is as long as a cube, and the brush stretches it. Somebody turns it afterwards, but the light stays.
    pub(crate) fn draw(&mut self, coats: &[Coat], turn: Rotation) -> Result<(), &'static str> {
        if !self.is_open || matches!(self.form, Form::Reflex) {
            return Err(NO_MESHES);
        }
        let is_whole = |coat: &Coat| {
            let mut corners = coat.triangles.iter().flatten();
            let is_lit = [0, coat.corners.len()].contains(&coat.light.len());
            is_lit && !coat.triangles.is_empty() && corners.all(|index| *index < coat.corners.len())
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
        let colours = coats.iter();
        let colours = colours.map(|coat| (coat.colour.as_str(), !coat.light.is_empty()));
        let paints = self.paint(&colours.collect::<Vec<_>>())?;
        let paints = paints.iter();
        let paints = paints.map(|it| json!({"group": it.group, "surface": it.surface}));
        let object = json!({
            "location": vector_text(low * (1.0 / self.scale)),
            "materialSets": paints.collect::<Vec<_>>(),
            "mesh": "Cube",
            "name": "DefaultNoCollision",
            "procedural": MESH,
            "rotation": vector_text(Point::default()),
            "scale": vector_text(Point::new(1.0, 1.0, 1.0) * (longest / self.scale / KOVAAKS.file_json.length)),
            "type": "brush",
        });
        let shrink = KOVAAKS.file_json.length / (self.scale * longest);
        let sections = coats.iter().map(|coat| section(coat, low, shrink, turn));
        let mesh = format!("[\r\n{}\r\n]", sections.collect::<Vec<_>>().join(",\r\n"));
        self.push(object_text(&object).replace(&format!("\"{MESH}\""), &mesh));
        Ok(())
    }

    /// Puts spawn points for bots at some places, which take over everything else from the first one that the map has. It
    /// knows the numbers of the teams of the player and of a bot. They can replace the old ones of the same characters.
    pub(crate) fn spread(
        &mut self,
        places: &[[f64; 3]],
        teams: [&str; 2],
        is_only: bool,
    ) -> Result<(), String> {
        let masks = masks(teams);
        let mut all = self.all.iter();
        let first = all.find(|piece| self.form.serves(&piece.text, masks[1]));
        let first = first.map(|piece| piece.text.clone());
        if is_only {
            self.retire(first.as_deref(), masks)?;
        }
        for middle in places {
            match &first {
                Some(first) => self.repeat(first, *middle)?,
                None => self.add("bots", *middle, teams)?,
            }
        }
        Ok(())
    }

    /// Takes the spawn points of bots out of the map that are for the same characters as the first one. Those that the
    /// player uses too are only for the player then.
    fn retire(&mut self, first: Option<&str>, [player, bots]: [u32; 2]) -> Result<(), String> {
        if player & bots != 0 {
            return Err(SHARED.to_owned());
        }
        let form = self.form;
        let guests = first.and_then(|first| form.guests(first, bots));
        for piece in std::mem::take(&mut self.all) {
            let own = form.guests(&piece.text, bots);
            if own.is_none() || guests.is_some() && own != guests {
                self.all.push(piece);
                continue;
            }
            if let Some(text) = form.spare(&piece.text, player, bots) {
                self.all.push(Piece {
                    gap: piece.gap.clone(),
                    text,
                    change: self.change,
                    ..Piece::default()
                });
            }
            self.old.push((self.change, piece));
        }
        Ok(())
    }

    /// Puts a copy of an object with this text somewhere, behind all others.
    fn repeat(&mut self, text: &str, middle: [f64; 3]) -> Result<(), String> {
        let shown = self.form.read(text, self.scale, self.unplaced);
        let Shown { body, .. } = shown.ok_or(NO_SPAWNS)?;
        let old = body.item(String::new(), "spawn", String::new(), self.scale);
        let place = body.put([middle, old.size, old.turn], self.scale)?;
        let text = self.form.put(text, &body, &place);
        self.push(text.ok_or(NO_SPAWNS)?);
        Ok(())
    }
}

/// Writes the part of a mesh with one colour in few lines, seen from a corner of the whole shape. A long file makes each
/// restart of a run hitch.
fn section(coat: &Coat, low: Point, shrink: f64, turn: Rotation) -> String {
    let indices: Vec<_> = coat
        .triangles
        .iter()
        .flatten()
        .map(usize::to_string)
        .collect();
    let indices = indices
        .chunks(KOVAAKS.map_pieces_shapes.line)
        .map(|line| line.join(","));
    let normals = if coat.light.is_empty() {
        normals(coat)
    } else {
        let back = turn.inverse();
        let angles = coat.light.iter();
        angles.map(|angle| back.apply(light::way(*angle))).collect()
    };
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
