//! Tells somebody who goes on with a new scenario how its bots appear now, where that works in another way (docs/app.md, "The report").

use contracts::report::{Chapter, Note};
use contracts::scenario::map::Map;
use contracts::scenario::profiles::ClearView;

/// Says why the new map only has some of the spawn points: bots only appear where the player looks, and Aimbeast does not know that. It tells how many are left of how many.
pub(crate) fn in_view(view: &ClearView, map: &Map, [left, all]: [usize; 2]) -> Note {
    let ClearView { angle, reach, .. } = view;
    let places: usize = map.spawn_groups.iter().map(|group| group.areas.len()).sum();
    Note {
        key: "view-at-start",
        chapter: Chapter::Spawning,
        title: "Bots appear where the player looks".to_owned(),
        summary: "The map only has the spawn points that the player sees at the start, because Aimbeast does not know where the player looks.".to_owned(),
        before: vec![
            format!("If one of these places is free, a bot only appears where the player looks at that moment: up to {angle}° to each side, up and down, or farther away than {reach} cm."),
            format!("The map has {places} places where bots can appear."),
        ],
        after: vec![
            "The bots never die, so each of them only appears at the start of a run, and only the view at the start counts.".to_owned(),
            format!("The new map has {left} of {all} spawn points for bots: those that the original would take while the player looks as at the start. The others are left out."),
        ],
        differences: vec![
            "The bots appear at the same places as in the original, as long as the player looks ahead until they are there.".to_owned(),
            "If the player turns before that, the bots still appear in front of where the player looked at first.".to_owned(),
        ],
        changes: vec![
            "If you move or turn the spawn point of the player, move those of the bots too. They do not follow the view.".to_owned(),
            "If you let the bots die, they come back at these places, wherever the player looks then.".to_owned(),
            "If you want bots all around the player, add spawn points on the other sides. No setting keeps them away from there.".to_owned(),
        ],
    }
}
