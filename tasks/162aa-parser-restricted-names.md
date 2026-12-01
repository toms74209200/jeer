# Read return types and restricted type names with the typed combinators

Bounded context: `parser` (`src/parser.rs`, `src/parser/`).

Task 162a reads primitive, class and array types through the combinators, with a class type's simple name as a plain name; the first parser's `type_or_void`, `type_start`, `void_type`, `restriction`, `unannotated_type`, `dimensions_of` and `single_name` still read `void` and check the restricted names on the woven tree. This task reads `void` where javac takes it (a return type, a type argument, a cast's or a lambda parameter's `void`), and the restricted names (`var`, `yield`, `record`, `sealed`, `permits`) as types whose constructor is the check (§8.5): a class type's simple name is classified when it is read, and a type that is not a restricted name is a type of its own built only by that check, so the sites that reject them (`declared_kind`, `pattern`, `variable_type_of`, `unannotated_type`'s callers) are its uses and no site spells the name again. The callers that read facts from the woven tree (a resource's last type arguments, an array resource's generic or primitive base, an expression type's annotated dimension) read them from the typed value instead.

## Done when
- `parse` reads these through the combinators into types of their own, with small tests per construct and per restriction, and the first parser's `type_or_void`, `type_start`, `void_type`, `restriction`, `unannotated_type`, `dimensions_of` and `single_name` are gone
- The callers that read facts from the woven tree (`bare_resource`'s last type arguments, `array_resource`'s generic or primitive base, `expression_type`'s annotated dimension) read them from the typed value
- Every fixture and the dev corpus pass as before
