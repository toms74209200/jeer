# Check that no match arm covers a crate enum with a catch-all

Bounded context: `scripts` (`scripts/`, `tools/`, `.shampoo/checks/`).

The sum-types policy says "No `_ =>` arm over an enum of our own: the compiler then checks that every case is covered", but only the review checks it. It is the most frequent design `must` of the latest forty tasks (fourteen sum-types findings in shampoo's stats), each one a review round: a `_ =>` arm over a crate enum, or a `_` standing for one inside a tuple pattern (`(Comma, _)` over `(TokenKind, Arity)`, `(_, TypeContext::Record)`). Found in shampoo's review-workflow after task 155cni's fixtures (#189), in the reviews of tasks 155cnem (#179), 155cnen (#182), 155cnh (#186) and 155cng (#184).

Clippy's `wildcard_enum_match_arm`, which `scripts/lint.sh` can turn on, sees only an arm's top-level pattern and fires on std and external enums too, so it misses the tuple cases and needs per-site allows. The compiler knows each pattern's type, so a dylint lint beside `tools/branching-results` can cover the policy line itself: a catch-all pattern whose type is an enum defined in the crate, where a catch-all is a `_`, a binding with no sub-pattern (`other =>`, `x @ _`), or a `..` rest that stands for such an enum's field, at an arm's top level, in a tuple position or in an enum variant's field, unless the arm's other patterns already name every variant. The task weighs clippy's lint first, and writes the dylint lint for what it leaves.

## Done when
- A lint in `tools/` reports such a catch-all with the policy line; small tests cover a `_` at an arm's top level, in a tuple position and in an enum variant's field, a catch-all binding and a `..` rest, and a std or external enum it leaves alone
- A check in `.shampoo/checks/` runs it on the lines a task adds (the existing catch-alls are a baseline, as `scripts/mut-baseline.txt` is for check-mut), and `shampoo guard` reports it at the edit
