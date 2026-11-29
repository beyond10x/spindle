---
format: aep.planning-md/3
id: review-result:wave38-adversary-U2-r1
kind: review-result
status: active
title: Adversary, round 1, on wave 38 U2
relations:
- reviews: story:metric-families-route
revision: 1
---
unit: story:metric-families-route; head 4f92ef046 plus e689f74ce (adv/w38-u2)
verdict: CONFIRMED
cases: executed 272→278 (spindle-ingress, lib + integration binary), red 0
origin: introduced 3 / pre-existing 0 / undecided 0
wrote-outside-worktree: 6 paths (part 6)
needs-coordinator: none

## 1. git --no-pager diff --stat 4f92ef046 HEAD

 .../tests/spindle-ingress/adversary_w38_u2.rs      | 522 +++++++++++++++++++++
 .../spindle-ingress/tests/spindle-ingress/main.rs  |   1 +
 2 files changed, 523 insertions(+)

Both are test files. No implementation file touched.

## 2. Cases added (crates/spindle-ingress/tests/spindle-ingress/adversary_w38_u2.rs)

| case | asserts | now |
|---|---|---|
| the_listener_answers_the_specified_families_as_json_in_both_modes | listener (bind_reading), per-command and aggregated: GET and GET?class=bogus&x answer 200, Content-Type application/json, body == ess/fixtures/observe/metrics/families.json; HEAD, POST, OPTIONS, PATCH answer 405 Allow: GET, equal to /__spindle/metrics | green |
| only_the_exact_path_answers_the_families | /%5F%5Fspindle/metrics/families answers the fixture; trailing slash, %66amilies, metrics%2Ffamilies, //metrics/families, families/x, /Families answer 404 like their /__spindle/metrics siblings; request log recorded 0 | green |
| the_families_answer_is_no_scrape | two families requests then the first scrape write no spindle_metrics_scrape_duration_seconds sample, through the listener's reader and through spindle_ingress::route (response.metrics false, body == fixture) | green |
| the_families_answer_the_proxy_secret_alone | proving_callers surface, with and without requiring_secret: no secret / wrong secret 403 {"refused":"not granted","actor":null} as /__spindle/metrics; right secret 200 == fixture | green |
| the_families_are_no_probe_of_a_token_surface | verifying_tokens: router 401; listener 401 without token, 403 for a token mapped to no caller, 401 for a token that does not verify | green |
| every_sample_carries_the_labels_its_family_is_answered_with | adversary-w27-u7 till: Post, GET /api/model, two scrapes, both series modes: every sample line's label names (without le), in order, equal the labels the route lists for its family; requests, request duration, commands, command duration and scrape duration are sampled | green |

Red output when the cases were first run alone (cases-alone.log): one case red,
`every_sample_carries_the_labels_its_family_is_answered_with`, panicked at
adversary_w38_u2.rs:408:40: `spindle_http_requests_total{...,operation="GET /api/model",...} 1: an
unclosed label value`. Cause: my parser split the sample line at its first space, and a label value
holds a space. A defect of the case, not a finding; fixed (rsplit_once), then 6/6 green
(cases-alone-2.log). Commands: `SLOT_TIMEOUT=30m cargo nextest run -p spindle-ingress --test
spindle-ingress --locked adversary_w38_u2`.

## 3. Suite run, after the cases existed

`SLOT_TIMEOUT=30m cargo nextest run -p spindle-ingress --locked -E 'not test(/adversary_w38_u2/)'`
  Starting 272 tests across 2 binaries (6 tests skipped)
  Summary [12.298s] 272 tests run: 272 passed, 6 skipped   exit 0
`SLOT_TIMEOUT=30m cargo nextest run -p spindle-ingress --locked`
  Starting 278 tests across 2 binaries
  Summary [21.578s] 278 tests run: 278 passed, 0 skipped   exit 0
`cargo clippy -p spindle-ingress --tests --locked -- -D warnings`: clean. rustfmt --check: clean.
No test over 5 s (slowest new case 0.019 s). spindle-cli's observe module not run (the unit's own
cases; needs `slot task ui`).

## 4. Judgement findings (tree e689f74ce)

F1 CHANGELOG.md:7 — `[Unreleased]` is empty; the unit adds a user-visible route and no bullet,
though the story's scope names CHANGELOG.md and units in this repository write their own bullet
(96de1a02d, dbd8fe73d, f6ea758c6). Reaches: every reader of the next release's notes.
NEEDS-CHANGE, introduced, warning.

F2 crates/spindle-ingress/src/lib.rs:57 and AGENTS.md:38 — both enumerate what an observing surface
answers under /__spindle/ (requests, ui, metrics, topology, seed, ready, live) and do not name
/__spindle/metrics/families. Reaches: the crate docs and the agent map. CONFIRMED, introduced, note.

F3 website/docs/concepts/observe.md:41 — "A served run's metrics and request log" names
GET /__spindle/metrics and GET /__spindle/requests only; the route that describes the families
(the reader's query-building aid the story exists for) is absent from the user-facing concept page.
CONFIRMED, introduced, note.

## 5. Attacked and not broken

- route vs scrape: every family the route lists has a # TYPE line and vice versa by construction
  (Samples::text iterates FAMILIES; the route serialises FAMILIES), in both modes.
- labels the samples write vs labels the route lists: equal, both modes (case 6).
- listener vs headerless router dispatch: both answer from reserved(); router body == fixture.
- path forms: trailing slash, encoded later segment, %2F, //, deeper, case — 404; encoded prefix 200.
- methods: HEAD/POST/PUT/DELETE/OPTIONS/PATCH 405 Allow: GET.
- query ignored (D4), content-type application/json, not recorded, no scrape sample.
- proxy secret (both modes of requiring_secret) and bearer tokens (401/403) as /__spindle/metrics.
- fixture and schema: route body == families.json (unit's tests also validate the schema).
- docs: cli.rs/cli.md, README, docs/design/observe.md claims match behaviour.
- Mutants (Families calling timed/recorder.scraped, a 404 arm, a non-JSON media type) were not
  built; cases 1 and 3 assert the behaviour each would change.

## 6. Paths written outside the worktree

<local path>
<local path>
<local path>
<local path>
<local path>
<local path>

## 7. Findings

```findings
- file: CHANGELOG.md
  line: 7
  category: judgement
  severity: warning
  verdict: NEEDS-CHANGE
  origin: introduced
  message: the new GET /__spindle/metrics/families route has no [Unreleased] bullet although the story's scope names CHANGELOG.md
- file: crates/spindle-ingress/src/lib.rs
  line: 57
  category: judgement
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: the crate docs and AGENTS.md:38 enumerate the observing surface's reserved routes without /__spindle/metrics/families
- file: website/docs/concepts/observe.md
  line: 41
  category: judgement
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: the user-facing observe concept page does not mention the families route
```
