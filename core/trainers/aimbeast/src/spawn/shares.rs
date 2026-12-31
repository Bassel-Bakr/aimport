//! Deals spawn points out to places, so that no two of them have one in common (docs/porting-followup.md, C-125).

#[cfg(test)]
mod tests;

use geometry::space::Point;

/// The spawn points of some places.
pub(crate) struct Offer<'a> {
    /// The numbers of the points that each place can have, in their order.
    own: &'a [Vec<usize>],
    /// Where all points are.
    points: &'a [Point],
    /// For each point, the number of the first one at the same place.
    spots: Vec<usize>,
}

impl<'a> Offer<'a> {
    /// Takes the points that each place can have, by their numbers in a list.
    pub fn new(own: &'a [Vec<usize>], points: &'a [Point]) -> Self {
        let spot = |(number, point): (usize, &Point)| {
            let first = points.iter().position(|it| it == point);
            first.unwrap_or(number)
        };
        Self {
            own,
            points,
            spots: points.iter().enumerate().map(spot).collect(),
        }
    }

    /// Returns one point for each place, so that as many as possible have one that no other place has. The first places do not lose theirs to later ones.
    pub fn matched(&self) -> Vec<Option<usize>> {
        let mut owners = vec![None; self.points.len()];
        for place in 0..self.own.len() {
            let mut seen = vec![false; self.points.len()];
            self.seat(place, &mut owners, &mut seen);
        }
        let point = |place: usize| {
            let mut own = self.own[place].iter().copied();
            own.find(|point| owners[self.spots[*point]] == Some(place))
        };
        (0..self.own.len()).map(point).collect()
    }

    /// Finds a point for a place, for which others may have to take another one. Tells whether there is one.
    fn seat(&self, place: usize, owners: &mut [Option<usize>], seen: &mut [bool]) -> bool {
        self.own[place].iter().any(|point| {
            let spot = self.spots[*point];
            let is_new = !std::mem::replace(&mut seen[spot], true);
            let is_free = is_new && owners[spot].is_none_or(|owner| self.seat(owner, owners, seen));
            if is_free {
                owners[spot] = Some(place);
            }
            is_free
        })
    }

    /// Returns the first point for each place in turn that is far enough from those of the places before it.
    fn in_turn(&self, apart: f64) -> Vec<Option<usize>> {
        let mut taken: Vec<Option<usize>> = Vec::new();
        for own in self.own {
            let is_free = |point: &usize| {
                let mut others = taken.iter().flatten();
                others.all(|other| !self.is_near(*point, *other, apart))
            };
            let next = own.iter().copied().find(is_free);
            taken.push(next);
        }
        taken
    }

    /// Tells whether two points are at the same place or closer than a distance.
    fn is_near(&self, one: usize, other: usize, apart: f64) -> bool {
        self.spots[one] == self.spots[other]
            || (self.points[one] - self.points[other]).length() < apart
    }

    /// Returns the points of each place. Those of different places are never at the same place, and as far apart as the first of some distances says that leaves nobody without one. What is left goes to the place that has the fewest. A place gets
    /// none if there are too few.
    pub fn deal(&self, distances: &[f64]) -> Vec<Vec<usize>> {
        let mut tries = distances.iter().map(|apart| (self.in_turn(*apart), *apart));
        let found = tries.find(|(firsts, _)| firsts.iter().all(Option::is_some));
        let (firsts, apart) = found.unwrap_or_else(|| (self.matched(), 0.0));
        let mut shares: Vec<Vec<usize>> = firsts.iter().map(|it| Vec::from_iter(*it)).collect();
        for point in 0..self.points.len() {
            if shares.iter().flatten().any(|taken| *taken == point) {
                continue;
            }
            let mut wanted: Vec<_> = (0..shares.len())
                .filter(|place| self.own[*place].binary_search(&point).is_ok())
                .collect();
            wanted.sort_by_key(|place| shares[*place].len());
            let fits = |place: &usize| {
                let others = shares
                    .iter()
                    .enumerate()
                    .filter(|(other, _)| other != place);
                let mut others = others.flat_map(|(_, share)| share);
                others.all(|other| !self.is_near(point, *other, apart))
            };
            if let Some(place) = wanted.into_iter().find(fits) {
                shares[place].push(point);
            }
        }
        shares
    }
}
