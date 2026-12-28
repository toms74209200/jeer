# Refuse a file of only spaces with the message of the oracle

Bounded context: `steps` (`src/steps/import_order.rs`). Prerequisite: none.

The import order step of Spotless drops every line behind the last character that is no Java white space. When the text does not end with a line feed, it then cuts one character off the result. A file with nothing but white space leaves an empty result, so the cut fails. jeer refuses the same files, with its own message at 1:1.

Measured with the profile import-order at master 408065620. `<LF>` stands for a line feed, `<TAB>` for a tab, `<SP>` for a space:

| source | oracle | jeer |
| --- | --- | --- |
| `<SP>` | `String index out of range: -1 (...)` without a place | `1:1: import order failed` |
| `<SP><SP>` | the same | the same |
| `<TAB>` | the same | the same |
| `<SP><LF><SP>` | the same | the same |
| `<LF><LF><TAB>` | the same | the same |
| U+3000 | the same | the same |
| U+001C | the same | the same |
| `<SP>` U+2028 | the same | the same |
| `<SP><LF>` | the empty text | the empty text |
| U+0085 | the empty text | the empty text |

In the lines with `the same`, the oracle and jeer each answer as in the first row. In the profile import-order-newline both accept such a file and write one line feed.

## Done when
- Every row comes out as the oracle's, message and place included, pinned by small tests and by an oracle fixture
- No generated source and no fixture that agrees with the oracle today differs
- The dev corpus still matches every file, and every fixture passes
