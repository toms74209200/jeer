# Format a lambda's annotated varargs parameter as google-java-format does

Bounded context: `gjf` (`src/gjf/`).

javac accepts annotations before a lambda parameter's `...`, `(String @A ... xs) -> {}`, and google-java-format formats it with the annotation and `...` on the parameter's line. Since task 155e jeer's parser reads it, with the annotation in the FormalParameter after its type, but jeer's gjf returns the input unchanged. Found in task 155e, oracle against jeer:
- `I i = (String @A` then `... xs) -> {};` on the next line, in a method body: the oracle formats it as `I i = (String @A ... xs) -> {};` on one line, against jeer returning the input unchanged (`lambda-annotated-varargs-parameter-after-newline`, `-after-comment`, skipped)

It needs GJF's visitor for a varargs parameter whose `...` carries annotations, which task 157c ports for a method's parameter.

## Done when
- The two skipped fixtures above lose their skip markers and pass
- jeer's gjf formats a lambda's annotated varargs parameter as google-java-format does
