//! A genetic search for numbers with the lowest cost (differential evolution).
//!
//! Each generation draws all its children first, then judges them on several threads, and then
//! compares them with their parents in their order. So the result does not depend on the number of
//! threads.

use std::num::NonZero;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;

use super::dice::Dice;

/// Seed of the search.
const SEED: u64 = 1;

/// Number of people in the first generation that are close to the first one.
const RELATIVES: usize = 9;

/// How far the genes of the relatives are from those of the first one.
const NEAR: [f64; 2] = [0.75, 1.25];

/// Number of the best people of which a child gets one as its model.
const MODELS: usize = 6;

/// How far a child moves towards its model, and by how much of the difference of two others.
const STRENGTH: [f64; 2] = [0.4, 0.9];

/// Share of the genes of a child that change.
const CHANGES: [f64; 2] = [0.4, 1.0];

/// Number of cores that are left free for others.
const FREE_CORES: usize = 2;

/// The numbers that are searched.
pub type Genes<const N: usize> = [f64; N];

/// How large a search is.
#[derive(Debug, Clone, Copy)]
pub struct Size {
    /// Number of people in each generation.
    pub people: usize,
    /// Number of generations after the first one.
    pub generations: usize,
}

/// One try.
#[derive(Debug, Clone, Copy)]
struct Person<const N: usize> {
    /// Its numbers.
    genes: Genes<N>,
    /// Its cost in a first part of the test, and in all of it.
    costs: [f64; 2],
}

/// Searches for the numbers with the lowest cost, and returns all people of the last generation
/// with the best ones first. The first person has the numbers to start from, and all others stay
/// inside the limits. A number whose limits are equal never changes.
///
/// The judge returns the cost in a first part of the test, and in all of it. It also gets the cost
/// in the first part that a person has to beat, so it can skip the rest for a hopeless one.
pub fn search<const N: usize>(
    start: &Genes<N>,
    limits: &[[f64; 2]; N],
    size: Size,
    judge: impl Fn(&Genes<N>, f64) -> [f64; 2] + Sync,
) -> Vec<Genes<N>> {
    let mut dice = Dice(SEED);
    let first =
        (0..size.people).map(|index| (founder(index, start, limits, &mut dice), f64::INFINITY));
    let mut people = judge_all(&first.collect::<Vec<_>>(), &judge);
    for _ in 0..size.generations {
        let ranking = rank(&people);
        let children = (0..people.len()).map(|index| {
            let genes = child(index, &people, &ranking, limits, &mut dice);
            (genes, people[index].costs[0])
        });
        let children = judge_all(&children.collect::<Vec<_>>(), &judge);
        for (parent, child) in people.iter_mut().zip(children) {
            if child.costs[1] < parent.costs[1] {
                *parent = child;
            }
        }
    }
    rank(&people)
        .into_iter()
        .map(|index| people[index].genes)
        .collect()
}

/// Returns the places of all people with the best ones first.
fn rank<const N: usize>(people: &[Person<N>]) -> Vec<usize> {
    let mut places: Vec<_> = (0..people.len()).collect();
    places.sort_by(|one, two| people[*one].costs[1].total_cmp(&people[*two].costs[1]));
    places
}

/// Returns the genes of somebody in the first generation: the start, one of its relatives, or
/// somebody from anywhere inside the limits.
fn founder<const N: usize>(
    index: usize,
    start: &Genes<N>,
    limits: &[[f64; 2]; N],
    dice: &mut Dice,
) -> Genes<N> {
    std::array::from_fn(|gene| match index {
        0 => start[gene],
        1..=RELATIVES => {
            let [low, high] = limits[gene];
            (start[gene] * dice.span(NEAR)).clamp(low, high)
        }
        _ => dice.span(limits[gene]),
    })
}

/// Returns the genes of a child, which has one parent, one of the best people as its model, and
/// differs from both like two others do from each other.
fn child<const N: usize>(
    parent: usize,
    people: &[Person<N>],
    ranking: &[usize],
    limits: &[[f64; 2]; N],
    dice: &mut Dice,
) -> Genes<N> {
    let [strength, share] = [dice.span(STRENGTH), dice.span(CHANGES)];
    let [one, two] = [0; 2].map(|_| people[dice.pick(people.len())].genes);
    let model = people[ranking[dice.pick(MODELS.min(ranking.len()))]].genes;
    let old = people[parent].genes;
    std::array::from_fn(|gene| {
        if dice.roll() >= share {
            return old[gene];
        }
        let [low, high] = limits[gene];
        let step = model[gene] - old[gene] + one[gene] - two[gene];
        (old[gene] + strength * step).clamp(low, high)
    })
}

/// Judges people with the costs that they have to beat, and returns them in the same order.
fn judge_all<const N: usize>(
    people: &[(Genes<N>, f64)],
    judge: &(impl Fn(&Genes<N>, f64) -> [f64; 2] + Sync),
) -> Vec<Person<N>> {
    in_parallel(people, |(genes, highest)| Person {
        genes: *genes,
        costs: judge(genes, *highest),
    })
}

/// Does the same work for each item on most cores, and returns the results in the order of the
/// items.
pub fn in_parallel<T: Sync, R: Send>(items: &[T], work: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let cores = thread::available_parallelism().map_or(1, NonZero::get);
    let threads = cores
        .saturating_sub(FREE_CORES)
        .clamp(1, items.len().max(1));
    share_out(items, threads, work)
}

/// Does the same work for each item on so many threads. Each takes the next item as soon as it is
/// done with its last one.
fn share_out<T: Sync, R: Send>(
    items: &[T],
    threads: usize,
    work: impl Fn(&T) -> R + Sync,
) -> Vec<R> {
    let next = AtomicUsize::new(0);
    let take = || {
        let places = std::iter::repeat_with(|| next.fetch_add(1, Ordering::Relaxed));
        let own = places.map_while(|place| Some((place, work(items.get(place)?))));
        own.collect::<Vec<_>>()
    };
    let mut found = thread::scope(|scope| {
        let others: Vec<_> = (1..threads).map(|_| scope.spawn(take)).collect();
        let mut found = take();
        for other in others {
            found.extend(other.join().expect("the work does not panic"));
        }
        found
    });
    found.sort_by_key(|(place, _)| *place);
    found.into_iter().map(|(_, result)| result).collect()
}

#[cfg(test)]
mod tests {
    use super::{Genes, Size, search, share_out};

    /// A small search.
    const SIZE: Size = Size {
        people: 24,
        generations: 60,
    };

    /// Limits of all numbers, of which the last one is fixed.
    const LIMITS: [[f64; 2]; 4] = [[0.0, 10.0], [-5.0, 5.0], [0.0, 1.0], [3.0, 3.0]];

    /// Numbers to start from.
    const START: Genes<4> = [9.0, -4.0, 0.1, 3.0];

    /// Returns how far numbers are from the best ones, of which the third is outside its limits.
    fn cost(genes: &Genes<4>) -> f64 {
        let best = [2.0, 1.0, 7.0, 0.0];
        let gaps = genes.iter().zip(best);
        gaps.map(|(gene, best)| (gene - best).powi(2)).sum()
    }

    /// The search finds the best numbers inside the limits, keeps the fixed one, and does the same
    /// each time.
    #[test]
    fn searches_find_the_best_numbers() {
        let run = || search(&START, &LIMITS, SIZE, |genes, _| [cost(genes); 2]);
        let found = run();
        assert_eq!(found, run());
        assert_eq!(found.len(), SIZE.people);
        for (gene, expected) in found[0].iter().zip([2.0, 1.0, 1.0, 3.0]) {
            assert!((gene - expected).abs() < 0.01, "{:?}", found[0]);
        }
        for (gene, [low, high]) in found.iter().flat_map(|genes| genes.iter().zip(LIMITS)) {
            assert!((low..=high).contains(gene), "{gene}");
        }
    }

    /// Without any generation, the numbers to start from are among the people.
    #[test]
    fn searches_begin_with_the_start() {
        let size = Size {
            generations: 0,
            ..SIZE
        };
        let found = search(&START, &LIMITS, size, |genes, _| [cost(genes); 2]);
        assert!(found.contains(&START));
    }

    /// Somebody who is hopeless after the first part of the test never replaces a parent.
    #[test]
    fn hopeless_people_are_left_out() {
        let judge = |genes: &Genes<4>, highest: f64| {
            let cost = cost(genes);
            [cost, if cost > highest { f64::INFINITY } else { cost }]
        };
        let found = search(&START, &LIMITS, SIZE, judge);
        assert!(cost(&found[0]) < 45.1, "{:?}", found[0]);
    }

    /// The results are in the order of the items with any number of threads.
    #[test]
    fn threads_do_not_change_the_order() {
        let items: Vec<_> = (0..100).collect();
        let expected: Vec<_> = items.iter().map(|item| item * 2).collect();
        for threads in [1, 2, 7] {
            assert_eq!(share_out(&items, threads, |item| item * 2), expected);
        }
        assert!(share_out(&[], 1, |item: &i32| *item).is_empty());
    }
}
