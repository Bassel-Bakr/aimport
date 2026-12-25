//! What is known about the meshes and paths that somebody has put into a map (docs/builder.md).

#[cfg(test)]
mod tests;

use crate::map::colours::Colours;
use crate::map::pieces::shapes::NO_MESHES;
use crate::map::pieces::{Form, Piece, Pieces, UNUSUAL, labels, objects};
use serde::{Deserialize, Serialize};

/// Reason for items that no shape can replace.
const NO_WALL: &str = "a shape can only replace a block that somebody sees";

/// The settings of a shape, and which mesh of the map it is.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Mark {
    /// The position of the mesh among all objects.
    at: usize,
    /// Count of its corners or of its text labels, which tells whether it is still the same.
    corners: usize,
    /// The settings, as the page has written them.
    note: String,
}

impl Pieces<'_> {
    /// Remembers which meshes have settings. Those that are no longer where they were have none.
    pub(crate) fn annotate(&mut self, marks: Vec<Mark>) {
        for Mark { at, corners, note } in marks {
            let piece = self.all.get_mut(at);
            if let Some(piece) = piece.filter(|piece| corners_of(&piece.text) == corners) {
                piece.note = Some(note);
            }
        }
    }

    /// Returns the settings of all meshes that have some.
    pub(crate) fn marks(&self) -> Vec<Mark> {
        let pieces = self.all.iter().enumerate();
        let marks = pieces.filter_map(|(at, piece)| {
            let note = piece.note.clone()?;
            let corners = corners_of(&piece.text);
            Some(Mark { at, corners, note })
        });
        marks.collect()
    }

    /// Takes away all that a change has put into the map, but no copies of it, and brings back what it has taken out.
    pub(crate) fn take_back(&mut self, change: usize) {
        let stays = |piece: &Piece| piece.is_copy || piece.change != Some(change);
        self.all.retain(stays);
        let old = std::mem::take(&mut self.old).into_iter();
        let old = old.filter(|(_, piece)| stays(piece));
        let (back, old): (Vec<_>, Vec<_>) = old.partition(|(by, _)| *by == Some(change));
        self.old = old;
        for (_, piece) in back {
            self.append_piece(piece);
        }
    }

    /// Makes room for a shape in place of a block. What stops bodies and shots still does, but nobody sees it.
    pub(crate) fn hide(&mut self, id: &str) -> Result<(), String> {
        if matches!(self.form, Form::Reflex) {
            return Err(NO_MESHES.to_owned());
        }
        let (index, _) = self.find(id)?;
        let text = &self.all[index].text;
        if !objects::says(text, "type", "brush") {
            return Err(NO_WALL.to_owned());
        }
        if objects::says(text, "name", "DefaultNoCollision") {
            self.all.remove(index);
            return Ok(());
        }
        let [bodies, shots] = ["Clip", "WeaponClip"].map(|name| objects::rename(text, name));
        self.all[index].text = bodies.ok_or(UNUSUAL)?;
        self.push(shots.ok_or(UNUSUAL)?);
        Ok(())
    }
}

/// Counts the corners of the mesh of an object, or its text labels.
fn corners_of(text: &str) -> usize {
    if let Some(mesh) = labels::mesh(text) {
        return mesh.labels;
    }
    objects::mesh(text, &Colours::default()).map_or(0, |(mesh, _)| mesh.corners)
}
