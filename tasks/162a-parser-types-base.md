# Read primitive, class and array types with the typed combinators

Bounded context: `parser` (`src/parser.rs`, `src/parser/`).

Task 162-parser-woven builds the bridge from the combinators into the first parser (`Legacy`) and reads annotations and dimensions through it. This task reads the rest of a type but its type arguments, which task 162b reads: primitive and class types with their annotations and members (`a.@A b`), array types, `void` where javac takes it, javac's `illegal start of type`, and the names javac's ident() rejects as a class type's name (`_` with its UnderscoreAsIdentifier, UseOfUnderscoreNotAllowedNonVariable and, before `[`, UseOfUnderscoreNotAllowedWithBrackets messages; `assert`; `enum`) at the token, and the restricted names (`var`, `yield`, `record`, `sealed`, `permits`) as types whose constructor is the check (§8.5): a class type's simple name is classified when it is read, and a type that is not a restricted name is a type of its own built only by that check, so the sites that reject them (`declared_kind`, `pattern`, `variable_type_of`, `unannotated_type`'s callers) are its uses and no site spells the name again. Type arguments inside these types are still read by the first parser's `type_arguments` through `Legacy`.

## Done when
- `parse` reads these constructs through the combinators into types of their own, projected into the current tree as task 161 does, with small tests per construct, and the first parser's procedures for them (`ty`, `type_or_void`, `type_start`, `void_type`, `unchecked_type`, `type_base`, `restriction`, `unannotated_type`, `dimensions_of`, `single_name`, `primitive_type`, `class_type`, `class_type_name`, `array_type`) are gone
- Every fixture and the dev corpus pass as before
