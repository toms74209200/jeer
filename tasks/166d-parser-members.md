# Read members, parameters and variable declarators

Bounded context: `parser` (`src/parser.rs`, `src/parser/`).

A type body's members: fields, methods, constructors, compact constructors and initializers, formal parameters (with receiver parameters and varargs), variable declarators with their dimensions and initializers (which local variables, for-init and resources read too), the annotations after a method's type parameters (annosAfterParams), and formalParameter's permitTypeAnnotationsPushBack, under which bracketsOpt pushes annotations without a `[` back instead of rejecting them, also inside a creator in an annotation's argument. Cut from task 166; after tasks 166a and 166c, whose modifiers and bodies it reads. The first parser's `member`, `method_or_field`, `method_rest`, `variable_declarators`, `variable_declarator`, `variable_initializer`, `variable_arity` and `formal_parameters` go, and `probe` with them if task 166b has removed its other callers; the bridges to them read them through the combinators: src/parser/blocks.rs's declarators and resource variables, and an array initializer's element (`ELEMENT` in src/parser/creators.rs).

The cases the first parser's tasks named, with their fixtures:
- formalParameter's pushBack inside a creator in an annotation's argument (task 163b's review, checked on the oracle): `void f(List<@A(new int[] @B {}) String> y)` gives `illegal start of type`, and `void f(String @A(x = new int[] @B {}) ... y)` passes javac's parser (GJF: `expected token: '@'; generated { instead`), where jeer reports `illegal start of expression` at the `@B` for both; reject-parameter-type-argument-annotated-creator, and reject-varargs-annotation-creator-pushback, which passes by rejection with no parser row until task 168a's visitor reports GJF's token check

## Done when
- `parse` reads these constructs through the combinators into types of their own, projected into the current tree as task 161 does, with small tests per construct, and the first parser's procedures named above are gone
- The fixtures above, but for reject-varargs-annotation-creator-pushback (task 168a's), pass with javac's message and line, their skip markers deleted, each rejected one, the already-passing ones included, with a row in `when_parse_with_oracle_rejected_fixtures_then_returns_the_oracle_message` and an offset row in `when_parse_with_invalid_input_then_returns_an_error_at_its_offset`
- Every fixture and the dev corpus pass
