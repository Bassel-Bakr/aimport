//! Follows the teleporters of an Aimbeast map in which bots appear, in the way of the game (docs/porting-followup.md, C-041 and C-080). One takes a bot that touches it to one of its ways
//! out, in turn (`Teleporter` 1761 to 2227) or at random (690 to 722), and that may be in the next teleporter.

use std::collections::BTreeSet;

use super::aimbeast::{Records, Transform};
use super::space::{Vector, add, length, sub};
use super::world::Place;
use aimbeast::file::format::{Tag, TagValue};

/// The corners of the box of a teleporter that notices bodies, before its scale.
const BOX: [Vector; 2] = [[-7.5, -50.0, 0.0], [7.5, 50.0, 200.0]];

/// Where its arrow is, which moves with its scale.
const ARROW: Vector = [10.0, 0.0, 100.0];

/// Where somebody gets out of it, seen from its arrow.
const EXIT: Vector = [40.0, 0.0, -30.0];

/// A teleporter.
struct Portal {
    /// Where it is.
    at: Transform,
    /// The numbers of its ways out.
    outs: BTreeSet<i32>,
}

impl Portal {
    /// Reads one from its fields.
    fn read(tags: &[Tag]) -> Option<Self> {
        let field = |start: &str| {
            let mut tags = tags.iter();
            tags.find(|tag| tag.name.to_string().starts_with(start))
                .map(|tag| &tag.value)
        };
        let Some(TagValue::Transform(place)) = field("Transform") else {
            return None;
        };
        let outs = match field("OutIDs") {
            Some(TagValue::Opaque { body, .. }) => {
                let (numbers, _) = body.get(4..).unwrap_or_default().as_chunks::<4>();
                numbers.iter().copied().map(i32::from_le_bytes).collect()
            }
            _ => BTreeSet::new(),
        };
        Some(Self {
            at: Transform::read(place),
            outs,
        })
    }

    /// Tells whether a ball touches it.
    fn is_touched(&self, middle: Vector, radius: f64) -> bool {
        let own = self.at.turn.undo(sub(middle, self.at.place));
        let gap = [0, 1, 2].map(|axis| {
            let [low, high] = BOX.map(|corner| corner[axis] * self.at.scale[axis]);
            own[axis] - own[axis].clamp(low, high)
        });
        length(gap) <= radius
    }

    /// Returns where somebody gets out of it.
    fn exit(&self) -> Vector {
        let arrow = [0, 1, 2].map(|axis| ARROW[axis] * self.at.scale[axis]);
        add(self.at.place, self.at.turn.apply(add(arrow, EXIT)))
    }
}

/// All teleporters of a map, whose numbers are their places in the list from 1 on.
pub(super) struct Portals(Vec<Portal>);

impl Portals {
    /// Reads those of a map.
    pub(super) fn read(map: &Records) -> Self {
        let elements = map.elements("Teleporters").iter();
        Self(elements.filter_map(|tags| Portal::read(tags)).collect())
    }

    /// Returns where a ball that appears at some places is in the end, or nothing if it does not touch a teleporter at each of them, and the teleporters on these ways.
    pub(super) fn follow(
        &self,
        places: &[Place],
        radius: f64,
    ) -> Option<(Vec<Place>, BTreeSet<usize>)> {
        let mut ends = Vec::new();
        let mut used = BTreeSet::new();
        for place in places {
            let first = self.touched(place.middle, radius, None)?;
            let mut passed = vec![first];
            self.leave(first, radius, &mut passed, &mut ends);
            let outs = passed.iter().flat_map(|index| &self.0[*index].outs);
            used.extend(outs.filter_map(|out| usize::try_from(out - 1).ok()));
            used.extend(passed);
        }
        let ends: Vec<_> = ends.into_iter().map(Place::point).collect();
        (!ends.is_empty()).then_some((ends, used))
    }

    /// Returns how many there are.
    pub(super) fn count(&self) -> usize {
        self.0.len()
    }

    /// Returns the number in the list of a teleporter that a ball touches, but not of the one out of which it comes.
    fn touched(&self, middle: Vector, radius: f64, from: Option<usize>) -> Option<usize> {
        let mut portals = self.0.iter().enumerate();
        let found = portals.find(|(index, portal)| {
            Some(*index) != from && !portal.outs.is_empty() && portal.is_touched(middle, radius)
        });
        found.map(|(index, _)| index)
    }

    /// Adds the places to which one leads in the end. Nobody goes through one twice.
    fn leave(&self, index: usize, radius: f64, passed: &mut Vec<usize>, ends: &mut Vec<Vector>) {
        for out in &self.0[index].outs {
            let number = usize::try_from(out - 1).unwrap_or(usize::MAX);
            let Some(portal) = self.0.get(number) else {
                continue;
            };
            let exit = portal.exit();
            match self.touched(exit, radius, Some(number)) {
                Some(next) if !passed.contains(&next) => {
                    passed.push(next);
                    self.leave(next, radius, passed, ends);
                }
                Some(_) => {}
                None => ends.push(exit),
            }
        }
    }
}
