# Count a tab up to the next multiple of eight in a reported column

Bounded context: `pipeline` (`Located::at` in `src/pipeline.rs`).

The oracle rejects a file that is indented with tabs at another column than jeer. javac's `DiagnosticSource.getColumnNumber` expands tabs: a tab moves the column to the next multiple of 8 (`tabulate`), any other character by one, and the result counts from one. `Located::at` counts a tab as one character. The rejections of google-java-format itself go through the same method, so they expand tabs as well.

A file under edit in a repository indented with tabs meets this on every rejection.

Measured at master 9dca40503 with the profile gjf. `->` stands for a tab. The messages agree, only the column differs:

| source | oracle | jeer |
| --- | --- | --- |
| `class A {`, `->int 1;`, `}` | 2:12 | 2:5 |
| the same with two spaces before the tab | 2:12 | 2:7 |
| the same with seven spaces before the tab | 2:12 | 2:12 |
| the same with eight spaces before the tab | 2:20 | 2:13 |
| `class A {`, `->void f() {`, `->->a;`, `->}`, `}` | 3:17 | 3:3 |
| `->->int->x y;` in the same place | 3:26 | 3:8 |
| `->->(a) @A() .g();` in the same place ("expected token: '@'; generated . instead") | 3:18 | 3:4 |
| `class A {`, `->String s = "a;`, `}` | 2:20 | 2:13 |
| `class A {`, `->/* a` | 2:9 | 2:2 |

## Done when
- Every row is reported at the oracle's column, pinned by a small test
- A column without a tab in front of it on its line stays as it is
- The dev corpus still matches every file, and every fixture passes
