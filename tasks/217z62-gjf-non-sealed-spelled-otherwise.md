# Report a non-sealed that is spelled otherwise as google-java-format does

Bounded context: `gjf`. Prerequisite: none.

javac takes `non`, `-` and `sealed` for the modifier `non-sealed` by the names of the two words, so an escape or a character that `Character.isIdentifierIgnorable` accepts may stand in them. google-java-format collects the modifiers from the text of the tokens and then looks for a modifier that is not there. Both refuse such a source, and jeer gives another message. The profile unused-imports accepts all of these in both. `<AD>` stands for U+00AD. Measured with the profile gjf:

| source | oracle | jeer |
| --- | --- | --- |
| `non-sealed<AD> class A { }` | 1:1 java.util.NoSuchElementException (...) | 1:1 expected token: 'sealed<AD>'; generated class instead |
| `non-seal<AD>ed class A { }` | 1:1 java.util.NoSuchElementException (...) | 1:1 expected token: 'seal<AD>ed'; generated class instead |
| `non-seal\u0065d class A { }` | 1:1 java.util.NoSuchElementException (...) | 1:1 expected token: 'seal\u0065d'; generated class instead |
| `non-sealed<AD> interface A { }` | 1:1 java.util.NoSuchElementException (...) | 1:1 expected token: 'sealed<AD>'; generated interface instead |
| `non-sealed<AD> abstract class A { }` | 1:1 java.util.NoSuchElementException (...) | 1:1 expected token: 'sealed<AD>'; generated class instead |
| `public non-sealed<AD> class A { }` | 1:1 java.util.NoSuchElementException (...) | 1:1 expected token: 'sealed<AD>'; generated class instead |
| `class A { non-sealed<AD> class B { } }` | 1:11 java.util.NoSuchElementException (...) | 1:11 expected token: 'sealed<AD>'; generated class instead |
| `class A { non\u002dsealed class B { } }` | 1:11 java.util.NoSuchElementException (...) | 1:11 expected token: '\'; generated class instead |
| `non-sealed<AD> @X class A { }` | 1:1 java.lang.UnsupportedOperationException: ANNOTATION (...) | 1:13 did not generate token "sealed<AD>" |

These are read as the oracle reads them:

| source | oracle |
| --- | --- |
| `non<AD>-sealed class A { }` | 1:1 expected token: 'non<AD>'; generated class instead |
| `non-sealed class A<AD> { }` | 1:1 expected token: 'A<AD>'; generated A instead |

## Done when
- Every row is reported as the oracle does, pinned by small tests
- No generated declaration with modifiers that agrees with the oracle today differs, compared by message, line and column
- The dev corpus still matches every file, and every fixture passes
