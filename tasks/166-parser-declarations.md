# Read declarations and compact source files

Bounded context: `parser` (`src/parser.rs`, `src/parser/`).

Classes, interfaces, enums (with javac's enumBody), records (headers, compact constructors), annotation types, their members and modifiers (in javac's flag order for its messages, with the annotations of a package and of a module, which task 161 leaves to the first parser's `modifiers`, and an annotation's qualified name, which `qualified_name` still reads), type parameters and the annotations after them (annosAfterParams), and javac's top-level choice for a compact source file (a type declaration start, else a method or field, else `class, interface, annotation type, enum, record, method or field expected`). The three top-level forms with annotations after type parameters (`<T> @A void f() {}`, `<T> @A int f() {}`, and `<T>` then `@Q B() {}` in an implicit class) are still rejected here as the first parser rejects them, since their fixtures pass on that rejection until gjf's token check for them exists (task 168a); task 168aa reads them.

The first parser's tasks recorded this case, oracle against the first parser:
- `abstract` then `;` at top level: `L2 ... class, interface, annotation type, enum, record, method or field expected` (task 155n, no fixture yet)

javac's parseCompilationUnit decides which construct comes next, and these entry conditions are still the first parser's top-level loop, which task 161 leaves in place (oracle against the first parser, no fixtures yet):
- `module ;`: `L1 <identifier> expected` (javac enters moduleDecl on `module` alone; the first parser needs an identifier after it and rejects the line as a declaration)
- `open class A {}`: `L1 expected 'module'` (the first parser: `class, interface, annotation type, enum, record, method or field expected`)
- `class A {}` then `module m {}`: `L2 class, interface, annotation type, enum, record, method or field expected` (a module only before the first type declaration; the first parser accepts it)
- `;` then `import a.B;`, and `;` then `module m {}`: `L1 extraneous semicolon` (semicolons before an import or a module, JDK 21 and later; the first parser accepts them)
- `public module m {}`: `L1 modifier public not allowed here` (javac's checkNoMods on a module's modifiers; the first parser reads them and gjf fails with `expected token: 'public'; generated module instead`)
- `@A public package a;`: `L1 modifier public not allowed here` (checkNoMods on a package's modifiers; the first parser accepts it)
- `public package a;`: `L1 class, interface, annotation type, enum, record, method or field expected` (javac reads modifiers before `package` only when the first token is `@`; the first parser accepts it)

javac's formalParameter sets permitTypeAnnotationsPushBack while it reads a parameter's type, and bracketsOpt then pushes annotations without a `[` back instead of rejecting them, also inside a creator in an annotation's argument (task 163b's review, checked on the oracle): `void f(List<@A(new int[] @B {}) String> y)` gives `illegal start of type` and `void f(String @A(x = new int[] @B {}) ... y)` passes javac's parser (GJF: `expected token: '@'; generated { instead`), where jeer reports `illegal start of expression` at the `@B` for both; oracle fixtures first.

javac's modifiersOpt reads `@interface` as the interface modifier, so `a instanceof @interface x;` (with or without `final`) gives `modifier interface not allowed here` on the oracle, where jeer's modifier_run stops at `@interface` and reports `<identifier> expected` (task 163c's review); an oracle fixture first.

## Done when
- An oracle fixture for `a instanceof @interface x;` is added in a fixtures commit first, and it passes with javac's message and line
- Oracle fixtures for the two pushBack cases above are added in a fixtures commit first, and they pass with javac's message and line
- Oracle fixtures for the cases above, across a newline and a comment, are added in a fixtures task first
- `parse` reads these constructs through the combinators into types of their own, projected into the current tree as task 161 does, with small tests per construct, and the first parser's procedures for them are gone
- The fixtures of the cases above pass with javac's message and line, their skip markers deleted, each with a row in `when_parse_with_oracle_rejected_fixtures_then_returns_the_oracle_message` and an offset row in `when_parse_with_invalid_input_then_returns_an_error_at_its_offset`
- Every fixture and the dev corpus pass
- The parse-scaling check passes on deep nesting of these constructs, and docs/design.md §8.6's recursion item records how nesting is read
