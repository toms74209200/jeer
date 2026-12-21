# Reject a restricted type name wherever javac reads a type with `parseType()`

Bounded context: `parser` (`src/parser/`). Depends on no task.

javac's `parseType()` rejects `var`, `yield`, `record`, `sealed` and `permits` when the type it reads is that bare name or an array of it, with `'<name>' is not allowed here`; a qualified name (`a.var`) stays valid. jeer rejects it in a cast, an `instanceof` and a field type, but accepts it in a class's or interface's `extends` and `implements` clause, a type argument, a wildcard bound and a type parameter bound. The oracle rejects `class A extends var {}`, `class A extends var[] {}`, `class A extends record {}`, `class A extends sealed {}`, `class A extends permits {}`, `class A implements var {}`, `interface A extends var {}`, `class A { List<var> x; }`, `class A { List<? extends var> x; }` and `class A<T extends var> {}`, which jeer formats.

Task 213b2b5b2 decides a reference's type by the `extends` clause that `parser::parse` reads, so it waits for this one.

## Done when
- jeer rejects each input above with the oracle's message, and still formats a qualified restricted name in the same clauses
- Oracle fixtures of our own in the gjf table cover each clause on both sides
