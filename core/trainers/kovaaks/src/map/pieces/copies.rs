//! Puts copies of an object at many places (docs/builder.md).

#[cfg(test)]
mod tests;

use crate::map::pieces::{NOTHING, Piece, Pieces};
use contracts::draft::Model;

impl Pieces<'_> {
    /// Remembers what a change copies, so that a later one can copy the same. It knows the numbers of the teams of the
    /// player and of a bot.
    pub(crate) fn learn(&mut self, of: &Model, teams: [&str; 2]) -> Result<(), String> {
        let text = match of {
            Model::Item(id) => {
                let (index, _) = self.find(id)?;
                self.all[index].text.clone()
            }
            Model::Kind(kind) => self.novelty(kind, teams)?,
            Model::Change(change) => self.model(Some(*change)).ok_or(NOTHING)?.to_owned(),
        };
        let piece = Piece {
            text,
            ..Piece::default()
        };
        self.models.push((self.change, piece));
        Ok(())
    }

    /// Returns the text of what a change has copied.
    fn model(&self, change: Option<usize>) -> Option<&str> {
        let mut models = self.models.iter();
        let (_, piece) = models.find(|(by, _)| *by == change)?;
        Some(&piece.text)
    }

    /// Puts copies of what this change copies behind all others, each with its middle, its size and its turn.
    pub(crate) fn multiply(&mut self, places: &[[[f64; 3]; 3]]) -> Result<(), String> {
        let model = self.model(self.change).ok_or(NOTHING)?.to_owned();
        for place in places {
            let index = self.push(self.apart(model.clone()));
            self.place(&index.to_string(), *place)?;
        }
        Ok(())
    }
}
