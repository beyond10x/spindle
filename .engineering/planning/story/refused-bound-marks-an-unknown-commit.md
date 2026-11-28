---
format: aep.planning-md/3
id: story:refused-bound-marks-an-unknown-commit
kind: story
status: draft
title: A request record marks a bound command whose commit is unknown
relations:
- serves: vision:spindle
revision: 1
---
## Outcome

A request record lists a bound command whose commit outcome the store reports as unknown with a
mark saying so, and its summary no longer says that nothing it would have written was written.

## Why

Found by wave 35's adversary (round 2 of `story:unknown-commit-in-seed-and-retries`, finding on
`ess/domains/observe.yaml` `RefusedBound`). A request record (`GET /__spindle/requests`, with
`run --observe`) lists a bound command whose commit is unknown under `refused_bound` with
`kind: "store"`, and the type's summary says "so nothing it would have written was written". On
PostgreSQL the store reports such an outcome since wave 34 (`StoreError::Unknown`), so the record
can tell a consumer that a write which may have landed did not. The dead-letter listing and the seed
already mark the same case (`"committed": "unknown"`).

## Acceptance

- A test with a stub store whose commit ends unknown: the request record's `refused_bound` entry for
  that command carries `"committed": "unknown"`, and an entry for a refused command has no such key.
- `RefusedBound`'s summary in `ess/domains/observe.yaml` states both cases; the generated schema and
  types are regenerated, `task check:the_generated_types_have_no_drift` passes.
- No PostgreSQL-lane test is added; each test ends within 60 s.

## Notes

A backlog draft filed from a finding of wave 35. It enters no wave until accepted.
