# Read modifiers and annotations

Bounded context: `parser` (`src/parser.rs`, `src/parser/`).

javac's modifiersOpt and its checks: modifiers in javac's flag order for its messages (repeated modifiers, `sealed` and `non-sealed`, `@interface` read as the interface modifier), optFinal's checkNoMods, and an annotation with its qualified name and element values (annotation, annotationFieldValue). Cut from task 166; first of its four sub-tasks, since every declaration, local and pattern reads its modifiers through these. The first parser's `modifiers`, `modifiers_node`, `pattern_modifiers`, `sealed_modifier`, `modifier_run`, `annotation`, `element_value` and `qualified_name` (with `name`) go; the grammars that bridge to them read them through the combinators: `MODIFIERS` in src/parser/blocks.rs, patterns.rs and control.rs, `ANNOTATIONS` in types.rs, instanceof.rs's `pattern_modifiers` bridge, lambdas.rs's `modifiers_node` bridge, and the Legacy tests in grammar.rs that read them.

The cases the first parser's tasks named, with their fixtures:
- `a instanceof @interface x;`, with or without `final` (task 163c's review): `modifier interface not allowed here`, where jeer reports `<identifier> expected`; reject-instanceof-{,final-}annotation-interface-modifier


## Done when
- `parse` reads these constructs through the combinators into types of their own, projected into the current tree as task 161 does, with small tests per construct, and the first parser's procedures named above are gone
- The fixtures above pass with javac's message and line, their skip markers deleted, each rejected one, the already-passing ones included, with a row in `when_parse_with_oracle_rejected_fixtures_then_returns_the_oracle_message` and an offset row in `when_parse_with_invalid_input_then_returns_an_error_at_its_offset`
- Every fixture and the dev corpus pass
- The parse-scaling check passes on deep nesting of annotations' element values (nested annotations and element arrays)
