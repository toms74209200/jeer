# Read pushed-back annotations as an explicit lambda varargs parameter's annotations

Bounded context: `parser` (`src/parser.rs`, `src/parser/`).

An explicit lambda parameter that is varargs, whose type holds a creator with annotations after its brackets. javac reads these as it reads a method's varargs parameter (formalParameter, JavacParser.java 5406-5433; see task 168b13a), and GJF's token check then rejects them, as javac's tree moves or drops those annotations. Checked on the oracle (JDK 25):
- `(List<@A(new int[] @B {}) String> ... y) -> 1` gives `expected token: '@'; generated { instead`
- `(String @A(new int[] @B {}) ... y) -> 1` gives `expected token: '@'; generated { instead`

jeer's parser refuses both today with `illegal start of expression`, as explicit lambda parameters go through src/parser/lambdas.rs, a separate path from `ParameterTypeGrammar`. Split from task 168b13a. It sorts after 168b13a, as it reuses the reading of pushed-back annotations that 168b13a adds, and after 168b13, as gjf visits annotation values from the typed tree only from there, so GJF's token check can reject these.

## Done when
- Fixtures for both lambda forms are added first, in a fixtures task of their own (§8.7) merged before the implementation
- The parser reads the pushed-back annotations as the explicit lambda varargs parameter's annotations, as javac's formalParameter does, with a small test of each tree
- Both fixtures pass with GJF's token check message and line (`expected token: '@'; generated { instead`), each with a row in `when_format_with_oracle_rejected_fixtures_then_returns_the_oracle_message` and in `when_gjf_pipeline_with_oracle_rejected_fixtures_then_returns_the_oracle_line`
- Every fixture and the dev corpus pass
