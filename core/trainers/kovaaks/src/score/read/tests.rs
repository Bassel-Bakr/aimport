//! Tests for the rules of the score that are read.

use super::*;
use crate::file::format::Document;
use crate::file::header;

/// Points for a direct hit in the air in the file of the test.
const GAIN: f64 = 10.0;

/// Points that such a hit takes away in it.
const LOSS: f64 = 3.0;

/// Returns the part of the score for some direct hits in the air, as the game adds it up (`FUN_141423c70`): it counts
/// the same hits for the gain and for the loss.
fn game_score(hits: f64) -> f64 {
    hits * GAIN - hits * LOSS
}

/// The player's own direct hits in the air give the gain without the loss, and none on the player takes points away.
#[test]
fn midair_hits_give_and_take_points() {
    let text = format!(
        "ScorePerMidairDirect={GAIN:.1}\nScoreLossPerMidairDirected={LOSS:.1}\n[Map Data]\nreflex map version 8"
    );
    let document = Document::parse(&text).expect("the text is valid");
    let top = header::read(&document);
    let found = points(&top, None).per_midair_direct;
    for hits in [0.0, 1.0, 4.0] {
        assert_eq!(found.value * hits, game_score(hits));
    }
    assert_eq!(found.sources.len(), 2);
    assert_eq!(losses(&top, false), Losses::default());
}
