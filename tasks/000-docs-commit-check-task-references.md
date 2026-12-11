# Check the branch's commits for docs/ changes, and drop the docs references from the tasks

Bounded context: none (`.shampoo/`, `scripts/`, `tasks/`).

The no-docs-staged rule checks only the index at edit and task, and the pre-commit hook only what is staged. A change under docs/ committed with `--no-verify`, or by an amend after the index was checked, reaches the branch unseen.

Three task files still reference docs sections that no longer exist: tasks/168e-pipeline-typed-parse-profile.md (docs/design.md §7, §7.1, §8.6 and §10), tasks/168b13a-parser-varargs-pushback-annotations.md (§8.7) and tasks/168b13b-parser-lambda-varargs-pushback-annotations.md (§8.7). 168e's Done-when asks for updates to docs/design.md, which the no-docs-staged rule now forbids.

## Done when
- A check at pr fails when a commit after the merge-base with master changes a path under docs/, naming each commit and path, with a test of each exit wired as the other check-script tests are
- The three task files reference no docs section; 168e's Done-when asks for no docs/ change
