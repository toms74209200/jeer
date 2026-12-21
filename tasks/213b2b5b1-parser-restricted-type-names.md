# Reject a restricted type name wherever javac reads a type with `parseType()`

Bounded context: `parser` (`src/parser/`). Depends on no task.

javac's `parseType()` rejects `var`, `yield`, `record`, `sealed` and `permits` when the type it reads is that bare name or an array of it, with `'<name>' is not allowed here`; a qualified name (`a.var`) stays valid. jeer rejects it in a cast, an `instanceof` and a field type, but accepts it in the positions below, which the oracle rejects for each of the five names (shown here with `var`; the oracle rejects `yield`, `record`, `sealed` and `permits` in every one of them alike, and accepts `a.var`, `a.yield`, `a.record`, `a.sealed` and `a.permits` as a class's supertype):
- a class's `extends` clause: `class A extends var {}`, `class A extends var[] {}`
- a class's, an interface's, an enum's and a record's supertype list: `class A implements var {}`, `interface A extends var {}`, `enum E implements var {}`, `record R() implements var {}`
- a type parameter bound, first or after `&`: `class A<T extends var> {}`, `class A<T extends B & var> {}`
- a type argument and a wildcard bound: `class A { List<var> x; }`, `class A { List<? extends var> x; }`
- a creator's type argument: `class A { Object o = new B<var>(); }`
- a method call's explicit type argument: `class A { void f() { this.<var>m(); } }`

Task 213b2b5b2 decides a reference's type by the `extends` clause that `parser::parse` reads, so it waits for this one.

## Done when
- jeer rejects each input above, with each of the five names, with the oracle's message, and still formats a qualified restricted name in the same positions
- Oracle fixtures of our own in the gjf table cover each position above on both sides
