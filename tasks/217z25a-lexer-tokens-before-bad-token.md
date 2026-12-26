# Hand out the tokens the lexer read before a bad token

Bounded context: `lexer`. First slice of the order of two errors; 217z25b builds on it.

javac's parser (JDK 25) reads tokens as it goes, so an error it reports before its scanner reads a bad token is the first one. To decide that, the parser needs the tokens in front of the bad token. `lexer::scan` returns `Result<Lexed, LexError>` and drops them.

`lexer::read` returns what was read and how the reading ended: the tokens javac's scanner had read whole, and the end of the source or the error of the bad token. `lexer::scan` is the reading that ended at the end of the source.

The reader of javac (`UnicodeReader`) is one character ahead of the token it reads, and it reports a malformed unicode escape when it steps onto the backslash. So the token that touches the escape is the one being read:

Measured with `ScannerFactory.newScanner` of JDK 25, the number of tokens `nextToken` had returned when the first error was logged:

| source | tokens read whole | error |
| --- | --- | --- |
| `class A { int 1; int x = 1_; }` | 9 | 1:27 illegal underscore |
| `class A { int 1; # }` | 6 | 1:18 illegal character: '#' |
| `class A { int 1; /* open` | 6 | 1:18 unclosed comment |
| `class A { int x\u12 }` | 4 | 1:20 illegal unicode escape |
| `class A { int x \u12 }` | 5 | 1:21 illegal unicode escape |
| `class A { int x /* \u12 */ }` | 5 | 1:24 illegal unicode escape |
| `class A { int 1;\u12 }` | 5 | 1:21 illegal unicode escape |

## Done when
- `lexer::read` returns the tokens of every row with its error, pinned by small tests
- No profile changes its result for any source: the dev corpus still matches every file, and every fixture passes
