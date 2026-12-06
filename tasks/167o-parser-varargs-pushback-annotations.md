# Read pushed-back annotations as a varargs parameter's annotations

Bounded context: `parser` (`src/parser.rs`, `src/parser/`).

A varargs parameter whose type holds a creator with annotations after its brackets (task 166d, checked on the oracle): javac's formalParameter takes the pushed-back annotations as varargs annotations, so its parser accepts `void f(String @A(x = new int[] @B {}) ... y)` and `void f(List<@A(new int[] @B {}) String> ... y)`, and GJF's token check rejects both (`expected token: '@'; generated { instead`), as javac's tree moves or drops those annotations, where jeer's parser refuses them with `illegal start of type` at the annotations (fixtures reject-varargs-annotation-creator-pushback and reject-varargs-type-argument-annotated-creator). gjf's typed parameter visit (task 168a3a) writes a varargs parameter's annotations from the typed tree, so once the parser reads these as javac does, GJF's token check is what rejects them. Split from task 168a3a, as it needs the parser to read them first. Depends on task 168b10: until gjf visits an array creation from the typed tree, the projection weaves the dropped annotation back where it stands, so jeer formats the first form, and the second's annotation would stand twice in the projection.

## Done when
- The parser reads the pushed-back annotations as the varargs parameter's annotations, as javac's formalParameter does, with a small test of each tree
- reject-varargs-annotation-creator-pushback and reject-varargs-type-argument-annotated-creator pass with GJF's token check message and line (`expected token: '@'; generated { instead`), with a row in `when_format_with_oracle_rejected_fixtures_then_returns_the_oracle_message` and in `when_gjf_pipeline_with_oracle_rejected_fixtures_then_returns_the_oracle_line`
- Every fixture and the dev corpus pass
