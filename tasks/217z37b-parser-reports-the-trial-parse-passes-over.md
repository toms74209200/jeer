# Pass over the reports that leave javac's trial parse as it was

Bounded context: `parser`. Prerequisite: none.

## What javac does (JDK 25)

`JavacParser.parseCompilationUnit` reads a member at the top level twice whenever `isDeclaration` is false. The first read is `topLevelMethodOrFieldDeclaration` by a `VirtualParser`, the second the same method by the parser itself, if the first gave a `METHODDEF` or a `VARDEF`, else `blockStatement` (behind a definite statement start) or `typeDeclaration`.

- The virtual parser overrides `syntaxError` and `reportSyntaxError`: they set a flag and log nothing. They also leave `S.errPos` alone, and the parser has an end position table of its own, so its `errorEndPos` starts unset.
- Everything given to `log.error` directly is logged at once: `checkNoMods`, repeated modifiers, `checkExprStat`, the varargs and receiver checks, the names `_`, `this`, `assert` and `enum`, literals out of range, local variable, class and record checks. These come before every error of the second read, wherever they stand.
- A syntax error does not end the trial. `reportSyntaxError` alone leaves the parse as it was. `accept` and `ident` read no token; `accept` and `illegal` set `errorEndPos`, the overridden `syntaxError` does not. The methods go on with what follows, and `blockStatements`, the class body, the switch and the top level loop `skip` to a stop token while `token.pos <= errorEndPos`.
- The result of the trial decides how the tokens are read the second time.

So javac's first error of a refused member is the first direct error of the whole trial, read on behind every syntax error, and without one the first error of the second read.

## The design

Decided in 217z37a, where the first step was taken:

1. A message has a route, `Message::route`: `Route::Logged` for what javac gives to the log directly, `Route::Reported` for a syntax error. `Scan::diagnose` uses it for the end of the file, `definition` in `src/parser/compilation_unit.rs` for the answer of the trial read: a logged error of the trial read is reported, behind a syntax error the error of the real read (`Attempt::Speculated`) is. A failure diagnosed already keeps its old answer (`Reason::Diagnosed` is reported, `Reason::ReadPast` is a syntax error).
2. The trial stays a second read that runs only when a member was refused. Accepted sources never run it, so they pay nothing in time or stack.
3. Where javac's report leaves the parse alone, the strict grammar passes it over under `Attempt::Trial` (this task).
4. Where a syntax error changes how javac reads on, a second grammar of recovered productions takes over, one per javac method, as `RecoveredAnnotations`, `RecoveredTerm` and `RecoveredBlock` in `src/parser/modifiers.rs` do it today for annotation arguments: an `accept` is `Opt(Is(..))`, the output is only what a later check of javac asks for (`Expressed` for `checkExprStat`, the kind of a parameter, the tag of the result), and the first direct error is a `Reason::Logged`. `errorEndPos` is a value in that output, not state in `Scan`. A recovered production calls a strict one only where the strict one holds no production that is recovered itself, so that nested members cannot multiply the time.

Weighed against it:

- One grammar whose `Seq`, `Is` and `Many` recover under `Attempt::Trial`: every output type would need an erroneous value, `Seq::run` grows for every accepted source (stack of every nesting shape, time of every sequence), and jeer's alternatives do not branch where javac's methods do, so the result would not be javac's rule.
- A separate reader over the tokens: smallest, but it would be a lookalike of the rows, not a port.
- The second grammar is the largest (about 900 lines exist for expressions and annotations, the slices c to g add a production for each javac method they name) but is cold, follows javac method by method, and can be cut into slices.

Measured at the head of 217z37a with the profile gjf: of 12,000 generated top level members with annotated parameters, one to three errors, cut off or with a bad token, 2,138 differ from the oracle, all but one refused by both: 1,383 at the top level where the oracle's error is a logged one and jeer's a syntax error, 127 where jeer gives the definition message, 599 with a bad token behind (217z25d has corrected the logged errors of the member among them, 217z37c to e and h have the rest), 14 nested (217z65f, 217z65g), 14 other. Of 6,000 sources with one late error 279 differ: 79 at the top level, 69 nested, 131 with a bad token. Of 1,500 in unused-imports 297 differ.

## This task

`reportSyntaxError` at these places leaves javac's parse as it was, so the trial reads on as if nothing had been said: the restricted type name of a variable (`variableDeclaratorRest`: not allowed here, as an element type of an array, in a compound declaration), the pushed back annotations of a parameter without an ellipsis (`formalParameter`), the name of a lambda parameter that is no identifier (`variableDeclaratorId`), the array creators with a diamond or type arguments, the wildcard bound, the enum constant expected or not expected, the instance field of a record. Check each against the JDK source before it is taken; one that sets `errorEndPos` or returns an erroneous tree belongs to 217z37c or 217z37d.

Measured at the head of 217z37a, profile gjf:

| source | oracle | jeer |
| --- | --- | --- |
| `void f(var a, static int b) { }` | 1:22 modifier static not allowed here | 1:8 'var' is not allowed here |
| `void f(var _) { }` | 1:12 underscore not allowed here | 1:8 'var' is not allowed here |
| `void f(final var a, int... b, int c) { }` | 1:28 varargs parameter must be the last parameter | 1:14 'var' is not allowed here |
| `void f(int @X c, int... d, int e) { }` | 1:25 varargs parameter must be the last parameter | 1:12 illegal start of type |
| `void f(int @X(new int[] @Y {1}) [] c, int... d, int e) { }` | 1:46 varargs parameter must be the last parameter | 1:25 illegal start of type |
| `void f() { var[] a = b; x + 1; }` | 1:27 not a statement | 1:12 'var' is not allowed as an element type of an array |
| `void f() { var x = 1, y; x + 1; }` | 1:28 not a statement | 1:12 'var' is not allowed in a compound declaration |
| `void f() { x = new B<>[1]; y + 1; }` | 1:30 not a statement | 1:21 cannot create array with '<>' |
| `void f() { A<? b> a; y + 1; }` | 1:24 not a statement | 1:14 >, extends, or super expected |
| `void f() { g((a.b) -> 1); y + 1; }` | 1:29 not a statement | 1:15 <identifier> expected |
| `void f() { enum E { int x; A } y + 1; }` | 1:34 not a statement | 1:21 enum constant expected here |
| `void f() { record R(int a) { int b; } y + 1; }` | 1:41 not a statement | 1:34 field declaration must be static (...) |
| `void f(var a) { }` | 1:8 'var' is not allowed here | the same |
| `class A { void f(var a, static int b) { } }` | 1:18 'var' is not allowed here | the same |

Of the 1,383 generated differences above, 240 have `'var' is not allowed here` as jeer's answer and 580 the illegal start of type of pushed back annotations; not all of them end in this task, since a second syntax error may follow.

## Done when
- Every row whose report leaves javac's parse alone is reported as the oracle does, pinned by small tests; a row that turns out to need a recovered production is moved to the task it belongs to, with the place in the JDK source that says so
- No generated source and no prefix of a fixture that agrees with the oracle today differs, compared by message, line and column; every accepted source stays accepted and every refused one refused
- Accepted sources are not parsed more slowly, no nesting shape takes more stack, and a refused long file stays linear
- The dev corpus still matches every file, and every fixture passes
