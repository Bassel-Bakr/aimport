//! Tests which places a team may use.

use super::Teams;

/// `FUN_14111ab10` refuses a place if the mask of the place and the number of the team have no bit in common, and team 0 may
/// use all places.
#[test]
fn numbers_of_teams_are_masks() {
    let places = [0, 1, 2, 3, 4, 63];
    for (team, expected) in [
        ("0", [true; 6]),
        ("1", [false, true, false, true, false, true]),
        ("2", [false, false, true, true, false, true]),
        ("3", [false, true, true, true, false, true]),
        ("4", [false, false, false, false, true, true]),
    ] {
        let found = places.map(|place| Teams::of(team).may_use(Teams(place)));
        assert_eq!(found, expected, "team {team}");
    }
}
