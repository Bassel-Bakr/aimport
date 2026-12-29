//! The uneven blocks of the map editor. Their meshes are fields of heights above a flat base, of which everybody meets the triangles (docs/app.md).
//! No meshes of the game are in this project, so the lists in `constants/aimbeast/grounds.json` are empty, and the blocks are boxes until somebody
//! fills them.

use crate::common::meshes::parts;
use crate::common::places;
use crate::file::files::Profile;
use constants::Numbers;
use geometry::mesh::{Part, Placement};
use geometry::space::Point;
use serde::Deserialize;
use std::collections::BTreeMap;

/// What a scene says that has such a block without heights.
const BOXED: &str =
    "Blocks with uneven ground (SM_Terrain_4x4) are played as flat boxes, 1 m high.";

/// The lists of blocks in a map that stop somebody.
const LISTS: [&str; 2] = ["Objects", "InvisibleWalls"];

/// The heights of all these blocks.
static GROUNDS: Numbers<BTreeMap<String, Ground>> = Numbers::new("aimbeast/grounds");

/// A flat side, by its corners. Seen from outside, they turn to the left on paper, where x leads to the right and y up.
type Side = Vec<Point>;

/// The heights of an uneven block. They stand in a square, from the lowest place forward to the highest, and for each of these from the lowest place to the
/// right to the highest.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct Ground {
    /// The heights above the base, in centimetres.
    heights: Vec<f64>,
    /// Whether each cell between four of them, in the same order, is cut between its other two corners, and not from the lowest to the highest place.
    turned: Vec<bool>,
}

impl Ground {
    /// Returns how many heights are beside each other, if there are any and both lists fit together.
    fn count(&self) -> Option<usize> {
        let count = self.heights.len().isqrt();
        let is_square = count > 1 && count * count == self.heights.len();
        (is_square && self.turned.len() == (count - 1) * (count - 1)).then_some(count)
    }

    /// Returns all its sides between the lowest and the highest corner of the block, whose base is as low as the first one.
    fn sides(&self, [low, high]: [Point; 2]) -> Option<Vec<[Point; 3]>> {
        let count = self.count()?;
        let last = count - 1;
        let share =
            |from: f64, to: f64, index: usize| from + (to - from) * index as f64 / last as f64;
        let place = |x: usize, y: usize, height: f64| {
            Point::new(
                share(low.x, high.x, x),
                share(low.y, high.y, y),
                low.z + height,
            )
        };
        let top = |[x, y]: [usize; 2]| place(x, y, self.heights[x * count + y]);
        let base = |[x, y]: [usize; 2]| place(x, y, 0.0);
        let cells = (0..last * last).flat_map(|cell| {
            let [x, y] = [cell / last, cell % last];
            let around = [[x, y], [x + 1, y], [x + 1, y + 1], [x, y + 1]].map(top);
            cut(around, self.turned[cell])
        });
        let around = [[0, 0], [last, 0], [last, last], [0, last]];
        let walls = (0..4).flat_map(|index| {
            let [from, to] = [around[index], around[(index + 1) % 4]];
            cut([base(from), base(to), top(to), top(from)], false)
        });
        let [one, two, three, four] = around.map(base);
        let floor = cut([one, four, three, two], false);
        Some(cells.chain(walls).chain(floor).collect())
    }
}

/// Cuts a side with four corners into two triangles, from its first corner to the third or between the others.
fn cut([one, two, three, four]: [Point; 4], is_turned: bool) -> [[Point; 3]; 2] {
    if is_turned {
        [[one, two, four], [two, three, four]]
    } else {
        [[one, two, three], [one, three, four]]
    }
}

/// Reads the heights of all these blocks.
pub(crate) fn load() {
    GROUNDS.load();
}

/// Tells whether the triangles of a block are known.
pub(crate) fn is_known(kind: &str) -> bool {
    GROUNDS
        .get(kind)
        .is_some_and(|ground| ground.count().is_some())
}

/// Returns the sides of a block that is somewhere, if its triangles are known.
fn sides(kind: &str, place: &Placement) -> Option<Vec<Side>> {
    let ends = parts(kind)?.first().map(Part::ends)?;
    let sides = GROUNDS.get(kind)?.sides(ends)?.into_iter();
    let is_mirrored = place.scale.axes().iter().product::<f64>() < 0.0;
    let sides = sides.map(|mut corners| {
        if is_mirrored {
            corners.reverse();
        }
        corners
            .map(|corner| place.position + place.rotation.apply(corner.scaled(place.scale)))
            .to_vec()
    });
    Some(sides.collect())
}

/// Returns the sides of all such blocks in a map whose triangles are known.
pub(crate) fn all(map: &Profile) -> Vec<Vec<Side>> {
    let blocks = LISTS.iter().flat_map(|list| places::blocks(map, list));
    blocks
        .filter_map(|(kind, place)| sides(&kind, &place))
        .collect()
}

/// Says what of a map is played in another way because heights are missing.
pub(crate) fn unplayed(map: &Profile) -> Option<String> {
    let mut blocks = LISTS.iter().flat_map(|list| places::blocks(map, list));
    let is_boxed = blocks.any(|(kind, _)| GROUNDS.contains_key(&kind) && !is_known(&kind));
    is_boxed.then(|| BOXED.to_owned())
}
