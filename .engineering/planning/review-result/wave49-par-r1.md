---
format: aep.planning-md/3
id: review-result:wave49-par-r1
kind: review-result
status: active
title: Plan critic (parallel safety), round 1, on wave 49
relations:
- reviews: story:probes-answer-without-a-caller
- reviews: story:run-reads-cloudspec-environment
- reviews: story:value-source-through-a-stored-reference
- reviews: story:view-filter-on-optional-field
- reviews: story:command-input-decimal-text
revision: 1
---
needs-revision (parallel-safety critic, round 1, wave 49)

1. blocker, run-reads-cloudspec-environment (:144, relation :9): acceptance asserts /livez 200, which only probes-answer-without-a-caller creates; informed_by -> depends_on, or drop the /livez assertion.
2. blocker, run-reads-cloudspec-environment (:171-173): 'the test harness clears CLOUDSPEC_* from each child's environment' has no file: no shared spawn helper (121 test files use CARGO_BIN_EXE). Name the mechanism and its files (e.g. env -u at gate level in Taskfile.yml) and restate the merge order.
3. warning, cloudspec (:23-24, :197-198): scope path crates/spindle-cli/tests/fixtures is the whole dir; narrow to the new fixture.
4. warning, cloudspec (:215-219): omits the mod line in crates/spindle-cli/tests/spindle-cli/main.rs shared with symlinks; the lines are separate, not adjacent.
5. warning, command-input-decimal-text (:223-224, :240-241): shares specification.md with symlinks (:195 vs :16-24); state it.
6. warning, view-filter-on-optional-field (:129-131): says decimal changes view.rs ':1257-1263 and the plain row answer'; decimal scopes the doc comment only. Align.
7. warning, command-input-decimal-text (:122-126, :196-199): egress.rs (spindle-cli) must reach wire::decimals but mod wire is private (spindle-ingress/src/lib.rs:94); scope lib.rs or say where decimals lives.
8. warning, cloudspec (:211-213) and probes (:189, :208-210): cli.rs --port :411-415 and --address :416-423 are separate hunks one line apart; state it in both.
