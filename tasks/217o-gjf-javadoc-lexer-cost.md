# Let the tokens of a javadoc comment borrow it

Bounded context: `gjf` (`src/gjf/javadoc/lexer.rs`).

Reading the javadoc comments into tokens (`lex`, with what it calls) is 6.5% of the cold sample: 219.9M of 3385.5M instructions. Freeing the tokens afterwards is another 18.2M. Of the three files whose counts `scripts/benchmark.sh` reports as p50, p90 and p99, it is 1.1%, 1.2% and 15.5%:

| quantile of the cold counts | file | bytes | cold | `lex` |
| --- | --- | --- | --- | --- |
| p50 | `guava/android/guava-testlib/src/com/google/common/collect/testing/testers/ConcurrentMapReplaceEntryTester.java` | 5289 | 8.3M | 0.09M |
| p90 | `guava/guava-testlib/src/com/google/common/collect/testing/MapInterfaceTest.java` | 44713 | 91.7M | 1.1M |
| p99 | `jdk-java-base/src/java.base/share/classes/java/lang/module/ModuleDescriptor.java` | 102795 | 291.0M | 45.0M |

Where the 45.0M of the p99 file go, for 22,060 scanned tokens in 238 comments:
- 10.8M in the allocator: each token holds a copy of its text. The tokens can borrow it from the comment
- 8.9M in 188,931 tries of an HTML tag name, most of them at text that does not start with `<`
- 5.9M in growing the token vectors
- 16.8M in the lexer's own code, the standard library inlined into it included

Numbers are instructions (callgrind) at master 0ffc4745, read from stdin as the cold rows of `scripts/benchmark.sh` do, for every 50th dev corpus file by size (114 files).

## Done when
- `scripts/benchmark.sh` reports fewer instructions than the merge-base in the cold and hook samples and no regression in any other row; the pull request gives the wall times beside the counts
- The dev corpus still matches every file, and every fixture passes, those of rejected files with their messages included
