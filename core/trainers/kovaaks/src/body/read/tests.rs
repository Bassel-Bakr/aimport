//! Tests of the body that conversions get.

use super::*;
use crate::file::kinds::CHARACTER;

/// The game compares the name of a shape in any case (0x14119da00), and a ball is as high as it is wide. Its eyes are in the middle of its head, which sits on that.
#[test]
fn shapes_count_in_any_case() {
    for name in ["Spheroid", "spheroid"] {
        let text = [
            ("MainBBType", name),
            ("MainBBHeight", "100"),
            ("MainBBRadius", "20"),
            ("MainBBHeadRadius", "10"),
        ];
        let text = text.map(|(key, value)| (key.to_owned(), value.to_owned()));
        let profile = CHARACTER.with(&text);
        let hitbox = hitbox(&profile);
        assert_eq!((hitbox.shape, hitbox.height), (Shape::Sphere, 40.0));
        assert_eq!(Rise::read(&profile).camera(), 30.0);
    }
}
