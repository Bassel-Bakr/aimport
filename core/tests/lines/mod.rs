//! Measures how straight the ways of bots are.

use contracts::scene::Scene;
use geometry::space::Point;

/// Returns the places of a bot at all moments at which it is there.
fn places(track: &[f32]) -> Vec<Point> {
    let moments = track.as_chunks::<6>().0.iter().filter(|it| it[0] >= 0.0);
    let places = moments.map(|it| {
        let [x, y, z] = [it[1], it[2], it[3]].map(f64::from);
        Point::new(x, y, z)
    });
    places.collect()
}

/// Returns how far some places are at most from the straight line between the two of them that are farthest apart.
fn beside(places: &[Point]) -> f64 {
    let pairs = places
        .iter()
        .flat_map(|one| places.iter().map(move |other| (*one, *other)));
    let ends = pairs.max_by(|(one, other), (first, last)| {
        let lengths = [*other - *one, *last - *first].map(Point::length);
        lengths[0].total_cmp(&lengths[1])
    });
    let Some((one, other)) = ends else {
        return 0.0;
    };
    let along = (other - one).unit();
    let all = places.iter().map(|place| {
        let way = *place - one;
        (way - along * way.dot(along)).length()
    });
    all.fold(0.0, f64::max)
}

/// Returns how far any bot of a scene gets at most from the straight line between its two places that are farthest apart, and how often it turns around up or down. It may rest there for a while. Its first way may not count.
pub fn strays(scene: &Scene, is_later: bool) -> (f64, usize) {
    let all = scene.tracks.iter().map(|track| {
        let places = places(track);
        let ways = places.windows(2).enumerate();
        let ways = ways.filter(|(_, ends)| ends[0].z != ends[1].z);
        let ways: Vec<_> = ways
            .map(|(step, ends)| (step, ends[1].z > ends[0].z))
            .collect();
        let turns = ways.windows(2).filter(|ends| ends[0].1 != ends[1].1);
        let turns: Vec<_> = turns.map(|ends| ends[1].0).collect();
        let first = turns.first().filter(|_| is_later);
        let counted = &places[first.copied().unwrap_or_default()..];
        (beside(counted), turns.len())
    });
    all.max_by(|(one, _), (other, _)| one.total_cmp(other))
        .unwrap_or_default()
}
