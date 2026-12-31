# Refuse an initializer behind the modifier `default` as google-java-format does

Bounded context: `gjf` (`src/gjf/visitor/declarations.rs`). Prerequisite: none.

The parser reads a block behind `default` as an initializer, as javac does. `Member::Initializer` holds all its modifiers in `block.modifiers`, in the order of the source. google-java-format syncs to the start of the block, which javac puts at the first modifier, and writes only `static` and the block, so the token check refuses the word it did not write.

jeer's visitor syncs to `static` or to the brace, so it refuses the word at that place with the message of the sync. No source is formatted without the word, and the profile unused-imports agrees with the oracle already. The cleanups sort the modifiers first, so `default` always stands before `static` when the visitor runs. `sealed` and `non-sealed` never get to the visitor: they are refused when the sorted text is read again.

Measured in the profile gjf behind the change of the parser:

| source | oracle | jeer |
| --- | --- | --- |
| `class A { default { } }` | 1:11 expected token: 'default'; generated { instead | 1:19 did not generate token "default" |
| `class A { default { int x = 1; } }` | 1:11 expected token: 'default'; generated { instead | 1:19 did not generate token "default" |
| `enum E { ; default { } }` | 1:12 expected token: 'default'; generated { instead | 1:20 did not generate token "default" |
| `class A { Object o = new B() { default { } }; }` | 1:32 expected token: 'default'; generated { instead | 1:40 did not generate token "default" |
| `class A { void f() { class B { default { } } } }` | 1:32 expected token: 'default'; generated { instead | 1:40 did not generate token "default" |
| `class A { default static { } }` | 1:11 expected token: 'default'; generated static instead | 1:19 did not generate token "default" |
| `class A { static default { } }` | 1:11 expected token: 'default'; generated static instead | 1:19 did not generate token "default" |
| `record R(int a) { default static { } }` | 1:19 expected token: 'default'; generated static instead | 1:27 did not generate token "default" |
| `class A { default /** @deprecated */ { } }` | 1:11 expected token: 'default'; generated { instead | 1:38 did not generate token "default" |

A prototype that syncs to the first modifier, and not to the brace again in `typed_block`, gives the oracle's answer for every row.

## Done when
- Every row is reported as the oracle does, pinned by small tests and one by an oracle fixture
- No generated source that agrees with the oracle today differs, compared by message, line and column
- Accepted sources are not formatted more slowly
- The dev corpus still matches every file, and every fixture passes
