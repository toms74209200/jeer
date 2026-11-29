# Pin the javac source the reviews read

Bounded context: `corpus/`, `scripts/` (the fetch script), `docs/` and `.shampoo/settings.toml` (a workflow change, no `src/`).

GJF's source is pinned at the revision in `corpus/sources.tsv`, but javac's is not: the reviews read JavacParser.java from a copy outside the repo, whose line numbers belong to whatever JDK it came from, while the oracle runs JDK 25. The compatibility policy names a ported branch by its routine and condition so that any copy can be checked, but a pinned source would let line numbers be checked too. Found in the review of the workflow change after task 155cned.

## Done when
- The javac source of the oracle's JDK 25 is pinned beside GJF's (its tag in `corpus/sources.tsv` or an equivalent), fetched by a script, named in docs/development.md §8.4 and given to the reviewer in `.shampoo/settings.toml`
