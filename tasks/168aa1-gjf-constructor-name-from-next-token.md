# Print a constructor's name from the next input token

Bounded context: `gjf` (`src/gjf.rs`, `src/gjf/`). Found by task 168aa, whose constructor-shaped forms task 168aa2 reads once this task prints their name as GJF does.

GJF's visitMethod prints a constructor's name, javac's `<init>`, as the next token of the input, `builder.peekToken().get()` (JavaInputAstVisitor.java 1587-1591), not as the name javac read. For an ordinary constructor the two are the same token. They differ for a constructor-shaped member whose name is not the class's, with annotations after its type parameters: javac reads `<T> @Q B() {}` (in a class body other than `B`'s, or at the top level of an implicit class) as a constructor with the annotations after the type parameters appended to its modifiers (JavacParser.java 4783-4788 and 4805-4811 in a class body, 4893-4898 and 4932-4938 at the top level, with InvalidMethDeclRetTypeReq, a diagnostic GJF's Formatter.errorDiagnostic ignores, Formatter.java 138-140). The return type is null, so visitMethod never prints them as `returnTypeAnnotations` (1558, 1570-1573), and the next input token at the name is their `@`: GJF prints `@` as the name, then `(`, and its token check fails with `expected token: 'Q'; generated ( instead`.

jeer's `typed_method` (`src/gjf/visitor/declarations.rs`) prints `method.name.token` for every method, so with the parser tree of task 168aa2 it fails the token check at the name instead, with `expected token: '@'; generated B instead` (found by task 168aa's first attempt).

The parser tree task 168aa2 will build for these forms: `Returns::Constructor`, with the annotations after the type parameters appended to `Method.modifiers` after the leading ones, as javac's `mods`; the projection keeps the `Modifiers` node to the annotations before the type parameters and places the appended ones in a node after the `TypeParameters` node (putting them in the `Modifiers` node panics in weave with `slice index starts at 15 but ends at 7`), so `typed_method` does not print them.

## Done when
- `typed_method` prints a `Returns::Constructor` method's name as the next input token at that point, as GJF's `builder.peekToken()`, and every other method's name as today
- A white-box test builds the constructor shape above by hand, as `when_compilation_unit_with_a_top_level_method_annotated_after_type_parameters_then_returns_its_token_check_rejection` in `src/gjf.rs` does from a parse the parser reads today, and checks the token check's message `expected token: 'Q'; generated ( instead`
- reject-top-level-constructor-type-parameters-then-annotation-after-{newline,comment} and reject-member-constructor-type-parameters-then-annotation-after-{newline,comment} keep passing, still by the parser's rejection, which task 168aa2 replaces with this task's token check
- Every fixture and the dev corpus pass
