# Write the type of a resource without the level of its dimensions

Bounded context: `gjf` (`typed_declare_one` of `src/gjf/visitor/declarations.rs`).

For a resource with `// d` after its type and an initializer too long for its line, the oracle puts the initializer at the indentation of the name, while jeer indents it by four more. With `d`, `e` and `f` written 40 times each in `class A { void f() { try (B // d`, a newline and `c = d(e, f)) { } } }`:

```java
    try (B // d
        c =
        dddddddddddddddddddddddddddddddddddddddd(
```

```java
    try (B // d
        c =
            dddddddddddddddddddddddddddddddddddddddd(
```

GJF's rule: `visitTry` calls `declareOne` with an empty `typeWithDims`, so the type is scanned alone. `visitVariables` passes the type with its dimensions, and there `declareOne` opens a level with `plusFour` around the dimensions, even when there are none. `OpsBuilder.build` inserts the comment of the type after the closes that follow it. For a resource the break before the name comes right after the forced break of the comment, so `build` drops it, the tag of that break stays unset, and the initializer gets no indentation. For a local variable the empty level comes between the two, so the break stays and its tag is set.

`typed_declare_one` writes the type of both with `local_type`, which always adds that level.

An array type of a resource goes through `visitArrayType`, which opens one level with `plusFour` around the element type and the dimensions together. The dimensions after the name of the resource belong to its type in javac, so `B c[]` has that level too. `local_type` puts the element type outside the level of the dimensions, so a long generic array type breaks at another place even without a comment:

```java
    try (Mmmmmmmmmmmmmmmmmmmmmmmmmmmmmmm<
                    KKKKKKKKKKKKKKKKKKKKKKKKKKKKKK, VVVVVVVVVVVVVVVVVVVVVVVVVVVVVV>
                []
```

```java
    try (Mmmmmmmmmmmmmmmmmmmmmmmmmmmmmmm<
                KKKKKKKKKKKKKKKKKKKKKKKKKKKKKK, VVVVVVVVVVVVVVVVVVVVVVVVVVVVVV>[]
```

Measured at master 4314c90f, with a resource alone and with a second one after it, and with no modifier, `final` or an annotation:

| source | jeer |
| --- | --- |
| `// d` on the line of the type `B`, `B<C>`, `B.D`, `@X B`, `int` or `a.b.C`, with an initializer that does not fit | differs |
| the same with the type `var`, `B[]`, `B @X []` or `B<C>[]` | agrees |
| the same with the type `B` or `B<C>` and the name `c[]` or `c[][]` | agrees |
| a generic type too long for its line, with dimensions after it or after the name, with or without a comment | differs |
| the same with an initializer that fits | agrees |
| `// d` on a line of its own, `/* d */`, `/** d */`, or no comment, with a type that fits | agrees |
| a local variable or a field with the same comments | agrees |

A throwaway change that writes the type of a resource with `typed_type_or_void` made every row agree but those of a name with dimensions, which need the level of the array type as well.

## Done when
- Each row that differs gives the oracle's output, and each row that agrees still does
- Oracle fixtures of our own in the gjf table cover a line comment after the type of a resource with a long initializer, for a type with and without dimensions, and a long generic type with dimensions after it and after the name, and white-box tests check the levels of the type of a resource and of a local variable
- The dev corpus still matches every file, and every fixture passes
