# Report a repeated `static` of a requires directive before a bad token behind it

Bounded context: `parser`. Prerequisite: none.

The loop of `JavacParser.moduleDirectiveList` (JDK 25) over the words of a requires directive logs the repeated modifier when it stands on the word, before it reads the token behind it. For `transitive` it has looked at that token already. `RequiresModifiers` in `src/parser/units.rs` gathers all words with `Many` first and checks the list behind it, so it has asked for the token behind the last word.

Measured at the head of 217z25d, the same in the profile unused-imports:

| source | oracle | jeer |
| --- | --- | --- |
| `module m { requires static static #` | 1:28 repeated modifier | 1:35 illegal character: '#' |
| `module m { requires static static static #` | 1:28 repeated modifier | 1:42 illegal character: '#' |
| `module m { requires transitive transitive #` | 1:43 illegal character: '#' | the same |
| `module m { requires transitive static static a; #` | 1:39 repeated modifier | the same |
| `module m { requires static static` | 1:28 repeated modifier | the same |
| `module m { requires static static a; }` | 1:28 repeated modifier | the same |
| `module m { requires static #` | 1:28 illegal character: '#' | the same |

Refuse each word where it is read, not behind the list.

## Done when
- Every row is reported as the oracle does, pinned by small tests
- No generated module declaration that agrees with the oracle today differs, compared by message, line and column
- The dev corpus still matches every file, and every fixture passes
