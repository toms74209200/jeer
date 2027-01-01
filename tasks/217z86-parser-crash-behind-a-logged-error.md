# Report the crash of javac behind an error that it only logs

Bounded context: `parser`. Prerequisite: none.

javac logs some errors and parses on. If its parser crashes later in the same file, google-java-format reports the crash, and the logged errors are lost. jeer stops at the first error. `LoggingOverflow` in `src/parser/literals.rs` keeps a logged error back, but only inside a target of `instanceof` that ends in a crash.

Measured at the head of 217z77, profile gjf. `Unexpected type tree` stands for the whole message of the crash:

| source | oracle | jeer |
| --- | --- | --- |
| `class A { boolean b = o instanceof B<T>[]::<@X E>m(int x) && p instanceof @Y C<T>[]::n; }` | Unexpected type tree: C<T>[]::n | 1:45 annotations not allowed on record patterns |
| `class A { boolean b = o instanceof B<T>[]::<@X E>m(int x); boolean c = p instanceof @Y C<T>[]::n; }` | Unexpected type tree: C<T>[]::n | 1:45 annotations not allowed on record patterns |
| `class A { boolean b = o instanceof B<T>[]::<@X E>m(int x); Object c = new int @X [] @Y { }; }` | class com.sun.tools.javac.tree.JCTree$JCErroneous cannot be cast to class ... | 1:45 annotations not allowed on record patterns |
| `class A { boolean b = o instanceof @X B(int x) && p instanceof @Y C<T>[]::n; }` | Unexpected type tree: C<T>[]::n | 1:36 annotations not allowed on record patterns |
| `class A { int x = 99999999999; boolean b = p instanceof @Y C<T>[]::n; }` | Unexpected type tree: C<T>[]::n | 1:19 integer number too large |
| `class A { boolean b = o instanceof R(@X D(int x)) && p instanceof @Y C<T>[]::n; }` | Unexpected type tree: C<T>[]::n | 1:38 annotations not allowed on record patterns |
| `class A { boolean b = p instanceof @Y C<T>[]::n[o instanceof R(@X D(int x))]; }` | Unexpected type tree: C<T>[]::n[o instanceof R(D(int x))] | 1:64 annotations not allowed on record patterns |
| `class A { Object o = (void final) -> 1; boolean b = p instanceof @Y C<T>[]::n; }` | Unexpected type tree: C<T>[]::n | 1:27 ',', ')', or '[' expected |
| `class A { boolean b = o instanceof @X B(int x); int y = ; }` | 1:36 annotations not allowed on record patterns | the same |
| `class A { boolean b = p instanceof @Y C<T>[]::n; int x = 99999999999; }` | Unexpected type tree: C<T>[]::n | the same |

Both sides refuse every row, so only the message differs. The first three rows agreed before 217z77, because jeer accepted the annotation: two errors cancelled out.

## Done when
- Every row is reported as the oracle does, pinned by small tests
- No generated source and no prefix of a fixture that agrees with the oracle today differs, compared by message, line and column
- Accepted sources are not parsed more slowly
- The dev corpus still matches every file, and every fixture passes
