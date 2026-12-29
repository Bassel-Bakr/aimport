//! Tests for sizes.

use super::*;

/// Returns a bot that gets twice as large in 1 s, then six times as large in 2 s, and goes back in 4 s.
fn growth(end: End) -> Growth {
    Growth {
        sizes: [1.0, 2.0, 6.0],
        times: [1.0, 2.0, 4.0],
        end,
    }
}

/// Returns the size of such a bot after some numbers of frames, each of 1/64 s so that no sum is rounded, and what it asks for until then.
fn sizes<const N: usize>(end: End, after: [usize; N]) -> ([f64; N], Vec<(Ask, f64)>) {
    let growth = growth(end);
    let mut sizes = Sizes::default();
    let mut size = sizes.begin(&growth);
    let (mut all, mut asked) = (vec![size], Vec::new());
    for _ in 0..after[N - 1] {
        asked.extend(sizes.step(&growth, 1.0 / 64.0, |now| size = now));
        all.push(size);
    }
    (after.map(|frame| all[frame]), asked)
}

/// A bot goes through its sizes evenly. A time line only ends beyond its time (0x143079cb0), so a frame after that, and the next one already has all of that frame.
/// So each change takes exactly its time: half of them are over after 32, 64 + 64 and 64 + 128 + 128 frames.
#[test]
fn sizes_follow_each_other() {
    let (found, asked) = sizes(End::Stays, [0, 32, 64, 128, 192, 320, 448, 449, 600]);
    assert_eq!(found, [1.0, 1.5, 2.0, 4.0, 6.0, 3.5, 1.0, 1.0, 1.0]);
    assert!(asked.is_empty());
}

/// A bot can begin anew after all its sizes, in the same frame in which the last one ends.
#[test]
fn sizes_can_repeat() {
    let (found, _) = sizes(End::Repeats, [448, 448 + 32, 448 + 128, 448 + 320]);
    assert_eq!(found, [1.0, 1.5, 4.0, 3.5]);
}

/// A bot can go the same way back, each change as fast as before, and then begins anew. The time line of the last change has already run in the frame that turns it
/// around, and that of the first one in the frame that begins anew, so both of these begin a frame later.
#[test]
fn sizes_can_go_back() {
    let back = 449;
    let anew = back + 448 + 1;
    let (found, _) = sizes(
        End::Returns,
        [
            back,
            back + 128,
            back + 256,
            back + 320,
            back + 416,
            back + 448,
            anew,
            anew + 32,
        ],
    );
    assert_eq!(found, [1.0, 3.5, 6.0, 4.0, 1.5, 1.0, 1.0, 1.5]);
}

/// A bot can ask for something once after all its sizes, and keeps the last one.
#[test]
fn sizes_can_end_with_a_wish() {
    let (found, asked) = sizes(End::Asks(Ask::Points, 5.0), [448, 449, 600]);
    assert_eq!(found, [1.0; 3]);
    assert_eq!(asked, [(Ask::Points, 5.0)]);
}
