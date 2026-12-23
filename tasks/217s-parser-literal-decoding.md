# Decode a literal only to read a number

Bounded context: `parser` (`src/parser/literals.rs`).

`Fitted` in `src/parser/literals.rs` decodes the unicode escapes of every literal into a `String`, collects it into a `Vec<char>`, then `numeral` filters the underscores into a second vector and lowers that into a third, before it looks at the kind of the token. A string, a text block, a character, `true`, `false` and `null` come out as `Numeral::Other`. A number goes on to a fourth copy of its digits in `integral`.

At master 44df16b4 `Fitted` is 63.0M instructions over the cold sample for 36,701 literals, about 1,720 each, and about 25,000 of the literals are integers: `numeral` 26.6M, the collection into `Vec<char>` 14.9M, its own code 9.1M, `free` 8.1M, the decoding 4.2M.

Measured with throwaway prototypes, the largest first:
- 33.1M, 1.15% of the cold sample: the numbers. The decoded `String` is lowered and loses its underscores in place, every arm borrows its digits from it as `&str`, and no vector is built. Collecting the lowered text into a second `String` instead saves 6.1M less.
- 13.7M, 0.47%: the literals that are no numbers. `Fitted` looks at the kind of the token first and neither decodes nor lowers a string, a text block, a character, `true`, `false` or `null`.

Both together: 2883.5M to 2836.7M, 1.62%, and `Fitted` is 17.5M.

Numbers are instructions (callgrind) over the cold sample of `scripts/benchmark.sh`, every 50th dev corpus file by size: 2883.5M for its 114 files at master 44df16b4, with ECParameterSpec.java at p50 (6.9M), Process.java at p90 (76.4M) and ToStringBuilderTest.java at p99 (230.7M). Two runs of one binary differ in every file, by up to 0.7%, while the sum repeats within 0.1M: a file that gets slightly worse is no finding. "Measured" means a throwaway prototype; its output was not compared.

## Done when
- A literal that is no number is not decoded by the parser
- `scripts/benchmark.sh` reports fewer instructions than the merge-base in the cold and hook samples and no regression in any other row; the pull request gives the wall times beside the counts
- The dev corpus still matches every file, and every fixture passes, those of rejected files with their messages included, those of numbers too large or too small among them
