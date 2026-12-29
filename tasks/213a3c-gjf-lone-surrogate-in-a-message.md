# Name a lone surrogate in a rejection by its own value

Bounded context: `gjf` (`src/gjf.rs`). Prerequisite: none.

A fence info can decode to a line end with a lone UTF-16 surrogate behind it. GJF writes the comment, and its next parse reads the surrogate as code. javac names it by its value. jeer formats such a text through a view of pipeline, which shows the surrogate as a private-use placeholder. The gjf step maps the text back through the view, but not the message, so the message names the placeholder. Both refuse at the same place.

The parser gives gjf the message as a string. A private-use character that the source holds itself has to keep its name, so the character at the place of the error decides, not the text of the message. If gjf cannot tell this from what the parser gives, the parser gives the character first, as a task of its own sorted before this one.

Measured with the profile gjf. Each comment stands above a method in a class:

| comment | oracle | jeer |
| --- | --- | --- |
| `` /// ```a&#10;&#xDE00;b `` | 3: illegal character: '\ude00' | 3:1: illegal character: '\ue600' |
| `` /// ```a&#10;int &#xDE00;b; // `` | 3: illegal character: '\ude00' | 3:5: illegal character: '\ue600' |
| `` /// ```a&NewLine;&#xD83D; `` | 3: illegal character: '\ud83d' | 3:1: illegal character: '\ue03d' |
| `` /// ```a&#10;int x = "&#xDE00;" + &#xDE00;; // `` | 3: illegal character: '\ude00' | 3:15: illegal character: '\ue600' |
| `` /// ```a&#10;&#xE000;&#xDE00;b `` | 3: illegal character: '\ue000' | the same |

Of 6,500 generated fence infos, 19 differ this way.

## Done when
- Each row gives the oracle's message, pinned by small tests
