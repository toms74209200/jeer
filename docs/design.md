# jeer: A Spotless-Compatible Java Formatter in Rust — Design Doc

- Status: Accepted
- Created: 2026-11-16
- Name: `jeer`
- Related: [jeer Development Process](development.md) — how we build jeer with agents

This document describes the product: why it exists, what it is, how it is used, and how it is designed. How we go about building it is covered in the development process document.

| Part | Question |
|---|---|
| I. Why | Why build this, and what value does it deliver? |
| II. What | What exactly is the product, and what must it satisfy? |
| III. Usage | How is the product used? |
| IV. Solution Design | How is the product built internally (architecture)? |

---

# Part I. Why

## 1. Motivation: a fast inner loop for agentic coding
The value of jeer is **speeding up the inner loop of agentic coding (edit → format → lint → verify) for Java**. The requirements are very different from a human formatting once on save.

- **Orders of magnitude more invocations**: agents run the formatter and linter from a hook after every edit. That is tens to hundreds of runs per task
- **Parallelism**: with many agents running at once, one JVM starts per agent, competing for memory and CPU
- **Ephemeral environments**: cloud sandboxes and containers start from a clean slate every time, so a warm Gradle daemon or cache cannot be assumed. JVM cold start, mostly hidden in a human's dev environment, is paid in full on every run
- **Latency is cost**: even one second per format becomes significant loop time and tokens when multiplied by hundreds of runs and the number of parallel agents

Formatters and linters, alongside types and compilers, check agent output deterministically. If they are fast, they can run on every iteration of the inner loop, which makes the grounds for trusting agent output cheap.

## 2. Problem

### 2.1 The state of Java formatters
In JS (Prettier → Biome / Oxfmt) and Python (Black → Ruff), fast Rust-based formatters have been replacing the incumbents. Nothing similar has happened for Java.

### 2.2 Why they are slow
A formatter for Java code does not have to be written in Java. Yet all mainstream Java formatters happen to run on the JVM.

| Formatter | Implementation | Notes |
|---|---|---|
| google-java-format (GJF) | Java | Reuses the javac parser from the running JDK |
| palantir-java-format | Java | Fork of GJF |
| Eclipse formatter | Java | Part of Eclipse JDT |
| IntelliJ formatter | Java/Kotlin | Part of the IDE |
| prettier-plugin-java | JS | The exception: not on the JVM |

Most of the slowness comes not from formatting itself but from the JVM: every launch initializes the JVM and loads classes, and the work finishes before the JIT speeds it up. Invoking it one file at a time pays this every time.

### 2.3 Why nobody has built one yet (speculation)
- Many Java developers are satisfied with IntelliJ's built-in formatter
- Builds assume a long-running daemon, which hides startup cost
- Java has no company whose business is fast tooling (as VoidZero and Astral are for JS/Python)
- A parser that handles Java syntax correctly only existed on the Java side (javac / JDT)

### 2.4 Prior art
- **Oxfmt**[1] (JS/TS, Rust): about 30x faster than Prettier, with a focus on compatibility
- **Ruff formatter**[2] (Python, Rust): over 30x faster than Black, with >99.9% compatibility
- **ktrs**[3] (Kotlin, Rust): output identical to ktfmt, drop-in binaries, under 10 ms per file. The direct precedent for this approach, in Kotlin

## 3. Goals

### 3.1 Product goals
1. Output **byte-identical to Spotless (Java)**
2. A single native binary with no JVM, fast enough for **the agent's inner loop** (§5)
3. Projects with an existing Spotless configuration can switch over with zero output diff
4. An agent-friendly interface (§6)

### 3.2 Non-goals
- Inventing a new code style (the goal is strictly compatibility)
- Compiler features such as type checking or name resolution; porting javac / JDT as a whole
- Supporting the `eclipse()` step in the early phases
- IDE plugins (LSP etc. are future considerations)

### 3.3 Future scope: linter
Given the motivation, the real prize after the formatter is a fast linter: a subset of Checkstyle / PMD / Error Prone rules, starting with rules decidable from syntax alone. The parser, CST, and instrumentation built for the formatter carry over directly. Rules that need type information are a separate consideration.

---

# Part II. What

## 4. Scope: defining "Spotless-compatible"

Spotless itself is not a formatter; it runs a sequence of formatting steps. Compatibility is therefore defined per step.

| Step | Difficulty | Phase | Notes |
|---|---|---|---|
| `trimTrailingWhitespace` / `endWithNewline` / `toggleOffOn` | Easy | 1 | |
| `importOrder` | Easy | 1 | |
| `removeUnusedImports` | Medium | 1 | Javadoc `{@link}` etc. count as usages |
| `googleJavaFormat()` | Medium–Hard | 1 | **The core.** Includes long-string reflow and Javadoc formatting |
| `licenseHeader` / `formatAnnotations` | Easy–Medium | 2 | |
| `palantirJavaFormat()` | Medium–Hard | 3 | Implemented as a diff against GJF |
| `eclipse()` | Hard | 4+ | Hundreds of settings; combinatorial explosion |

**jeer reproduces the latest GJF release, run on the latest JDK LTS.** GJF uses internal javac APIs from the running JDK, so the JDK is part of the target. When GJF publishes a new release, jeer follows it.

GJF bugs are reproduced too, since the goal is byte-identical output (§3.1).

Compatibility includes error behavior: on input GJF rejects, jeer must also refuse to format.

## 5. Performance requirements (provisional)
- Cold single file (including process startup): under 10 ms
- Agent post-edit hook (format + check): under 20 ms per run, with no significant p99 degradation at 64-way parallelism
- Whole project: an order of magnitude faster than Spotless with a warm Gradle daemon
- Complexity: near-linear in input size, including pathological input (deep nesting, long method chains, huge files)
- Memory: proportional to file size; no resident process

---

# Part III. Usage

## 6. Interface

### 6.1 Expected callers
- Editor and agent post-edit hooks
- pre-commit
- CI

### 6.2 CLI
- `--stdin` / `--stdout`: format a just-edited buffer without writing it to disk
- `--check --format=json`: report files needing formatting, changed ranges, and syntax error locations in machine-readable form
- `--diff`: return changes as a unified diff
- A mode that only processes changed files (integration with `git diff`)

### 6.3 Failure behavior
- On syntax errors, never format and never write back broken output; report the error location clearly
- Distinct exit codes: already formatted / changed / syntax error / internal error. The caller must be able to tell "your code has a problem" from "the tool has a problem"

### 6.4 Configuration (open)
Either interpret the Spotless block in `build.gradle(.kts)` / `pom.xml`, or use a custom config file plus a migration tool. Interpreting the Gradle Kotlin DSL is hard, so the latter may be more realistic.

---

# Part IV. Solution Design

## 7. Architecture

```
input .java
  ▼
[Lexer] ── token stream (comments, whitespace, newlines kept as trivia; handles \uXXXX escapes)
  ▼
[Parser] ── lossless CST (syntax tree that can reproduce the original source exactly)
  ▼
[Pre-steps] removeUnusedImports / importOrder
  ▼
[Formatter] CST → Doc IR → printer
  ▼
[Post-steps] whitespace steps
  ▼
output
```

### 7.1 Bounded contexts
Each box above is a context with one module root (`src/<context>.rs`, `src/<context>/`). A context is changed only through its own root; other contexts use its public API and never see its internal types.

| Context | Owns | Public API |
|---|---|---|
| `lexer` | Unicode escapes, tokens, trivia, identifier characters | `scan(&str) -> Result<Lexed, LexError>`, and the types it returns: `Token`, `TokenKind`, `Keyword`, `Punct`, `TokenClass`, `identifier::{CharClass, class}`, `literal::string_value`, `Translated` with its `decoded` |
| `parser` | The lossless CST and its types (`parser::syntax`), and the typed tree it is projected from | `parse(&str) -> Result<Unit, ParseError>`, and the CST it returns: `Node`, `NodeKind`, `Element`; for the gjf visitor over the typed tree (tasks 168a to 168c), `Unit`'s `unit` and the declaration and statement types (`compilation_unit`, `type_declarations`, `declarations`, `blocks`, `control`, `switch`, `case_labels`, `modifiers`, `units`, `patterns`, `types`) with their fields, `Unrestricted`'s type read through `AsRef` only, as only the parser's restriction check builds one, `Lexeme` with its `token`, `literals`'s `Constant` (which `Head::Literal` holds and which derefs to its `Lexeme`) and `Floating`, with their fields, carrying a floating literal's value rounded to its precision (task 168b4e2a), and `Integral` and `Negated` (which `Head::Negative` holds and which derefs to its literal's `Lexeme`), with their fields, carrying an integer literal's value at its width, `int` or `long`, negated after a minus (task 168b4e5), the expression types (`operators`, `selectors`, `lambdas`, `creators`, `names`, `annotated`, `parens`, `instanceof`) with their fields for tasks 168b1 to 168b8, with `instanceof`'s `Referenced::continued` and `continued`'s `Operated`, `Conditioning` and `Enclosing`, with their fields, which hold the operators after a type test's method reference resolved by precedence, as the path from the reference outward, innermost first (task 168b8b5a0), with `lambdas`'s `impl From<&Declarations> for Option<(Kind, &Listed<Explicit>)>`, which gives an explicit lambda's parameter list tied to its kind, none for `()` (task 168b8b2b), and by name only the `Tree` those fields hold; each later task exposes only the constructs its visitor reads; and `pretty`'s `Printing` (an annotation with the decoded text), `Unprinted` (a tree the printer does not print yet) and `impl TryFrom<Printing<'_>> for String`, which prints an annotation as javac's Pretty does, for gjf's AssertionError message (task 168b8b0a); and `pretty`'s `Tree` (a tested type with the decoded text) and `impl TryFrom<Tree<'_>> for String`, which prints a type test's type as javac's Pretty does, for the parser's AssertionError message (task 168b8b1) |
| `steps` | One Spotless step per module (whitespace, importOrder, removeUnusedImports), the toggleOffOn fences, and the line-ending conversion they share | Each step module provides a `pipeline::Step`; `toggle::preserving` wraps a `Step` in a `Step` |
| `gjf` | Spotless's `googleJavaFormat()` step as its glue runs it: cleanups, the formatter, RemoveUnusedImports, ImportOrderer, reflow, and the step's options | `gjf::step(Options) -> pipeline::Step`, with `Options::default()` as Spotless's defaults; its staging (`Unformatted`) and its phases stay inside |
| `pipeline` | The step type, composing steps in order, the wrappers across steps (PaddedCell, tracing), the named profiles, placing a rejection at a line and column | `Step`, `Rejection`, `compose(Vec<Step>) -> impl Fn(&str) -> Result<String, Located>`, `Profile::pipeline()`, `Located::at(&str, Rejection) -> Located` |
| `config` | Reading a project's configuration into the steps it selects and their options | `parse(&str) -> Result<Spec, ConfigError>`; `pipeline` composes the steps of a `Spec` |
| `cli` | Arguments to what to read, what was read to what to write; pure | `plan(args) -> Result<Plan, Usage>` names the inputs as `io::Request`s (stdin, paths, the configuration, a git revision); `run(Plan, Inputs) -> Outcome` gives the outputs, the files to write and the exit code |
| `io` | The side effects of a run: stdin, stdout, files, directory walks, git | `Request` (what can be read), `read(&[Request]) -> Inputs` and `write(&Writes)`, which `src/main.rs` calls between `cli`'s two steps |
| `trace` | Spans, their clocks and allocation counts, and their records; a side-effect module behind a cargo feature, compiled out without it | `span(name, f)`, a wrapper any context composes around its own phase |

Rules that keep them bounded:
- A step is a function from text to text or a rejection: `Step = Box<dyn Fn(&str) -> Result<String, Rejection>>`. A rejection is at an offset in the step's input, or at a line and column the step reports itself (GJF reports errors after its cleanups in the cleaned text). A context that adds a step, or changes what its step does, changes only itself.
- Behavior across steps (fences, fixed points, tracing, check mode) is a wrapper from a step to a step (composition), so it is added in `pipeline` or `trace` without changing a step.
- `src/main.rs` is the imperative shell: `cli::plan`, `io::read`, `cli::run`, `io::write`, wrapped in `trace`'s process span. Only `io` and `trace` have side effects (`scripts/side-effect-modules.txt`); `trace` records nothing unless its feature is on.
- A context's internal types and staging never cross its root: `gjf` decides itself what to do with input it cannot format yet.

## 8. Parser
### 8.1 What the parser must reproduce
The requirement is not the JLS grammar but javac's parser as GJF runs it: the set of inputs it accepts, and for the rest the message and the position of its first error. The two differ: javac's parser accepts more than the JLS (what its attribution phase rejects passes, and GJF runs only the parser) and rejects some inputs the grammar admits, with messages of its own.

The first parser (a hand-written recursive descent over a mutable cursor, building a lossless untyped CST) took this set as a by-product. Of its 79 commits, 69 are bug fixes, each a case where it differed from javac. Read by their subjects, 19 accepted what javac rejects, 7 rejected what javac accepts, 22 gave another message or position, and 17 read another construct; two subjects fall in two of these classes and six in none (such as an expected token reported by its Rust name). Several fix the same fact again at another site ("at more sites", "at the other type sites", "elsewhere").

### 8.2 Where the difficulty is
The fixes cluster where Java added syntax over tokens that already had a meaning, to stay compatible with existing code: type annotations (11), type arguments (8), `var` (7), `void` as a type in an expression (6), lambdas (5), enums (5), restricted and contextual names (`_`, `sealed`, `record`, about 8). Statements present since 1.0 (`if`, `while`, `for`, `try`) have almost none. The number of keywords or constructs is not the cause: a reserved keyword is told apart by the lexer. The cause is ambiguity at a few points:

| Point | Readings |
|---|---|
| A type or an expression (`void.class`, `List<String>::new`, an annotated type) | type, expression |
| `(` | parenthesized expression, cast, lambda parameters |
| `<` | less-than, type arguments |
| `>>`, `>>>`, `>=`, `>>=`, `>>>=` | shift or comparison, or one or more closing type arguments (one token split) |
| A contextual keyword (`var`, `yield`, `record`, `sealed`, `permits`, `when`, `module`, ...) | identifier, keyword |
| `_` (a keyword token since Java 9) | unnamed variable or pattern, or a use javac rejects |
| A case label | pattern, expression |

javac resolves each by procedure (mode bits narrowed while a term is read, lookahead classifiers such as `analyzeParens`), and that procedure fixes where and how it reports an error. The first parser had no representation of an unresolved reading, so it probed and reparsed, recovered facts from the tree it had built, and checked restrictions at each site separately.

### 8.3 Constraint
A function is a proof (the functions policy, under Curry–Howard): its type states what the parsed input is, and its body establishes it. This rules out representing the parser the way javac or a table-driven LR automaton does. javac keeps what it has established in a mutable token state and mode bits, and returns a tree that may be a type or an expression; a table-driven LR parser keeps it in a state number and a stack, which takes GADTs or dependent types to type (typed LR stacks in Menhir[12], the Coq-validated LR parser of CompCert[13]). Recursive ascent[14][15], one function per LR state taking the known stack suffix as typed arguments, can be typed in Rust; what rules LR out is §8.1, as its states do not correspond to javac's decisions.

### 8.4 Options
| Family | What it teaches | Fit under §8.1–§8.3 |
|---|---|---|
| LR / LALR, generated (Knuth[6], DeRemer[7], yacc[8]; JDT's parser[39]) | The grammar is the one source; conflicts are found statically; disambiguation is declared apart from the grammar (Aho, Johnson & Ullman[9]); error messages can be data per state, checked for coverage (Jeffery's Merr[10], Menhir's `.messages`[11]) | Its states do not correspond to javac's decisions, so neither do its diagnostics (§8.1); only recursive ascent can be typed in Rust (§8.3) |
| LL / predictive, hand-written (Wirth[16]; javac) or derived (ANTLR's LL(*)[17], ALL(*)[18]) | Prediction can be derived from the grammar instead of written a second time by hand; contextual keywords as semantic predicates | javac's form is the procedure §8.3 rules out; a derived predictor needs the grammar as data |
| Operator precedence (Floyd[19], Pratt[20]) | Ambiguous tokens as a table keyed by the token and its left context; a new form is a row | Fits expressions; one part of a parser |
| PEG / packrat (Ford[21][22]) | Ordered choice makes ambiguity disappear by definition, and so hides it | The failure mode of the first parser's probes |
| Generalized and extensible parsing (Earley[23]; Tomita's GLR[24]; SDF[25] with Klint & Visser's disambiguation filters[26]; Van Wyk & Schwerdfeger's context-aware scanning in Copper[27], used with Silver attribute grammars in the extensible Java framework ableJ[28]; Schwerdfeger & Van Wyk's modular determinism analysis[29], which verifies that LALR(1) grammar extensions compose) | Grammar, disambiguation and lexing kept apart and composed; contextual keywords are an artifact of a separate lexer; language extension as grammar composition, checked statically | Diagnostics unrelated to javac's |
| Parser combinators (Wadler[30]; Hutton & Meijer[31]; Leijen & Meijer[32]; Swierstra & Duponcheel[33]) | Grammar, syntax type and parser are isomorphic: sequence is a product, choice a sum, repetition a list; committed choice puts errors where a predictive parser reports them; a deep (initial) embedding keeps the grammar as data, so the same grammar is run, analyzed for determinism, and mapped to diagnostics | Fits §8.3 directly |

Trees: a lossless untyped CST (Roslyn's red-green trees[34], rowan[35]) keeps the surface for editors but proves nothing, so every consumer checks its shape again; typed views over it (rust-analyzer[36]) return `Option` and still check; algebraic data types make the compiler list every consumer of a new construct; a tree indexed by phase (Trees that Grow[37]) holds an unresolved and a resolved reading as one family; attribute grammars[38] and JastAdd's extensible Java compiler[40] add Java's releases as modules.

### 8.5 Approach
- The grammar is held as code: a deep embedding of typed combinators, one generic type per combinator (`Seq<A, B>`, `Alt<A, B>`, `Map<P, F>`) carrying its output type, so the output type is the proposition and the combinator structure is the tag that other interpretations read. The combinators are data, not functions of their own: what branches is each interpretation (running the grammar, analyzing it for determinism, mapping its failures to diagnostics), one deep function per interpretation behind the grammar's types (the functions policy). No library, and no monadic bind where the grammar's structure must stay analyzable.
- Choice commits once a token is consumed, as in Parsec; it needs no backtracking where the first token decides.
- An ambiguity point of §8.2 is a type of its own, in the form javac's decision takes (§8.6): where javac reads before it decides, a cover reading of what the alternatives share, refined to one alternative by a function `Cover -> Result<Alternative, Diagnostic>` once the context decides; where javac decides before it reads (`(`, and a case label once its modifiers are read), a classifier whose sum type's variants guard the alternatives' readers.
- A restricted or contextual name at a site is a type whose constructor is the check, so the sites are the type's uses.
- A diagnostic is the proposition that failed and its position; if javac's messages are a function of these (§8.6), javac's message is data keyed by them.
- Comments, blank lines and layout, which javac's tree drops and a formatter needs, stay in the lexer's token stream, as GJF rebuilds its own token stream beside javac's tree; how a tree is joined to that stream is part of what the parser hands to other contexts (§8.6).
### 8.6 Open, and how each is settled
Each open question is settled before the code that depends on it, on the oracle's rejected fixtures unless its item says otherwise; the last item is decided:
- Whether javac's messages are a function of the failed proposition and the position (javac places some errors at the end of the previous token, others at the current one; its parser recovers and can report several, of which GJF's rejection shows the first). Settled in task 161, before the diagnostic type it shapes: for the package, import and module declarations, yes. Each failure is the proposition that failed (a token kind, a contextual word such as `with`, a name) and the rule of the javac call that reports it: `accept` reports at the end of the previous token, `syntaxError` at the current one; a name's message also depends on the token found there (javac's ident(): `_`, `assert`, `enum` and `this` have messages of their own, at the current token), and any failure at the end of the file is `reached end of file while parsing`. The rejected fixtures reject-qualified-name-{package,import,import-static,import-module,module,exports,requires,uses}-*, reject-{package,import,module}-name-*, reject-import-*-name-enum-*, reject-exports-to-name-enum-* and reject-module-directive-* all match on this model (`src/parser/grammar.rs`'s `Failure`, `Message` and `Rule`).
- Whether a cover refined after it is read reports javac's position and its first error where javac rejects in the middle of a term. Settled in task 164: yes, where javac itself reads before it decides, and only there. javac reads a type or an expression in EXPR | TYPE mode and narrows the mode at the token that decides, its MONKEYS_AT arm reads the annotated term before it checks the type arguments, term3Rest reads type annotations before it finds no `[`, and parseCaseLabel reads a label's modifiers (optFinal, with checkNoMods) before it classifies the rest; a cover read over that shared prefix and refined there reports javac's position when the refinement reports where javac's call does, the stored position for illegal(pos), the current token for illegal() and for checkNoMods (the token after the modifiers) and the end of the previous token for accept (`Rule::PreviousEnd`), with the end-of-file rule seeing the token javac stands on after the term (`Here` and `Rule::Earlier`, task 163b), and when the cover accepts every prefix the alternative accepts, so it fails no earlier than javac. The rejected fixtures that settle it: reject-type-arguments-annotated-{class-literal,select,method-reference}-after-newline, where javac reports at the token after the term (L4) and a check at the head, the first parser's, a line early; reject-annotation-{after-call,after-this,after-class-literal,before-select}, where term3Rest's illegal(annos.head.pos) comes after the term is read; reject-{static,public}-case-label-pattern-after-{newline,comment} and reject-final-case-record-pattern-after-{newline,comment}, where checkNoMods reports on a case label's modifiers, read before the label is classified. Where javac decides before it reads, `(` and a case label's rest, a cover read first would report where the alternative javac chose would not, so those are classifiers (the next item).
- How a lookahead classifier whose decision changes the diagnostic (`(` and case labels) is a proof rather than a bare decision. Settled in task 164: the classifier is javac's procedure, a function of the tokens, the mode and what was read before it, with no other parser state: analyzeParens over the tokens and the mode, and for a case label javac's `mods.flags != 0 || annotations nonEmpty || analyzePattern(0) == PATTERN`, the modifiers prefix having been read and checked first. It returns a sum type whose variants are javac's results (CAST, EXPLICIT_LAMBDA, IMPLICIT_LAMBDA, PARENS; a pattern or an expression), and the reader of each alternative is reached only through its variant, the variant holding what the classifier established that the reader needs, so no alternative is read without the decision that chose it. The mode that changes a decision is an argument of the classifier's type, not a flag read inside it: NOLAMBDA turns analyzeParens's Identifier `)` `->` row (2036) from IMPLICIT_LAMBDA into PARENS, and leaves its other rows, such as the depth-0 comma (2039), as they are. Each of the classifier's conditions is a row of its test table (`when_analyze_parens_with_each_token_it_decides_on_then_returns_javac_s_result`), so the decision is checked against javac's per token. The rejected fixtures that settle it: the 155h reject-parenthesized-* and reject-lambda-{void,annotated-void}-parameter and lambda parameter-without-name fixtures other than the varargs ones, whose errors come from the reader the classifier chose, and the case-label forms of task 155h, which jeer matches on javac's line and message; reject-lambda-varargs-parameter-without-name-*, reject-lambda-annotated-varargs-after-name and reject-lambda-parameter-annotation-before-name-* (analyzeParens chooses IMPLICIT_LAMBDA, and bracketsOpt inside the parameter's reader reports at the `@`, L4), which jeer does not match yet, are read by the lambda reader of task 164a once the classifier has chosen it.
- Recursion depth on long operator chains and deep nesting, which javac reads with loops and explicit stacks, and the cost of typed trees on the parse-scaling check. Settled by the parse-scaling check: operator chains in task 163, deep nesting in tasks 165a, 165b, 165c and 166c, the typed tree's cost in task 168e. A block reads its statements with `Many`, and a nested block, a labelled statement and an embedded statement are read by the grammar of the statement that holds them, so reading recurses once per level of nesting and the check's blocks, locals and labels shapes stay linear (task 165a). An operator chain is read flat, its first operand and then its steps (an operator and its operand, or `instanceof` and its target) by `Many`, and resolved by a fold whose accumulator is javac's term2Rest operand and operator stacks; a reduction pops only the pending operators, at most one per precedence level, so reading recurses no deeper with the chain (task 163c); projecting the resulting tree into the CST still recurses along a left-associative chain's left spine, as weaving any nested tree does. A type declaration's body reads its members one after another, and a member or a local class that is itself a type declaration is read by the same grammar, so reading recurses once per level of nested or local classes and the check's classes and local-classes shapes stay linear (task 166c).
- What the parser hands to other contexts, decided when the typed tree replaces the projection into the CST (tasks 168 and 168e); until then these still name the lossless CST: the §7 diagram, §7.1, §10's CST node count, the structure policy, the roundtrip and diff-coverage rules.
- The first parser is replaced piece by piece, a strangler behind `parse`: each of tasks 161 to 167 reads its constructs through the combinators and projects them into the CST the other contexts read, deleting the first parser's procedures for them.

## 9. Formatter
- Wadler-style Doc IR (group / indent / softline), as in Biome / Oxfmt / Ruff
- Port GJF's formatting logic (break levels, line-break priorities) with its semantics preserved
- The printer's `fits` check must stay near-linear; some implementations go exponential

## 10. Instrumentation
Purpose: locating bottlenecks — which phase, on which input. Judging whether a change made things faster is done with benchmarks (development process doc §6).

- Rust `tracing` → `tracing-opentelemetry` → OTLP export
- **Spans (per phase)**: process, file, read, lex, parse, each step, doc_build, print, write
- **Span attributes**: file size, token count, CST node count, Doc IR node count, number of `fits` calls, bytes allocated (via a counting allocator)
- **Metrics**: files/s, MB/s, per-file latency (p50/p99), peak memory, core utilization under parallelism
- Spans stay at phase granularity, since per-node spans would dominate the measurement. Instrumentation is behind a feature flag with zero cost when disabled

---

## 11. Risks and open questions
- **The last few percent of compatibility** takes most of the time
- **Tracking oracle updates**: GJF / Spotless / JDK updates change output
- **Semantics of removeUnusedImports**: decidable from syntax alone? (e.g. shadowing by same-named types)

### To decide
- [ ] Configuration approach (§6.4): decide before building the CLI
- [x] Whether the first parser is replaced piece by piece or at once: piece by piece (§8.6, tasks 161 to 167)

---

## 12. References
- [1] Oxfmt. https://voidzero.dev/posts/announcing-oxfmt-alpha
- [2] Ruff formatter. https://astral.sh/blog/the-ruff-formatter
- [3] ktrs. https://docs.rs/crate/ktrs/0.5.1
- [4] google-java-format. https://github.com/google/google-java-format
- [5] Spotless. https://github.com/diffplug/spotless
- [6] D. E. Knuth. On the translation of languages from left to right. Information and Control 8(6), 1965.
- [7] F. L. DeRemer. Practical translators for LR(k) languages. PhD thesis, MIT, 1969.
- [8] S. C. Johnson. Yacc: Yet Another Compiler-Compiler. Computing Science Technical Report 32, Bell Laboratories, 1975.
- [9] A. V. Aho, S. C. Johnson, J. D. Ullman. Deterministic parsing of ambiguous grammars. Communications of the ACM 18(8), 1975.
- [10] C. L. Jeffery. Generating LR syntax error messages from examples. ACM TOPLAS 25(5), 2003.
- [11] F. Pottier. Reachability and error diagnosis in LR(1) parsers. Compiler Construction (CC), 2016.
- [12] F. Pottier, Y. Régis-Gianas. Towards efficient, typed LR parsers. ML Workshop 2005, ENTCS 148(2), 2006.
- [13] J.-H. Jourdan, F. Pottier, X. Leroy. Validating LR(1) parsers. ESOP, 2012.
- [14] T. J. Pennello. Very fast LR parsing. SIGPLAN Symposium on Compiler Construction, 1986.
- [15] G. H. Roberts. Recursive ascent: an LR analog to recursive descent. SIGPLAN Notices 23(8), 1988.
- [16] N. Wirth. Compiler Construction. Addison-Wesley, 1996.
- [17] T. Parr, K. Fisher. LL(*): the foundation of the ANTLR parser generator. PLDI, 2011.
- [18] T. Parr, S. Harwell, K. Fisher. Adaptive LL(*) parsing: the power of dynamic analysis. OOPSLA, 2014.
- [19] R. W. Floyd. Syntactic analysis and operator precedence. Journal of the ACM 10(3), 1963.
- [20] V. R. Pratt. Top down operator precedence. POPL, 1973.
- [21] B. Ford. Packrat parsing: simple, powerful, lazy, linear time. ICFP, 2002.
- [22] B. Ford. Parsing expression grammars: a recognition-based syntactic foundation. POPL, 2004.
- [23] J. Earley. An efficient context-free parsing algorithm. Communications of the ACM 13(2), 1970.
- [24] M. Tomita. Efficient Parsing for Natural Language. Kluwer, 1985.
- [25] E. Visser. Syntax Definition for Language Prototyping. PhD thesis, University of Amsterdam, 1997.
- [26] P. Klint, E. Visser. Using filters for the disambiguation of context-free grammars. ASMICS Workshop on Parsing Theory, 1994.
- [27] E. Van Wyk, A. Schwerdfeger. Context-aware scanning for parsing extensible languages. GPCE, 2007.
- [28] E. Van Wyk, L. Krishnan, D. Bodin, A. Schwerdfeger. Attribute grammar-based language extensions for Java. ECOOP, 2007.
- [29] A. Schwerdfeger, E. Van Wyk. Verifiable composition of deterministic grammars. PLDI, 2009.
- [30] P. Wadler. How to replace failure by a list of successes. FPCA, 1985.
- [31] G. Hutton, E. Meijer. Monadic parsing in Haskell. Journal of Functional Programming 8(4), 1998.
- [32] D. Leijen, E. Meijer. Parsec: direct style monadic parser combinators for the real world. Technical Report UU-CS-2001-35, Utrecht University, 2001.
- [33] S. D. Swierstra, L. Duponcheel. Deterministic, error-correcting combinator parsers. Advanced Functional Programming, LNCS 1129, 1996.
- [34] E. Lippert. Persistence, façades and Roslyn's red-green trees. Fabulous Adventures in Coding, 2012.
- [35] rowan. https://github.com/rust-analyzer/rowan
- [36] rust-analyzer. https://github.com/rust-lang/rust-analyzer
- [37] S. Najd, S. Peyton Jones. Trees that grow. Journal of Universal Computer Science 23(1), 2017.
- [38] D. E. Knuth. Semantics of context-free languages. Mathematical Systems Theory 2(2), 1968.
- [39] Eclipse JDT Core, its parser generated with the Jikes Parser Generator. https://github.com/eclipse-jdt/eclipse.jdt.core
- [40] T. Ekman, G. Hedin. The JastAdd extensible Java compiler. OOPSLA, 2007.
