# Count a tab up to the next multiple of eight in a reported column

Bounded context: `pipeline` (`Located::at` in `src/pipeline.rs`).

The oracle rejects a file that is indented with tabs at another column than jeer. javac's `DiagnosticSource.getColumnNumber` expands tabs: a tab moves the column to the next multiple of 8 (`tabulate`), any other UTF-16 unit by one, and the result counts from one. `Located::at` counts a tab as one character.

The rejections of google-java-format itself take another way to the same count: `JavaInput.getColumnNumber` asks the `LineMap` of the unit, which `JavadocTokenizer.getLineMap` builds with the tabs expanded.

The same function decides two more cases:
- A character outside the BMP is two UTF-16 units, so it moves the column by two. `Located::at` counts one
- A line ends at LF, at CR LF and at a lone CR (`DiagnosticSource.findLine`). `Located::at` ends a line at LF only. Only the profiles `lexer-roundtrip` and `cst-roundtrip` meet a CR, because the others turn every line ending into LF first. A form feed ends no line and moves the column by one, which `Located::at` does already

A file under edit in a repository indented with tabs meets this on every rejection.

Measured at master 774927f5a with the profile gjf. `->` stands for a tab. The messages agree, only the column differs:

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
| `class A {`, `  String s = "😀" 1;`, `}` | 2:18 | 2:17 |
| `class A {`, `    /* 😀 -> */ int 1;`, `}` | 2:24 | 2:18 |
| `class A {`, `  void f() {`, `    /* 😀 */ (a) @A() .g();`, `  }`, `}` | 3:15 | 3:14 |

The same with the profile cst-roundtrip, `<CR>` standing for a lone carriage return:

| source | oracle | jeer |
| --- | --- | --- |
| `class A {<CR>->int 1;<CR>}` | 2:12 | 1:15 |
| `class A {`, `  /* a<CR>b */ int 1;`, `}` | 3:9 | 2:16 |

## Done when
- Every row is reported at the oracle's column, pinned by a small test
- A position with neither a tab nor a character outside the BMP in front of it on its line, in a text without a lone CR, stays as it is
- The dev corpus still matches every file, and every fixture passes
