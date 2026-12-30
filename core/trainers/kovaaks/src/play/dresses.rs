//! The meshes of the models that are made of the shapes of the body, such as `None` (docs/porting-followup.md, C-114). They are content of the game,
//! so they are not in AimPort. A program that can read the installed game offers them with [`offer`]. Without that, shots hit the usual shapes.

use crate::common::installed::is_closed;
use constants::Numbers;
use serde::Deserialize;
use simulation::arena::bodies::{Dress, Trim, Worn};
use std::collections::BTreeMap;
use std::fmt;
use std::sync::OnceLock;

/// All meshes by the names of the models that have them, or why they cannot be read. Of a single model, something can be missing too.
pub type Found = Result<BTreeMap<String, Result<Dress, String>>, String>;

/// What the program of the game says about these models.
static DRESSES: Numbers<Dresses> = Numbers::new("kovaaks/dresses");

/// Finds the meshes if somebody can.
static FINDER: OnceLock<Finder> = OnceLock::new();

/// What has been found.
static FOUND: OnceLock<Found> = OnceLock::new();

/// Finds the meshes in the files of the game.
struct Finder(Box<dyn Fn() -> Found + Send + Sync>);

/// What holds for all models that are made of the shapes.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Dresses {
    /// The model of a character that names no other one.
    usual: String,
    /// The other models that are made of the shapes.
    others: Vec<String>,
    /// The one whose meshes are larger than the usual ones.
    larger: Larger,
}

/// A model whose meshes are larger than the usual ones, so that the program makes them smaller again.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Larger {
    /// Its name (0x141073510).
    name: String,
    /// By how much balls and heads get smaller, and the body of a cylinder to its sides (0x143de2d8c).
    round: f64,
    /// By how much the body of a cylinder gets lower (0x143de2d88).
    high: f64,
}

/// Writes only what it is.
impl fmt::Debug for Finder {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Finder")
    }
}

/// Reads what the program of the game says about these models.
pub(crate) fn load() {
    DRESSES.load();
}

/// Offers something that finds the meshes. It is asked once, as soon as a scenario is played. Only the first offer counts.
pub fn offer(finder: impl Fn() -> Found + Send + Sync + 'static) {
    FINDER.get_or_init(|| Finder(Box::new(finder)));
}

/// Tells whether a model is made of the shapes.
pub(super) fn is_made_of_shapes(name: &str) -> bool {
    let mut names = DRESSES.others.iter().chain([&DRESSES.usual]);
    names.any(|own| own.eq_ignore_ascii_case(name))
}

/// Returns the meshes of a model that is made of the shapes, if somebody knows them.
pub(super) fn of(name: &str) -> Option<Worn> {
    if is_closed() || !is_made_of_shapes(name) {
        return None;
    }
    let found = FOUND.get_or_init(look).as_ref().ok()?;
    let (_, dress) = found
        .iter()
        .find(|(own, _)| own.eq_ignore_ascii_case(name))?;
    dress.as_ref().ok().map(Worn::new)
}

/// Returns why shots hit the usual shapes of a model that has other ones, or an empty text if nobody can look for these.
pub(super) fn trouble(name: &str) -> Option<String> {
    let is_other = DRESSES
        .others
        .iter()
        .any(|own| own.eq_ignore_ascii_case(name));
    if !is_other || of(name).is_some() {
        return None;
    }
    if is_closed() || FINDER.get().is_none() {
        return Some(String::new());
    }
    let reason = match FOUND.get_or_init(look) {
        Err(reason) => reason.clone(),
        Ok(found) => match found.iter().find(|(own, _)| own.eq_ignore_ascii_case(name)) {
            Some((own, dress)) => {
                format!("{own}: {}", dress.as_ref().err().map_or("", String::as_str))
            }
            None => format!("there is no model \"{name}\""),
        },
    };
    Some(reason)
}

/// Returns the meshes that each profile gives the shapes first, if somebody knows them. Those of a model with bones stay as they are after that.
pub(super) fn usual() -> Option<Worn> {
    of(&DRESSES.usual)
}

/// Returns how much smaller the program makes the meshes of a model, if they are larger than the usual ones and somebody knows them.
pub(super) fn trim(name: &str) -> Option<Trim> {
    let Larger {
        name: own,
        round,
        high,
    } = &DRESSES.larger;
    let is_larger = own.eq_ignore_ascii_case(name) && of(name).is_some();
    is_larger.then_some(Trim {
        round: *round,
        high: *high,
    })
}

/// Looks for the meshes.
fn look() -> Found {
    let finder = FINDER.get().ok_or_else(String::new)?;
    (finder.0)()
}
