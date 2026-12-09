# Read pushed-back annotations as a varargs parameter's annotations

Bounded context: `parser` (`src/parser.rs`, `src/parser/`).

A varargs parameter whose type holds a creator with annotations after its brackets (task 166d, checked on the oracle): javac's formalParameter takes the pushed-back annotations as varargs annotations, so its parser accepts `void f(String @A(x = new int[] @B {}) ... y)` and `void f(List<@A(new int[] @B {}) String> ... y)`, and GJF's token check rejects both (`expected token: '@'; generated { instead`), as javac's tree moves or drops those annotations, where jeer's parser refuses them with `illegal start of type` at the annotations (fixtures reject-varargs-annotation-creator-pushback and reject-varargs-type-argument-annotated-creator). gjf's typed parameter visit (task 168a3a) writes a varargs parameter's annotations from the typed tree, so once the parser reads these as javac does, GJF's token check is what rejects them. Split from task 168a3a, as it needs the parser to read them first.

Depends on task 168b13 (gjf visits annotation values from the typed tree), formerly cut as 167o with a dependency on task 168b10. A port of the parser alone was tried and reverted: with it both fixtures were formatted instead of rejected, because gjf still visits annotation values from the `Node` projection, which weaves `@B` back where it stands, so GJF's token check finds nothing to reject. Until 168b13, gjf cannot reject these, whatever the parser reads.

## Port hints (from the reverted attempt)
In `ParameterTypeGrammar` (src/parser/declarations.rs), javac's formalParameter (JavacParser.java 5406-5433):
- The pushed-back annotations become the varargs annotations
- Annotations written directly before `...` win: term3's ELLIPSIS arm (1656-1658), term3Rest (1884-1886) and bracketsOpt (2476-2478)
- Otherwise the annotations are read again from where they were pushed back in the type
- The exception is a bare class name: the ELLIPSIS arm at 1657 assigns empty `annos`, which drops the inner annotations
- `Parameter::Formal` and `Component` carried `Placed { BeforeEllipsis, InType }`, and InType annotations stayed out of the weave

With that port, the second fixture printed two spaces before `...`, likely a gjf varargs annotation printing issue. Check this once the port runs after 168b13; if it is gjf's, it becomes a gjf task file.

## Oracle findings (JDK 25)
Each of these gives `expected token: '@'; generated { instead` at L1/L2:
- `java.lang.@A(new int[] @B {}) String ... y`
- `java.lang.@A(new int[] @B {}) String[] ... y`
- `List<@A(new int[] @B {}) String> @C ... y`
- Record components: `record R(List<@A(new int[] @B {}) String> ... y)` and `record R(String @A(x = new int[] @B {}) ... y)`
- Explicit lambda parameters: `(List<@A(new int[] @B {}) String> ... y) -> 1` and `(String @A(new int[] @B {}) ... y) -> 1`. These go through src/parser/lambdas.rs, a separate path, and are task 168b13b

Without `...`, `List<@A(new int[] @B {}) String> y` gives `illegal start of type`.

## Done when
- The parser reads the pushed-back annotations as the varargs parameter's annotations, as javac's formalParameter does, for method parameters and record components, with a small test of each tree
- Fixtures for the qualified type name forms (`void f(java.lang.@A(new int[] @B {}) String ... y)`, `void f(java.lang.@A(new int[] @B {}) String[] ... y)`), the form with annotations written directly before `...` (`void f(List<@A(new int[] @B {}) String> @C ... y)`) and the record component forms (`record R(List<@A(new int[] @B {}) String> ... y)`, `record R(String @A(x = new int[] @B {}) ... y)`) are added first, in a fixtures task of their own (§8.7) merged before the implementation, and pass
- reject-varargs-annotation-creator-pushback, reject-varargs-type-argument-annotated-creator, the qualified type name, direct annotation and record component fixtures pass with GJF's token check message and line (`expected token: '@'; generated { instead`), each with a row in `when_format_with_oracle_rejected_fixtures_then_returns_the_oracle_message` and in `when_gjf_pipeline_with_oracle_rejected_fixtures_then_returns_the_oracle_line`
- The two spaces before `...` seen in the reverted attempt are checked; if they remain and are gjf's, a gjf task file records them
- Every fixture and the dev corpus pass
