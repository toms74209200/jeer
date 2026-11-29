# Read void as a type at the other TYPE-mode sites as javac does

Bounded context: `parser` (`src/parser.rs`, `src/parser/`).

In TYPE mode javac's term3 passes `void` on as `TypeIdent(VOID)` with no dimensions, for Attr to reject. Task 155cnea reads it so as a cast's type, an instanceof type and a type argument, through `type_or_void`; the other TYPE-mode sites still read a type with `ty()`, and `type_or_void` looks only at the first token, so annotations before `void` are not read. Found in task 155cnea's review, oracle against jeer, each in a method body unless noted, with the `void` on its own line:
- a cast's intersection bound: `x = (A &` then `void` then `) y;` and `x = (A &` then `@B void` then `) y;` format, against `illegal start of type`; `x = (A & void` then `[]) y;`: `L3 ... ')' expected` at the end of the `void` against `illegal start of type` (the spelling of the token is task 155j's, whose Done-when names these fixtures too)
- annotations before `void`: `List<` then `@A void` then `> l;`, `x = (` then `@A void` then `) y;` and `this.<` then `@A void` then `>g();` format, against `illegal start of type`
- a wildcard bound: `List<? extends` then `@A void` then `> l;` formats, against `illegal start of type` (`List<? extends void> l;` and `List<? super void> l;` format as the oracle does since task 155cnea)
- a type parameter bound at top level, `class B<T extends` then `void` then `> {}`, and a lambda parameter, `r = (` then `void x` then `) -> {};`, format, against `illegal start of type`

Whether `B<...>` in an expression is a type, which javac decides by isUnboundMemberRef's token scan, is task 155cned's, with its fixtures.

## Done when
- The oracle fixtures of each case above, across a newline and a comment, pass
- The parser reads each as javac does, formatting the accepted ones and reporting the intersection array at javac's line
