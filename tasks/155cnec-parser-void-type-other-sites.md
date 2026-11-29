# Read void as a type at the other TYPE-mode sites as javac does

Bounded context: `parser` (`src/parser.rs`, `src/parser/`).

In TYPE mode javac's term3 passes `void` on as `TypeIdent(VOID)` with no dimensions, for Attr to reject. Task 155cnea reads it so as a cast's type, an instanceof type and a type argument, through `type_or_void`; the other TYPE-mode sites still read a type with `ty()`, and `type_or_void` looks only at the first token, so annotations before `void` are not read. Found in task 155cnea's review, oracle against jeer, each in a method body unless noted:
- a cast's intersection bound: `x = (A & void) y;` and `x = (A & @B void) y;` format, against `illegal start of type`; `x = (A & void[]) y;`: `')' expected` against `illegal start of type`
- annotations before `void`: `List<@A void> l;`, `x = (@A void) y;` and `this.<@A void>g();` format, against jeer rejecting them
- wildcard bounds: `List<? extends @A void> l;` formats, against jeer rejecting it (`List<? extends void> l;` and `List<? super void> l;` format as the oracle does since task 155cnea; their fixtures guard that)
- in an expression, javac's isUnboundMemberRef (1908-1953) decides whether `B<...>` is a type by a token scan that `void` ends and a depth-0 `>` before `.`, `[` or `::` decides; jeer's primary probes the type instead: `r = B<A>.C<void>::m;` formats in the oracle, against `3:13: illegal start of expression`, and `r = B<@A void>::m;` gives `L3 ... illegal start of expression` against `3:14: illegal start of type`
- a type parameter bound `class B<T extends void> {}` (top level) and a lambda parameter `r = (void x) -> {};` format, against jeer rejecting them

## Done when
- Oracle fixtures, added in a fixtures task first, cover each case above across a newline and a comment, and pass
- The parser reads each as javac does, formatting the accepted ones and reporting the others with javac's message at javac's line
