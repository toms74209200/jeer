# Write the array type of several declarators without a level of its own

Bounded context: `gjf` (the arms for several declarators of `typed_variables` and of the fields in `src/gjf/visitor/declarations.rs`).

When one type stands before several names and the line breaks before its dimensions, the oracle puts the dimensions four columns deeper than the type, while jeer puts them eight deeper. With `K` and `V` written 40 times each in `class A { Map<K, V>[] // d`, a newline and `c, c2; }`:

```java
      [] // d
      c,
      c2;
```

```java
          [] // d
      c,
      c2;
```

GJF's rule: `visitVariables` calls `declareMany` for more than one fragment. That function opens `plusFour` and `ZERO`, scans the type without its dimensions and calls `maybeAddDims` right there. Only `declareOne` opens a further `plusFour` around the dimensions. jeer writes the type of several declarators with `field_type` and `local_type`, which are the port of `declareOne` and always add that level.

Measured on the branch of the task of resources (master 4314c90f with that change), as a field, a local variable without and with initializers, and the first part of a `for`:

| source | jeer |
| --- | --- |
| a generic type too long for its line with `[]`, `[][]` or ` @X []`, where a break falls before the dimensions | differs |
| the same type with a `// d` or `/* d */` after it that no longer fits | differs |
| a qualified name of 81 characters with `[]` and a comment after it that no longer fits | differs |
| `B[]`, `B<C>[]`, `T[]` with a name of 66 characters, without a comment | agrees |
| `B[]` or `B @X []` with a block comment of two lines after it, before a name that does not fit | differs |
| `B[]` or `B<C>[]` with a block comment after it that does not fit | differs |
| any type without dimensions | agrees |
| one declarator, whatever the type | agrees |

A throwaway change that wrote the base and the dimensions with no level between them made every row agree.

## Done when
- Each row that differs gives the oracle's output, and each row that agrees still does
- Oracle fixtures of our own in the gjf table cover a broken array type of several fields and of several local variables, with and without a comment
- The dev corpus still matches every file, and every fixture passes
