# Decode a literal only to read a number

Bounded context: `parser` (`src/parser/literals.rs`).

`Fitted` in `src/parser/literals.rs` decodes the unicode escapes of every literal into a `String`, collects it into a `Vec<char>`, then `numeral` filters the underscores into a second vector and lowers that into a third, before it looks at the kind of the token. A string, a text block, a character, `true`, `false` and `null` come out as `Numeral::Other`. A number goes on to a fourth copy of its digits in `integral`.

At master d5910914 `Fitted` is 64.8M instructions over the cold sample for 36,701 literals, about 1,770 each: `numeral` 26.7M, the collection into `Vec<char>` 15.0M, the decoding 4.2M, the rest in the allocator.

Measured: 13.6M, 0.46% of the cold sample (2959.1M to 2945.5M on top of task 217p), with a prototype that called `spelled` and `numeral` only for an integer or a floating-point literal and gave `Numeral::Other` for the rest. 37 of the 114 files got worse by the changed inlining, the most TreeRangeMapTest.java by 0.15%.

Guessed, left as a lead: most of the cost is in the numbers. One vector of the lowered digits without underscores can serve every arm, since the decimal floating-point arms parse the same value from lowered text; `integral` and `fit` can borrow their digits from it. That leaves the decoded `String` and one vector for each number.

Numbers are instructions (callgrind) over the cold sample of `scripts/benchmark.sh`, every 50th dev corpus file by size: 3189.8M for its 114 files at master d5910914, 2959.1M with task 217p. "Measured" means a throwaway prototype; its output was not compared. "Guessed" means read off the profile.

## Done when
- A literal that is no number is not decoded by the parser
- `scripts/benchmark.sh` reports fewer instructions than the merge-base in the cold and hook samples and no regression in any other row; the pull request gives the wall times beside the counts
- The dev corpus still matches every file, and every fixture passes, those of rejected files with their messages included, those of numbers too large or too small among them
