//! Reads the blocks of a map that take away whoever touches them, or that end the run (AB_M_BOT 51143, AB_C_Trainer 65270).

use crate::common::blocks::Kind;
use crate::common::places::blocks;
use crate::file::files::Profile;
use simulation::stage::fields::Field;
use simulation::zones::doors::Trigger;

/// The block that takes away whoever touches it.
const DEADLY: Kind = Kind::corner("Kill_Block", 100.0);

/// The block that ends the run.
const LAST: Kind = Kind::corner("End_Game_Block", 100.0);

/// The lists of the blocks that the game puts into a map (`Main_GI` 57960 and 58679). They do the same in both, and in the second one, nobody sees them.
const LISTS: [&str; 2] = ["Objects", "InvisibleWalls"];

/// Returns all of these blocks. Those in old maps may do nothing to the player.
pub(super) fn fields(map: &Profile, spares_player: bool) -> Vec<Field> {
    let lists = if map.is_exact() {
        &LISTS[..]
    } else {
        &LISTS[..1]
    };
    let blocks = lists.iter().flat_map(|list| blocks(map, list));
    let fields = blocks.filter_map(|(name, place)| {
        let kind = [DEADLY, LAST].into_iter().find(|kind| kind.name == name)?;
        let (middle, size) = kind.filled(&place);
        Some(Field {
            trigger: Trigger {
                middle,
                turn: place.rotation,
                sides: size.axes().map(|side| side.abs() / 2.0),
                is_hollow: true,
            },
            ends: kind == LAST,
            spares_player,
        })
    });
    fields.collect()
}
