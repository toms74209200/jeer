# Read types with the typed combinators

Bounded context: `parser` (`src/parser.rs`, `src/parser/`).

Types as javac's parser reads them in TYPE mode: primitive and class types, type arguments with wildcards and bounds (a closing `>>`, `>>>`, `>=`, `>>=`, `>>>=` split into one `>` and the rest, §8.2), array dimensions with annotations, type annotations, `void` where javac takes it, and the restricted names (`var`, `yield`, `record`, `sealed`, `permits`, `_`) as types whose constructor is the check (§8.5), so the sites that reject them are the type's uses.

## Done when
- `parse` reads these constructs through the combinators into types of their own, projected into the current tree as task 161 does, with small tests per construct, and the first parser's procedures for them are gone
- Every fixture and the dev corpus pass as before
