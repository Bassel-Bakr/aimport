//! What the files of the game have prepared of the meshes of its brushes and props (docs/porting-followup.md, C-111). It is content of the game, so it
//! is not in AimPort. A program that can read the installed game offers it with [`offer`]. Without that, the bodies are those that AimPort builds.

use crate::common::installed::is_closed;
pub use physics::obstacles::{Cuboid, Flat, Hull, Net, Prepared};
use std::collections::BTreeMap;
use std::fmt;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

/// Finds the meshes if somebody can.
static FINDER: OnceLock<Finder> = OnceLock::new();

/// All meshes that somebody has asked for until now, or why they cannot be read.
static FOUND: Mutex<BTreeMap<Name, Result<Arc<Prepared>, String>>> = Mutex::new(BTreeMap::new());

/// What is prepared of a mesh, or why that cannot be read.
pub type Found = Result<Prepared, String>;

/// Finds a mesh in the files of the game.
struct Finder(Box<dyn Fn(&Name) -> Found + Send + Sync>);

/// How a map names a mesh.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Name {
    /// The mesh of a brush.
    Brush(String),
    /// The mesh of a prop.
    Prop(String),
}

/// Writes only what it is.
impl fmt::Debug for Finder {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Finder")
    }
}

/// Offers something that finds the meshes. It is asked once for each of them, as soon as a scenario that is played needs it. Only the first offer
/// counts.
pub fn offer(finder: impl Fn(&Name) -> Found + Send + Sync + 'static) {
    FINDER.get_or_init(|| Finder(Box::new(finder)));
}

/// Returns what is prepared of a mesh, or why that is not known. If nobody can look for it, there is no reason either.
pub(crate) fn find(name: &Name) -> Result<Arc<Prepared>, Option<String>> {
    let finder = FINDER.get().filter(|_| !is_closed()).ok_or(None)?;
    let mut found = FOUND.lock().unwrap_or_else(PoisonError::into_inner);
    let own = found
        .entry(name.clone())
        .or_insert_with(|| (finder.0)(name).map(Arc::new));
    own.clone().map_err(Some)
}
