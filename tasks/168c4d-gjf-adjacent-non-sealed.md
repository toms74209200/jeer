# Join non-sealed's tokens without looking items up by index

Bounded context: `gjf` (`src/gjf.rs`, `src/gjf/`).

The parser gives `non-sealed` as three `Modifier::Keyword` items and accepts it only when `non`, `-` and `sealed` touch (`src/parser/modifiers.rs` checks `non.end == minus.start` and `minus.end == sealed.start`). gjf's modifier visit (`src/gjf/visitor/declarations.rs`) takes the two items after a `non` keyword by index and returns `Unformatted::Deferred` when they are missing or not keywords, which no parsed input reaches.

## Done when
- The modifier visit puts no break between a keyword modifier and a keyword modifier just before it when their tokens touch, and a break otherwise, so it reads no item by index and returns no `Unformatted::Deferred`; both cases are reached by fixtures. Only two keyword tokens can touch inside `non-sealed`; an annotation that touches the keyword after it keeps its break
- An oracle fixture pins `public @A()final class C {}`, which GJF on JDK 25 prints as `public @A final class C {}`, and `public @A()non-sealed class C {}`, which it prints as `public @A non-sealed class C {}`
- No parser type changes
- Every gjf and gjf-reflow fixture and the dev corpus pass
