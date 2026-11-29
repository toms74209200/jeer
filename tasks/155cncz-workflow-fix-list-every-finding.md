# List the cases of every fixed finding, not only a must's

Bounded context: `.shampoo/policies/` (a workflow change, no `src/`).

The pull-requests policy asks a commit that fixes a review's must finding to quote it and list every case of its class with what now covers it. Task 155cned's review showed that a fix of any finding can break another policy: round 2's sum-types must came from a nit's fix (a pair of Options), and round 3's functions must from the fix of that one (a branchless helper). Found in the review of the workflow change that followed it (PR for `workflow-port-branch-map`).

## Done when
- The pull-requests policy's rule on fixed findings covers a fix of any finding, a nit's and an imo's included, and asks the fixer to check the fix against every policy before the next review (round 3's functions must came from a fix that met its own finding but broke another policy), with a Walk paragraph in its commit (docs/development.md §8.2) for who lists, where, and how the next review checks it
