# Decide a generic type in an expression as javac's isUnboundMemberRef does

Bounded context: `parser` (`src/parser.rs`, `src/parser/`).

In an expression, javac's term3 decides whether a name with type arguments is a type by isUnboundMemberRef's token scan (JavacParser 1908-1953): it walks the tokens after the `<`, through names, `@` and annotation values in parentheses, and ends as not a type at any token outside its list, `void` among them; a depth-0 `>` is a type only before `.`, `[` or `::`, and not before anything else. jeer's primary probes the type with `unchecked_type(Self::expression_argument)` instead, which reads `void` nowhere, so it differs where the scan's answer does. Found in task 155cnea's review and moved here by task 155cnec's fixtures task, oracle against jeer, in a method body with the `void` on its own line:
- `r = B<A>.C<` then `void` then `>::m;`: the oracle formats it (the scan ends at `B<A>`'s `>` before `.` and reads the rest in TYPE mode), against `3:13: illegal start of expression`
- `r = B<` then `@A void` then `>::m;`: `L4 ... illegal start of expression` against `4:12: illegal start of type` (`4:31` in the comment fixture)

## Done when
- The oracle fixtures `void-qualified-generic-method-reference-after-{newline,comment}` and `reject-void-annotated-generic-method-reference-after-{newline,comment}` pass
- primary decides a typed name as isUnboundMemberRef does, and `Parser::expression_argument` (`src/parser/types.rs`, called from `primary`'s probe and `expression_type` in `src/parser/expressions.rs`) is deleted, every type site reading with `type_or_void`
- Task 155cnf's `g(a<b> @A []::new);` is checked against the scan: its `>` is followed by `@`, so the scan says not a type, which may settle that case here; if it does, 155cnf's file is updated in the same PR
