//! The walls of a map, ready to be searched. Whoever looks for settings plays the same map many times in a row, so each thread keeps those of its last one.

use contracts::scenario::map::Map;
use geometry::solid::Surface;
use physics::obstacles::{Mesh, Obstacles};
use std::cell::RefCell;
use std::sync::{Arc, OnceLock};

thread_local! {
    /// Those of the last map that a run on this thread had.
    static LAST: RefCell<Option<Arc<Rooms>>> = const { RefCell::new(None) };
}

/// The walls of a map whose blocks have nothing behind their sides. Each kind of them is only built once somebody asks for it.
#[derive(Debug)]
pub struct Rooms {
    /// The map.
    map: Map,
    /// The meshes of its blocks.
    meshes: Vec<Option<Mesh>>,
    /// What stops characters, with everything behind its sides.
    filled: OnceLock<Obstacles>,
    /// What stops characters.
    solid: OnceLock<Obstacles>,
    /// What nobody can see or shoot through.
    screens: OnceLock<Obstacles>,
    /// The same with the zones that end the way of a ball.
    shields: OnceLock<Obstacles>,
}

impl Rooms {
    /// Returns those of a map: the last ones, if it is the same in everything.
    pub fn of(map: &Map, meshes: &[Option<Mesh>]) -> Arc<Self> {
        LAST.with_borrow_mut(|last| {
            let same = last
                .take()
                .filter(|rooms| rooms.meshes == meshes && rooms.map == *map);
            let rooms = same.unwrap_or_else(|| Arc::new(Self::new(map, meshes)));
            Arc::clone(last.insert(rooms))
        })
    }

    /// Returns those of a map of which none is built yet.
    fn new(map: &Map, meshes: &[Option<Mesh>]) -> Self {
        Self {
            map: map.clone(),
            meshes: meshes.to_vec(),
            filled: OnceLock::new(),
            solid: OnceLock::new(),
            screens: OnceLock::new(),
            shields: OnceLock::new(),
        }
    }

    /// Takes away what is behind the sides of some walls of the map.
    fn emptied(&self, walls: Obstacles, stops: fn(Surface) -> bool) -> Obstacles {
        walls.emptied(&self.map, stops, [&self.meshes, &[]])
    }

    /// Returns what stops characters, with everything behind its sides.
    pub fn filled(&self) -> &Obstacles {
        self.filled.get_or_init(|| Obstacles::of(&self.map))
    }

    /// Returns what stops characters.
    pub fn solid(&self) -> &Obstacles {
        self.solid
            .get_or_init(|| self.emptied(Obstacles::of(&self.map), Surface::stops_characters))
    }

    /// Returns what nobody can see or shoot through.
    pub fn screens(&self) -> &Obstacles {
        self.screens
            .get_or_init(|| self.emptied(Obstacles::screens(&self.map), Surface::stops_shots))
    }

    /// Returns the same with the zones that end the way of a ball.
    pub fn shields(&self) -> &Obstacles {
        self.shields
            .get_or_init(|| self.screens().clone().with_zones(&self.map))
    }
}

#[cfg(test)]
mod tests;
