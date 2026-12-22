use std::collections::{BTreeSet, HashMap};
use std::ops::Range;

#[derive(Debug, PartialEq, Eq)]
pub struct Edit {
    pub old: Range<usize>,
    pub new: Range<usize>,
}

#[derive(Default)]
struct Places {
    old: Vec<usize>,
    new: Vec<usize>,
}

fn places<'a>(old: &[&'a [u8]], new: &[&'a [u8]], within: &Edit) -> Vec<Places> {
    let mut found: HashMap<&[u8], Places> = HashMap::new();
    let Edit {
        old: olds,
        new: news,
    } = within;
    for (at, line) in old.iter().enumerate().take(olds.end).skip(olds.start) {
        found.entry(line).or_default().old.push(at);
    }
    for (at, line) in new.iter().enumerate().take(news.end).skip(news.start) {
        found.entry(line).or_default().new.push(at);
    }
    found.into_values().collect()
}

fn longest_increasing(pairs: &BTreeSet<(usize, usize)>) -> Vec<(usize, usize)> {
    let (ends, links) = pairs.iter().enumerate().fold(
        (Vec::<(usize, usize)>::new(), Vec::new()),
        |(mut ends, mut links), (index, &(old, new))| {
            let length = ends.partition_point(|&(end, _)| end < new);
            let before = ends.iter().take(length).next_back().map(|&(_, last)| last);
            links.push(((old, new), before));
            ends.splice(length..ends.len().min(length + 1), [(new, index)]);
            (ends, links)
        },
    );
    let last = ends.last().and_then(|&(_, last)| links.get(last));
    let chain = std::iter::successors(last, |(_, before)| before.and_then(|at| links.get(at)));
    let kept: Vec<_> = chain.map(|&(pair, _)| pair).collect();
    kept.into_iter().rev().collect()
}

fn gaps(kept: &[(usize, usize)], end: (usize, usize)) -> Vec<Edit> {
    let starts = std::iter::once((0, 0)).chain(kept.iter().map(|&(old, new)| (old + 1, new + 1)));
    starts
        .zip(kept.iter().copied().chain([end]))
        .map(|(start, end)| Edit {
            old: start.0..end.0,
            new: start.1..end.1,
        })
        .filter(|gap| !gap.old.is_empty() || !gap.new.is_empty())
        .collect()
}

pub fn edits(old: &[u8], new: &[u8]) -> Vec<Edit> {
    let old: Vec<&[u8]> = old.split_inclusive(|&byte| byte == b'\n').collect();
    let new: Vec<&[u8]> = new.split_inclusive(|&byte| byte == b'\n').collect();
    let end = (old.len(), new.len());
    let whole = Edit {
        old: 0..old.len(),
        new: 0..new.len(),
    };
    let unique = places(&old, &new, &whole).into_iter().filter_map(|line| {
        match (line.old.as_slice(), line.new.as_slice()) {
            ([old], [new]) => Some((*old, *new)),
            _ => None,
        }
    });
    let anchors = longest_increasing(&unique.collect());
    let repeated = gaps(&anchors, end).into_iter().flat_map(|gap| {
        let paired = places(&old, &new, &gap)
            .into_iter()
            .flat_map(|line| line.old.into_iter().zip(line.new));
        longest_increasing(&paired.collect())
    });
    let kept: BTreeSet<_> = anchors.iter().copied().chain(repeated).collect();
    gaps(&kept.into_iter().collect::<Vec<_>>(), end)
}

#[cfg(test)]
mod tests {
    use std::hash::{BuildHasher, RandomState};

    use super::*;

    #[test]
    fn when_edits_with_two_texts_then_returns_the_lines_that_differ_in_each() {
        let cases: [(&str, &str, &[[usize; 4]]); 17] = [
            ("", "", &[]),
            ("a\nb\n", "a\nb\n", &[]),
            ("", "a\n", &[[0, 0, 0, 1]]),
            ("a\n", "", &[[0, 1, 0, 0]]),
            ("x\nb\nc\n", "y\nb\nc\n", &[[0, 1, 0, 1]]),
            ("a\nx\nc\n", "a\ny\nz\nc\n", &[[1, 2, 1, 3]]),
            ("a\nb\nx\n", "a\nb\ny\n", &[[2, 3, 2, 3]]),
            ("a\nb\n", "a\n\nb\n", &[[1, 1, 1, 2]]),
            ("a\n\nb\n", "a\nb\n", &[[1, 2, 1, 1]]),
            ("a\nb", "a\nb\n", &[[1, 2, 1, 2]]),
            ("a\r\nb\n", "a\nb\n", &[[0, 1, 0, 1]]),
            ("x\nb\ny\n", "z\nb\nw\n", &[[0, 1, 0, 1], [2, 3, 2, 3]]),
            (
                "a\nb\nc\nd\n",
                "b\nc\nd\na\n",
                &[[0, 1, 0, 0], [4, 4, 3, 4]],
            ),
            ("a\n}\n", "}\na\n}\n", &[[0, 0, 0, 1]]),
            ("}\n\n}\n", "}\n}\n", &[[1, 2, 1, 1]]),
            (
                "}\nx\n}\na\n",
                "}\n}\na\n}\n",
                &[[1, 2, 1, 1], [4, 4, 3, 4]],
            ),
            ("}\na\n}\nx\n}\nb\n", "}\na\n}\n}\nb\n", &[[3, 4, 3, 3]]),
        ];
        for (old, new, expected) in cases {
            let found = edits(old.as_bytes(), new.as_bytes());

            let expected: Vec<Edit> = expected
                .iter()
                .map(|&[old, old_end, new, new_end]| Edit {
                    old: old..old_end,
                    new: new..new_end,
                })
                .collect();
            assert_eq!(found, expected, "{old:?} {new:?}");
        }
    }

    #[test]
    fn when_edits_with_bytes_that_are_not_utf8_then_returns_the_line_that_holds_them() {
        let found = edits(b"a\n\xff\n", "a\n\u{fffd}\n".as_bytes());

        assert_eq!(
            found,
            [Edit {
                old: 1..2,
                new: 1..2
            }]
        );
    }

    #[test]
    fn when_edits_with_any_two_texts_then_returns_edits_that_turn_the_old_one_into_the_new() {
        let random = RandomState::new();
        for round in 0..500_u64 {
            let text = |side: u8| -> Vec<u8> {
                (0..random.hash_one((round, side)) % 20)
                    .flat_map(|at| {
                        let letter = random.hash_one((round, side, at)) % 6;
                        [b'a' + u8::try_from(letter).unwrap_or(0), b'\n']
                    })
                    .collect()
            };
            let (old, new) = (text(0), text(1));

            let found = edits(&old, &new);

            let old_lines: Vec<&[u8]> = old.split_inclusive(|&byte| byte == b'\n').collect();
            let new_lines: Vec<&[u8]> = new.split_inclusive(|&byte| byte == b'\n').collect();
            let replaced: Vec<&[u8]> = found.iter().rev().fold(old_lines, |lines, edit| {
                [
                    &lines[..edit.old.start],
                    &new_lines[edit.new.clone()],
                    &lines[edit.old.end..],
                ]
                .concat()
            });
            assert_eq!(replaced, new_lines, "{old:?} {new:?}");
        }
    }

    #[test]
    fn when_longest_increasing_with_pairs_then_returns_the_longest_run_that_rises_on_both_sides() {
        let cases: [[&[(usize, usize)]; 2]; 5] = [
            [&[], &[]],
            [&[(3, 1)], &[(3, 1)]],
            [&[(2, 2), (0, 0), (1, 1)], &[(0, 0), (1, 1), (2, 2)]],
            [&[(0, 3), (1, 0), (2, 1), (3, 2)], &[(1, 0), (2, 1), (3, 2)]],
            [
                &[(0, 1), (1, 4), (2, 2), (3, 0), (4, 3)],
                &[(0, 1), (2, 2), (4, 3)],
            ],
        ];
        for [pairs, expected] in cases {
            let longest = longest_increasing(&pairs.iter().copied().collect());

            assert_eq!(longest, expected, "{pairs:?}");
        }
    }

    #[test]
    fn when_gaps_with_kept_lines_then_returns_what_lies_between_them_on_either_side() {
        let kept = [(1, 0), (2, 1), (3, 4)];

        let between = gaps(&kept, (4, 6));

        assert_eq!(
            between,
            [
                Edit {
                    old: 0..1,
                    new: 0..0
                },
                Edit {
                    old: 3..3,
                    new: 2..4
                },
                Edit {
                    old: 4..4,
                    new: 5..6
                },
            ]
        );
    }

    #[test]
    fn when_places_with_a_gap_then_returns_where_its_lines_stand_in_each_text() {
        let old: [&[u8]; 4] = [b"a", b"b", b"a", b"c"];
        let new: [&[u8]; 4] = [b"a", b"a", b"d", b"b"];
        let within = Edit {
            old: 1..3,
            new: 1..3,
        };

        let found = places(&old, &new, &within);

        let mut found: Vec<_> = found.into_iter().map(|line| (line.old, line.new)).collect();
        found.sort();
        assert_eq!(
            found,
            [(vec![], vec![2]), (vec![1], vec![]), (vec![2], vec![1])]
        );
    }
}
