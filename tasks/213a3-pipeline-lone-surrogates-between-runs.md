# Keep a fence info's lone surrogate between Spotless's runs

Bounded contexts: `pipeline` (`src/pipeline.rs`) and `gjf` (`src/gjf/javadoc/`). Depends on tasks 213a1 and 213c. This task spans two contexts; see below.

A fence info's numeric entity can decode to a lone UTF-16 surrogate. Java's String keeps it between Spotless's runs (`padded_cell`), and only the final write turns it into `?`. jeer's steps pass a Rust `str`, which cannot hold it, so `fence_info` (`src/gjf/javadoc/markdown.rs`) collapses the runs into one and stops with `Stop::NotPorted` where the collapse cannot match the oracle:
- a backslash before the surrogate: `/// ```a&#92;&#xDE00;b` is written `/// ```a\?b` by the oracle, because on its next run the String holds a backslash before the surrogate, not an escape; a `str` holds `\?`, which the next run decodes to `?`. GJF itself writes `/// ```a?b` for `/// ```a\?b`, so a fixture of it fails the idempotency check and keeps a skip marker; a pipeline test pins the output instead
- an entity that keeps decoding for 10 runs or more (`&#xDE00;` followed by `&` and ten `amp;`): every run changes the String, Spotless's PaddedCell gives up and keeps the source; jeer can only count the runs in `fence_info` (`SPOTLESS_RUNS`, a copy of `pipeline`'s `MAX_CYCLE`)

## Done when
- The text between `padded_cell`'s runs holds a lone surrogate, the gjf step decodes a fence info once per run as GJF does, the final output writes an unpaired surrogate as `?`, and `SPOTLESS_RUNS` is gone
- Oracle fixtures of our own cover both cases above, and jeer gives their expected output (the first through a pipeline test)
- `markdown::parse` returns no `Option`, and `Stop::NotPorted` and the visitor's `Unformatted::Deferred` for a markdown comment are gone

## Cannot pass on its own
The text type of `padded_cell` and of every step belongs to `pipeline`, and the decoding that yields the surrogate belongs to `gjf`; neither can hold or yield a lone surrogate without the other. The worker states it and stops before touching both contexts unless the owner rules on it.
