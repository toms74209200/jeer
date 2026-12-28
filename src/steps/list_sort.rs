use std::cmp::Ordering;
use std::ops::ControlFlow;

const MERGED_FROM: usize = 32;
const LONG_GALLOP: usize = 7;

#[derive(Debug, PartialEq, Eq)]
pub struct Contradiction;

#[derive(Clone, Copy)]
enum End {
    Front,
    Back,
}

impl End {
    fn nth<T>(self, run: &[T], n: usize) -> Option<&T> {
        match self {
            End::Front => run.get(n),
            End::Back => run.iter().nth_back(n),
        }
    }

    fn split<T>(self, run: &[T], count: usize) -> (&[T], &[T]) {
        match self {
            End::Front => run.split_at(count),
            End::Back => {
                let (rest, taken) = run.split_at(run.len() - count);
                (taken, rest)
            }
        }
    }

    fn halve<T>(self, run: &[T], ahead: impl Fn(&T) -> bool) -> usize {
        let halvings = usize::BITS - run.len().leading_zeros();
        let (count, _) = (0..halvings).fold((0, run), |(count, window), _| {
            match (self, window.split_at(window.len() / 2)) {
                (_, (_, [])) => (count, window),
                (End::Front, (near, [middle, far @ ..]))
                | (End::Back, (far, [middle, near @ ..])) => {
                    if ahead(middle) {
                        (count + near.len() + 1, far)
                    } else {
                        (count, near)
                    }
                }
            }
        });
        count
    }

    fn gallop<T>(self, run: &[T], ahead: impl Fn(&T) -> bool) -> usize {
        let last_ahead = (0..usize::BITS)
            .map(|doublings| 1usize << doublings)
            .take_while(|&count| self.nth(run, count - 1).is_some_and(&ahead))
            .last();
        match last_ahead {
            None => 0,
            Some(count) => {
                let (_, rest) = self.split(run, count);
                let (window, _) = self.split(rest, rest.len().min(count - 1));
                count + self.halve(window, ahead)
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Side {
    Kept,
    Other,
}

enum Pace {
    Pairs { ahead: Side, streak: usize },
    Gallop,
}

struct Contest<'a, T> {
    end: End,
    kept: &'a [T],
    other: &'a [T],
    pieces: Vec<&'a [T]>,
    threshold: usize,
}

struct Open<'a, T> {
    next_kept: &'a T,
    next_other: &'a T,
    contest: Contest<'a, T>,
}

impl<'a, T> Contest<'a, T> {
    fn take(mut self, side: Side, count: usize) -> ControlFlow<Self, Open<'a, T>> {
        let (taken, kept, other) = match side {
            Side::Kept => {
                let (taken, kept) = self.end.split(self.kept, count);
                (taken, kept, self.other)
            }
            Side::Other => {
                let (taken, other) = self.end.split(self.other, count);
                (taken, self.kept, other)
            }
        };
        self.pieces.push(taken);
        let contest = Contest {
            kept,
            other,
            ..self
        };
        match (kept, contest.end.nth(kept, 0), contest.end.nth(other, 0)) {
            ([_, _, ..], Some(next_kept), Some(next_other)) => ControlFlow::Continue(Open {
                next_kept,
                next_other,
                contest,
            }),
            _ => ControlFlow::Break(contest),
        }
    }
}

impl<'a, T> Open<'a, T> {
    fn step(
        self,
        pace: Pace,
        compare: &impl Fn(&T, &T) -> Ordering,
    ) -> ControlFlow<Contest<'a, T>, (Self, Pace)> {
        let (overtaking, sides) = match self.contest.end {
            End::Front => (Ordering::Less, [Side::Kept, Side::Other]),
            End::Back => (Ordering::Greater, [Side::Other, Side::Kept]),
        };
        let overtakes = |other: &T, kept: &T| compare(other, kept) == overtaking;
        match pace {
            Pace::Pairs { ahead, streak } => {
                let winner = if overtakes(self.next_other, self.next_kept) {
                    Side::Other
                } else {
                    Side::Kept
                };
                let streak = if winner == ahead { streak + 1 } else { 1 };
                let open = self.contest.take(winner, 1)?;
                let pace = if streak < open.contest.threshold {
                    Pace::Pairs {
                        ahead: winner,
                        streak,
                    }
                } else {
                    Pace::Gallop
                };
                ControlFlow::Continue((open, pace))
            }
            Pace::Gallop => {
                let (longest, open) =
                    sides
                        .into_iter()
                        .try_fold((0, self), |(longest, open), side| {
                            let Contest {
                                end, kept, other, ..
                            } = open.contest;
                            let (count, rival) = match side {
                                Side::Kept => (
                                    end.gallop(kept, |x| !overtakes(open.next_other, x)),
                                    Side::Other,
                                ),
                                Side::Other => (
                                    end.gallop(other, |x| overtakes(x, open.next_kept)),
                                    Side::Kept,
                                ),
                            };
                            open.contest
                                .take(side, count)?
                                .contest
                                .take(rival, 1)
                                .map_continue(|open| (longest.max(count), open))
                        })?;
                let lowered = open.contest.threshold.saturating_sub(1);
                let (threshold, pace) = if longest >= LONG_GALLOP {
                    (lowered, Pace::Gallop)
                } else {
                    let ahead = Side::Kept;
                    (lowered + 2, Pace::Pairs { ahead, streak: 0 })
                };
                let contest = Contest {
                    threshold,
                    ..open.contest
                };
                ControlFlow::Continue((Open { contest, ..open }, pace))
            }
        }
    }
}

struct Merged<T> {
    run: Vec<T>,
    threshold: usize,
}

fn merge<T: Copy>(
    left: &[T],
    right: &[T],
    threshold: usize,
    compare: &impl Fn(&T, &T) -> Ordering,
) -> Result<Merged<T>, Contradiction> {
    let first = End::Front.gallop(left, |x| {
        right
            .first()
            .is_none_or(|key| compare(key, x) != Ordering::Less)
    });
    let (first, left) = left.split_at(first);
    let last = End::Back.gallop(right, |x| {
        left.last()
            .is_none_or(|key| compare(key, x) != Ordering::Greater)
    });
    let (last, right) = End::Back.split(right, last);
    if right.is_empty() {
        return Ok(Merged {
            run: [first, left, last].concat(),
            threshold,
        });
    }
    let (end, kept, other) = if left.len() <= right.len() {
        (End::Front, left, right)
    } else {
        (End::Back, right, left)
    };
    let contest = Contest {
        end,
        kept,
        other,
        pieces: Vec::new(),
        threshold,
    };
    let contest = match contest.take(Side::Other, 1) {
        ControlFlow::Break(contest) => contest,
        ControlFlow::Continue(open) => {
            let start = Pace::Pairs {
                ahead: Side::Kept,
                streak: 0,
            };
            let (ControlFlow::Break(contest) | ControlFlow::Continue((Open { contest, .. }, _))) =
                (0..left.len() + right.len())
                    .try_fold((open, start), |(open, pace), _| open.step(pace, compare));
            contest
        }
    };
    if contest.kept.is_empty() {
        return Err(Contradiction);
    }
    let pieces = contest
        .pieces
        .into_iter()
        .chain([contest.other, contest.kept]);
    let middle = match end {
        End::Front => pieces.collect::<Vec<_>>().concat(),
        End::Back => pieces.rev().collect::<Vec<_>>().concat(),
    };
    Ok(Merged {
        run: [first, &middle, last].concat(),
        threshold: contest.threshold,
    })
}

struct Pending<T> {
    runs: Vec<Vec<T>>,
    threshold: usize,
}

impl<T: Copy> Pending<T> {
    fn merge_due(
        mut self,
        due: impl Fn(&[Vec<T>]) -> bool,
        compare: &impl Fn(&T, &T) -> Ordering,
    ) -> Result<Self, Contradiction> {
        let (at, merged) = match self.runs.as_slice() {
            runs if !due(runs) => return Ok(self),
            [below @ .., x, y, z] if x.len() < z.len() => {
                (below.len(), merge(x, y, self.threshold, compare)?)
            }
            [below @ .., y, z] => (below.len(), merge(y, z, self.threshold, compare)?),
            _ => return Ok(self),
        };
        self.runs.drain(at..at + 2);
        self.runs.insert(at, merged.run);
        Ok(Pending {
            threshold: merged.threshold,
            ..self
        })
    }
}

fn next_run<'a, T: Copy>(
    list: &'a [T],
    shortest: usize,
    compare: &impl Fn(&T, &T) -> Ordering,
) -> Option<(Vec<T>, &'a [T])> {
    let mut falls = list
        .iter()
        .zip(list.iter().skip(1))
        .map(|(x, next)| compare(next, x) == Ordering::Less);
    let falling = falls.next();
    let natural = match falling {
        None => list.len(),
        Some(falling) => 2 + falls.take_while(|&falls| falls == falling).count(),
    };
    let (run, rest) = list.split_at(natural);
    let (inserted, rest) = rest.split_at(shortest.saturating_sub(natural).min(rest.len()));
    let run = match falling {
        Some(true) => run.iter().rev().copied().collect(),
        _ => run.to_vec(),
    };
    let run = inserted.iter().fold(run, |mut run, x| {
        let place = End::Front.halve(&run, |y| compare(x, y) != Ordering::Less);
        run.insert(place, *x);
        run
    });
    (!run.is_empty()).then_some((run, rest))
}

pub fn sort<T: Copy>(
    list: &[T],
    compare: impl Fn(&T, &T) -> Ordering,
) -> Result<Vec<T>, Contradiction> {
    let halvings =
        (usize::BITS - list.len().leading_zeros()).saturating_sub(MERGED_FROM.trailing_zeros());
    let shortest = list.len().div_ceil(1 << halvings);
    let none = Pending {
        runs: Vec::new(),
        threshold: LONG_GALLOP,
    };
    let pending = std::iter::successors(next_run(list, shortest, &compare), |(_, rest)| {
        next_run(rest, shortest, &compare)
    })
    .try_fold(none, |mut pending, (run, _)| {
        pending.runs.push(run);
        (0..pending.runs.len()).try_fold(pending, |pending, _| {
            pending.merge_due(
                |runs| match runs {
                    [.., w, x, y, _] if w.len() <= x.len() + y.len() => true,
                    [.., x, y, z] if x.len() <= y.len() + z.len() => true,
                    [.., y, z] if y.len() > z.len() => false,
                    _ => true,
                },
                &compare,
            )
        })
    })?;
    let sorted = (0..pending.runs.len())
        .try_fold(pending, |pending, _| pending.merge_due(|_| true, &compare))?;
    Ok(sorted.runs.into_iter().next().unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn when_sort_with_an_order_that_runs_in_a_circle_then_returns_what_the_steps_of_java_leave() {
        let compare = |x: &u8, y: &u8| match (x & 31, y & 31) {
            (x, y) if x == y => Ordering::Equal,
            (x, y) if x.abs_diff(y) == 16 => x.cmp(&y),
            (x, y) if x.wrapping_sub(y) & 31 < 16 => Ordering::Greater,
            _ => Ordering::Less,
        };
        let cases = [
            (r"", Ok(r"")),
            (r"0", Ok(r"0")),
            (
                r"P`<\[SR210ONe5>ZZ_@aaCCDIklMmoOPP3T5566X9",
                Ok(r"CeNO01R2S5ZZ[<\`aCDIklMmoOPPP3T5566X9>_@a"),
            ),
            (
                r"?N7i:ThKWZEL?LP=bI1R4bAXDL;K1jgdELA[EK9WRLe=J\U<[=Q3k5<61MU?]ZOa;N<LA_",
                Err(Contradiction),
            ),
            (
                r"C\9f7WA]jiPYKRi^@0=lR8<fS7NSZfjdj\TR56I70B4>7>XS2]gThFV=6]=;`g1?X5n",
                Err(Contradiction),
            ),
            (
                r"c_<nlHECHIkLN0P03W;=><bcHijkR777",
                Ok(r"CEHHIklLnN0P0<_c3W777;<=>bcHijkR"),
            ),
            (
                r";[[[\\\\<\<]]^>>>>?_?__`@`aAAaaBbBBbbcCCDDdFnNmMkKIIIiGGGggffeEd",
                Ok(r";[[[\\\\<\<]]^>>>>?_?__`@`aAAaaBbBBbbcCCDDddeEFffGGGggIIIikKmMnN"),
            ),
            (
                r"`@`eM2AKEJ0SgK<TiDCb3Nn5::cLPW:<\??",
                Ok(r"`@`DeEgiKLMNP235W:::<<\??AbCcJKn0ST"),
            ),
            (
                r"fHhikNQRS3T::;]@`bCCdmPaklo00QS3<\>?@@aBCfIjdDaA@?[[XUT0PomlLLjI",
                Ok(r"afHhiIkkllmNoo000PQQRS3S3TTUX::;[[<\]>??@`@@@aaAbBCCCddDfIjjLLmP"),
            ),
            (
                r"deIiIjKOO1TU8Y;__@`bBBPLKiEcBA`_=<76VJKOV7?cDoP1VVV67XXZ[\>BDDfikKHC@^W",
                Ok(r"67W?cdDeIiIjKOOoP11TUVVVVV6778XXYZ;[<\=>^___@``@AbBBBBcCDDEfHiiJKKkKLOP"),
            ),
            (
                r"44445UU5666W7777WW8XXXXYY9YY9::Z:ZZ:;[;[[[[\\<<\\]====]]=^>^^>^??``@@AAAAaAAAbbBBcCCCdDdDDdDEeeEeEeFfffgGgGGGcffFGgGgHhiIIjJjjKkklllLMmmmNOO000QQ22SSS44T4T456V7X8Y9YZ;[;;;[;<\<<\\]^^_[<]^@BbbCDDEeefGHi]=_AbcCgGmnOPQ2S5GGgIIiiijjJKkKLlLllfFfGghHhIijjjJKkKKll",
                Ok(
                    r"f44445UU5666W7777WW8XXXXYY9YY9::Z:ZZ:;[;[[[[[\\<<\\<]====]]=]]=^>^^>^^??_``@@@AAAAaAAAAbbBBBbbbcCCCcCcCdDdDDdDDDEeeEeEeEeeFfffffFfgGgGGGgGgGgGGGgHhHiIIiIIiiijJjjjjJKkkKkKlllLLlLllMmmmmNnOOO000PQQQ222SSSS44T4T4556V7X8Y9YZ;[;;;[;<\<<\\]^^_FfGGghHhIijjjJKkKKll",
                ),
            ),
            (
                r"dddDdDdDeEeEeeeeffGGGGgGgHhhhhiiiijjJjjKKKkKlLLLLlLmMMMNNNOo@```aaABBccCcccDDdeeEFFgggghhHHiIIiJJjKk77V55U5TTT4T4S3SRR111QQ1Q0OooNNNmMmmlL",
                Err(Contradiction),
            ),
            (
                r"333SSS333S333S3SS333S2RRR2RR222RRRRRR2RQQQ1QQQ11QQ111Q11QQQ11PP00000PP000PPP0PPP00OOooOOOoOoOOoooOoOOoOoOoOoOooONnNNnNNNNNnNnnNNnnnnMmMmMMmMMMMmMmMMMMMMMMMmMmmmMllLLLLlllLlllllLlLlLLLLLllLLLLLkKkkKkKkKkkkKkKkkkKKkKKjJJJJjJJjjjJjJjJJJjIIiIIIIIIIiiIiIiiIiihHHhHhHHHhHHHHHHhHhHHh2RR3T4TTUU6W7W89:[<===]",
                Ok(
                    r"hHHhHhHHHhHHHHHHhHhHHhIIiIIIIIIIiiIiIiiIiijJJJJjJJjjjJjJjJJJjkKkkKkKkKkkkKkKkkkKKkKKllLLLLlllLlllllLlLlLLLLLllLLLLLMmMmMMmMMMMmMmMMMMMMMMMmMmmmMNnNNnNNNNNnNnnNNnnnnOOooOOOoOoOOoooOoOOoOoOoOoOooOPP00000PP000PPP0PPP00QQQ1QQQ11QQ111Q11QQQ112RRR2RR222RRRRRR2R2RR333SSS333S333S3SS333S3T4TTUU6W7W89:[<===]",
                ),
            ),
        ];
        for (list, expected) in cases {
            let sorted = sort(list.as_bytes(), compare);

            assert_eq!(
                sorted,
                expected.map(|list: &str| list.as_bytes().to_vec()),
                "{list}"
            );
        }
    }

    #[test]
    fn when_sort_with_a_total_order_then_returns_the_list_in_order_with_equals_in_their_place() {
        for len in 0..200u32 {
            let seeds =
                std::iter::successors(Some(0x9e37_79b9_7f4a_7c15u64 ^ u64::from(len)), |s| {
                    let s = s ^ (s << 13);
                    let s = s ^ (s >> 7);
                    Some(s ^ (s << 17))
                });
            let list: Vec<(u64, usize)> = seeds
                .skip(3)
                .take(len as usize)
                .enumerate()
                .map(|(place, seed)| (seed % 50, place))
                .collect();

            let sorted = sort(&list, |(x, _), (y, _)| x.cmp(y));

            let mut expected = list.clone();
            expected.sort();
            assert_eq!(sorted, Ok(expected), "{list:?}");
        }
    }

    #[test]
    fn when_gallop_with_marks_that_return_behind_a_gap_then_returns_the_counts_of_java() {
        let cases = [
            ("0", 0, 0),
            ("1", 1, 1),
            ("10", 1, 0),
            ("01", 0, 1),
            ("1011", 1, 4),
            ("1101", 4, 1),
            ("1110101", 3, 1),
            ("11101011", 3, 8),
            ("11111110001", 7, 1),
            ("111011010011", 3, 2),
            ("11111111111111110101010", 22, 0),
            ("0101111111", 0, 7),
            ("", 0, 0),
        ];
        for (marks, front, back) in cases {
            let counts = [End::Front, End::Back]
                .map(|end| end.gallop(marks.as_bytes(), |&mark| mark == b'1'));

            assert_eq!(counts, [front, back], "{marks}");
        }
    }

    #[test]
    fn when_next_run_with_a_list_then_returns_its_first_run_filled_to_the_shortest_length() {
        let cases = [
            ("0", 5, Some(("0", ""))),
            ("02", 5, Some(("02", ""))),
            ("20", 5, Some(("02", ""))),
            ("3210", 5, Some(("0123", ""))),
            ("013021", 0, Some(("013", "021"))),
            ("013021", 5, Some(("00123", "1"))),
            ("", 5, None),
        ];
        for (list, shortest, expected) in cases {
            let found = next_run(list.as_bytes(), shortest, &|x: &u8, y: &u8| x.cmp(y));

            assert_eq!(
                found,
                expected.map(|(run, rest)| (run.as_bytes().to_vec(), rest.as_bytes())),
                "{list}"
            );
        }
    }

    #[test]
    fn when_merge_with_two_runs_then_returns_one_run_with_the_next_threshold() {
        let cases = [
            ("0123", "4567", 7, "01234567", 7),
            ("4567", "0123", 7, "01234567", 7),
            ("13", "2", 7, "123", 7),
            ("59", "678", 7, "56789", 7),
            ("45", "0123456789:;<", 7, "012344556789:;<", 7),
            ("0123456789:;<", "45", 7, "012344556789:;<", 7),
            ("0011223344", "01234", 1, "000111222333444", 2),
            ("02468:<>", "13579;=?", 1, "0123456789:;<=>?", 2),
            ("02468:", "13579", 3, "0123456789:", 3),
            ("0000000111", "0000001112", 2, "00000000000001111112", 2),
            ("02222222446", "11133333335", 2, "0111222222233333334456", 1),
        ];
        for (left, right, threshold, run, next) in cases {
            let merged = merge(
                left.as_bytes(),
                right.as_bytes(),
                threshold,
                &|x: &u8, y: &u8| x.cmp(y),
            );

            assert_eq!(
                merged.map(|merged| (merged.run, merged.threshold)),
                Ok((run.as_bytes().to_vec(), next)),
                "{left} {right}"
            );
        }
    }
}
