use std::collections::{BTreeMap, HashMap};

#[derive(Debug, PartialEq, Eq)]
pub struct Series<T>(Vec<(usize, T)>);

impl<'a, T> IntoIterator for &'a Series<T> {
    type Item = &'a (usize, T);
    type IntoIter = std::slice::Iter<'a, (usize, T)>;

    fn into_iter(self) -> Self::IntoIter {
        self.0.iter()
    }
}

pub fn apart<T>(items: Vec<(Option<u64>, T)>) -> Vec<Series<T>> {
    let (_, by_start) = items.into_iter().enumerate().fold(
        (HashMap::new(), BTreeMap::<usize, Vec<(usize, T)>>::new()),
        |(mut starts, mut by_start), (position, (inode, item))| {
            let start = inode.map_or(position, |inode| *starts.entry(inode).or_insert(position));
            by_start.entry(start).or_default().push((position, item));
            (starts, by_start)
        },
    );
    by_start.into_values().map(Series).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn when_apart_with_items_of_each_inode_then_returns_one_series_per_inode_in_the_given_order() {
        type Case = (
            Vec<(Option<u64>, &'static str)>,
            Vec<Vec<(usize, &'static str)>>,
        );
        let cases: [Case; 6] = [
            (vec![], vec![]),
            (vec![(Some(7), "a")], vec![vec![(0, "a")]]),
            (
                vec![(Some(9), "a"), (Some(7), "b"), (Some(8), "c")],
                vec![vec![(0, "a")], vec![(1, "b")], vec![(2, "c")]],
            ),
            (
                vec![(Some(7), "a"), (Some(7), "a")],
                vec![vec![(0, "a"), (1, "a")]],
            ),
            (
                vec![
                    (Some(9), "a"),
                    (Some(7), "b"),
                    (Some(9), "c"),
                    (Some(8), "d"),
                    (Some(7), "e"),
                    (Some(9), "f"),
                ],
                vec![
                    vec![(0, "a"), (2, "c"), (5, "f")],
                    vec![(1, "b"), (4, "e")],
                    vec![(3, "d")],
                ],
            ),
            (
                vec![(None, "a"), (Some(0), "b"), (None, "c"), (Some(0), "d")],
                vec![vec![(0, "a")], vec![(1, "b"), (3, "d")], vec![(2, "c")]],
            ),
        ];
        for (items, expected) in cases {
            let series = apart(items);

            assert_eq!(series, expected.into_iter().map(Series).collect::<Vec<_>>());
        }
    }

    #[test]
    fn when_apart_with_generated_inodes_then_returns_every_item_once_with_no_inode_in_two_series() {
        for seed in 0..64u64 {
            let inodes: Vec<Option<u64>> =
                std::iter::successors(Some(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15)), |n| {
                    Some(
                        n.wrapping_mul(6_364_136_223_846_793_005)
                            .wrapping_add(1_442_695_040_888_963_407),
                    )
                })
                .take(1 + seed as usize)
                .map(|n| Some(n >> 60).filter(|inode| *inode != 0))
                .collect();

            let series = apart(inodes.iter().map(|inode| (*inode, *inode)).collect());

            let mut positions: Vec<usize> = series
                .iter()
                .flatten()
                .map(|(position, _)| *position)
                .collect();
            positions.sort_unstable();
            assert_eq!(positions, (0..inodes.len()).collect::<Vec<_>>());
            let mut found: Vec<u64> = series
                .iter()
                .filter_map(|series| series.into_iter().find_map(|(_, inode)| *inode))
                .collect();
            let series_with_inode = found.len();
            found.sort_unstable();
            found.dedup();
            assert_eq!(found.len(), series_with_inode, "{inodes:?}");
            assert!(series.iter().all(|series| {
                series
                    .into_iter()
                    .zip(series.into_iter().skip(1))
                    .all(|((a, one), (b, other))| a < b && one.is_some() && one == other)
            }));
        }
    }
}
