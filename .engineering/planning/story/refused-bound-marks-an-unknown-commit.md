---
format: aep.planning-md/3
id: story:refused-bound-marks-an-unknown-commit
kind: story
status: implemented
title: A request record marks a bound command whose commit is unknown
relations:
- serves: vision:spindle
scope:
- confidence: cited
  path: CHANGELOG.md
- confidence: cited
  path: README.md
- confidence: cited
  path: crates/spindle-ingress/src/observe.rs
- confidence: cited
  path: crates/spindle-ingress/tests/spindle-ingress/adversary_w27_u7.rs
- confidence: cited
  path: crates/spindle-ingress/tests/spindle-ingress/adversary_w38_u1.rs
- confidence: cited
  path: crates/spindle-ingress/tests/spindle-ingress/main.rs
- confidence: inferred
  path: crates/spindle-ingress/tests/spindle-ingress/unknown_commit.rs
- confidence: cited
  path: crates/spindle-observe-api
- confidence: cited
  path: docs/design/spindle.md
- confidence: cited
  path: ess/domains/observe.yaml
- confidence: inferred
  path: ess/fixtures/observe/requests/refused-bound.json
- confidence: cited
  path: ess/generated/jsonschema
- confidence: cited
  path: ui/src/api/generated
- confidence: inferred
  path: ui/src/api/shapes.ts
- confidence: cited
  path: ui/src/api/types.ts
- confidence: cited
  path: website/docs/concepts/observe.md
revision: 11
transitions:
- {from: "draft", to: "proposed", at: "2026-11-29T00:52:56Z", actor: "human:operator", revision: 7, decided_on: {"recorded":{"review_outcome":4}}}
- {from: "proposed", to: "active", at: "2026-11-29T00:52:56Z", actor: "human:operator", revision: 8, decided_on: {"recorded":{"review_outcome":4}}}
- {from: "active", to: "implemented", at: "2026-11-29T02:00:59Z", actor: "human:operator", revision: 11, decided_on: {"recorded":{"test_result":2,"review_outcome":5}}}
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

- `unknown_commit::a_bound_command_whose_commit_is_unknown_is_marked_committed_unknown_in_its_request_record`
  (spindle-ingress): with the `filing` host's ledger store ending a bound command's commit unknown,
  the request record's `refused_bound` entry for that command carries `"committed": "unknown"` and
  `kind: "store"`; before the change the entry has no `committed` key and the test is red.
- `unknown_commit::a_refused_bound_command_has_no_committed_key` (spindle-ingress): with the ledger's
  `held` refusal set, the `refused_bound` entry for that command has no `committed` key.
- `ess/fixtures/observe/requests/refused-bound.json` holds one `refused_bound` entry with
  `"committed": "unknown"`, and `slot task check:every_fixture_answer_validates_against_its_schema`
  passes; against the schema before the change (`additionalProperties: false`) that entry fails.
- In `ess/domains/observe.yaml`, the summary of `spindle.observe.RefusedBound` no longer contains
  the clause "so nothing it would have written was written" in its parsed (folded) text, present
  before the change at lines 887-888.
- The same summary contains the word `committed`, naming the field (absent before the change).
- After `task generate:observe`, `slot task check:the_generated_types_have_no_drift` passes.
- `ui/src/api/types.test.ts` (`slot yarn vitest run --maxWorkers=4`) is red against the new
  `refused-bound.json` until `committed` is declared in `ui/src/api/shapes.ts`, and green after.
- No test is added to the PostgreSQL lane.

## Notes

A backlog draft filed from a finding of wave 35. It enters no wave until accepted.

## Scope

Derived 2026-11-29 by `story-scoper` at 98e8cdc2 (main 7be477da plus a test-only change). Every line is **cited** (read from the story or the tree) or **inferred** (a reading that could be wrong).

- **Primary surface:** `crates/spindle-ingress/src/observe.rs` (`RefusedBound`, `::rejected`, `::json`, lines 350-427) — cited
- **Model:** `ess/domains/observe.yaml` `spindle.observe.RefusedBound` (line 883; summary plus a new `committed` field), and the `refused_bound` summary of `RequestRecord` (line 440) — cited
- **Generated (`task generate:observe`):** `ess/generated/jsonschema` (`RefusedBound`, `RequestRecord`, `RequestLog` schemas), `crates/spindle-observe-api/{source.schema.json,types.rs,types-report.json}`, `ui/src/api/generated/{source.schema.json,types.ts,types-report.json}` — cited
- **Also likely:** `ui/src/api/shapes.ts:225` (`conform` refuses an undeclared key: `types.test.ts:52`, so `committed` is added there as optional) — inferred
- **Also likely:** `ess/fixtures/observe/requests/refused-bound.json` (one entry with `"committed": "unknown"`, checked against the schema) — inferred
- **Tests:** `crates/spindle-ingress/tests/spindle-ingress/unknown_commit.rs` (its `filing` host already has a ledger store whose commits end unknown, and `held` refusals) — inferred
- **Documents:** `docs/design/spindle.md:425` (§ 11 row), `README.md:134`, `website/docs/concepts/observe.md:94`, `CHANGELOG.md` `[Unreleased]` — cited
- **Would collide with:** any unit that changes the `spindle.observe` model (every generated projection is rewritten whole), the ingress request record (`observe.rs`), the console's `shapes.ts`, or `unknown_commit.rs`
- **Safety fact:** only `RefusedBound::rejected` (read from `Failed`, which carries `unknown`, `crates/spindle-host/src/host.rs:114`) can be unknown; an outcome refusal (`RefusedCommand`) writes nothing, so no host edit — unproven

## Decided when scoped

Each option below is the scoper's default A, taken by the coordinator on 2026-11-29.

- D1 mark: optional field `committed: Optional<spindle.observe.DeadLetterCommitted>` on `RefusedBound`; `kind` stays `"store"`.
- D2 compatibility: key added, absent where it does not apply; format stays `spindle-requests/1`; CHANGELOG under Added.
- D3 metrics: `spindle_bound_refusals_total` keeps `refusal="store"`.
- D4 wording: `RequestRecord.refused_bound` summary gets one clause saying an entry may have been written.

## Delivered

Wave 38, unit U1, merged into wave/38 at bc717f38c (unit 080eca526, adversary 9a8e3f9cb, round 2 de5963f16). Adversary round 1 held two documentation claims red, round 2 corrected both.

Changed from the plan, during the wave:

- The concept page said a command under `refused_bound` shows in `GET /api/events` by its absence alone. That is false for a marked command whose commit landed: its events are listed. The page now says so, and the adversary case asserts it (`a_marked_command_whose_commit_landed_has_its_events_listed`).
- The `RefusedBound.committed` summary said its dead letter is marked the same. A binding that escalates keeps no dead letter, so it now says "where one is kept", and `an_escalated_marked_command_keeps_no_dead_letter` holds that.
- `adversary_w27_u7.rs`, which compares the fixture `refused-bound.json` with a run, drives its fourth post against a memory store whose commit ends unknown, so the fixture's new marked record is produced by a run.
- `ui/src/api/types.ts` re-exports the regenerated type beside `shapes.ts`.
