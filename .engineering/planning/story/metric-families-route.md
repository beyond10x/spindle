---
format: aep.planning-md/3
id: story:metric-families-route
kind: story
status: implemented
title: An observed run describes its metric families at /__spindle/metrics/families
relations:
- serves: vision:spindle
- decomposes: epic:runtime-observability-depth
- depends_on: story:observe-label-vocabulary
scope:
- confidence: cited
  path: AGENTS.md
- confidence: inferred
  path: CHANGELOG.md
- confidence: inferred
  path: README.md
- confidence: inferred
  path: crates/spindle-cli/src/cli.rs
- confidence: cited
  path: crates/spindle-cli/tests/spindle-cli/observe.rs
- confidence: cited
  path: crates/spindle-ingress/src/lib.rs
- confidence: cited
  path: crates/spindle-ingress/src/observe.rs
- confidence: cited
  path: crates/spindle-ingress/src/observe/metrics.rs
- confidence: cited
  path: crates/spindle-ingress/tests/spindle-ingress/adversary_w38_u2.rs
- confidence: cited
  path: crates/spindle-ingress/tests/spindle-ingress/main.rs
- confidence: inferred
  path: docs/design/observe.md
- confidence: cited
  path: website/docs/concepts/observe.md
- confidence: inferred
  path: website/docs/reference/cli.md
revision: 11
transitions:
- {from: "draft", to: "proposed", at: "2026-11-29T00:52:56Z", actor: "human:operator", revision: 7, decided_on: {"recorded":{"review_outcome":4}}}
- {from: "proposed", to: "active", at: "2026-11-29T00:52:56Z", actor: "human:operator", revision: 8, decided_on: {"recorded":{"review_outcome":4}}}
- {from: "active", to: "implemented", at: "2026-11-29T02:01:00Z", actor: "human:operator", revision: 11, decided_on: {"recorded":{"test_result":2,"review_outcome":5}}}
---
# An observed run describes its metric families at /__spindle/metrics/families

## Outcome

With `--observe`, `GET /__spindle/metrics/families` answers a `spindle.observe.MetricFamilies`:
every family `GET /__spindle/metrics` exposes, with its kind, labels, level, unit and summary, in
the exposition's order. A reader builds its queries from this answer instead of from a list it was
given. Without `--observe` it answers `404`, like every reserved route.

## Acceptance

- `observe::the_families_route_lists_what_the_metrics_expose` (spindle-cli): on the rally example
  served by `run --observe`, every family named by a `# TYPE` line of `/__spindle/metrics` is in the
  answer of `GET /__spindle/metrics/families` with the same kind, and no other family is; before the
  change the route answers `404` and the test is red.
- `observe::the_families_answer_reads_as_its_specified_type` (spindle-cli): the answer deserialises
  into `spindle_observe_api::MetricFamilies` and validates against
  `spindle.observe.MetricFamilies.schema.json`.
- `observe::the_families_route_refuses_other_methods_with_405` (spindle-cli): a `POST` to the route
  answers `405` with `Allow: GET`.
- `/__spindle/metrics/families` is in `RESERVED_ROUTES` (`crates/spindle-cli/tests/spindle-cli/observe.rs`),
  so `observe::without_observe_the_reserved_routes_answer_404` checks that it answers `404` without
  `--observe`.
- Through the same list, `observe::reserved_requests_are_neither_recorded_nor_counted` checks that a
  request to the route is neither recorded nor counted; this holds before and after the change and
  guards against a regression.
- No test is added to the PostgreSQL lane.

## Scope

Derived 2026-11-29 by `story-scoper` against 98e8cdc2. Every line is **cited** (read from the story or the tree) or **inferred** (a reading that could be wrong).

- **Primary surface:** `crates/spindle-ingress/src/observe.rs` — `Reserved` `:82-106` gains a variant, `Reserved::of` `:107-127` an arm `["metrics", "families"]`, `reserved` `:1265-1322` answers it with a recorder and `404` without one — cited
- **Files:** `crates/spindle-ingress/src/observe/metrics.rs` — `FAMILIES` `:64` is serialised as a `spindle.observe.MetricFamilies`; the `dead_code` attributes on `level`/`unit` `:52,56` are dropped — cited
- **Files:** `crates/spindle-cli/tests/spindle-cli/observe.rs` — `RESERVED_ROUTES` `:49-54` gains the path, which covers `without_observe_the_reserved_routes_answer_404` `:277` and `reserved_requests_are_neither_recorded_nor_counted` `:543`; new tests on `RALLY` `:694` next to `the_exposed_families_are_the_specified_families` `:993` — cited
- **Served today:** `/__spindle/metrics` → `reserved` returns `None` → `hosted`/`read_hosted` → `answered` → `metrics::exposition` (`observe.rs:1315,1326-1409`); dispatch in `listener.rs:1022-1043` and `router.rs:136-157`, both through `reserved` — cited
- **Fixture:** `ess/fixtures/observe/metrics/families.json` is read only by tests (`metrics::tests::specified` `:694-702`, cli `families()` `observe.rs:740`, the schema check `Taskfile.yml:347`); at run time the data comes from `FAMILIES`; unchanged — cited
- **Documents:** `docs/design/observe.md:268-277` (a table row; the stale "No server code answers them yet"), `README.md:139-150`, the `--observe` help in `crates/spindle-cli/src/cli.rs:488-500` (and the regenerated `website/docs/reference/cli.md`) — inferred
- **Also likely:** `CHANGELOG.md` `[Unreleased]` `### Added` — inferred
- **Not touched (D6 A):** `ess/domains/observe.yaml`, generated schema and types (type and schema already exist) — cited
- **Would collide with:** `crates/spindle-ingress/src/observe.rs` (a different part from the request record of `story:refused-bound-marks-an-unknown-commit`, `:350-441`); `metrics.rs` `FAMILIES`; spindle-cli tests `observe.rs`; `docs/design/observe.md`; `README.md`; `CHANGELOG.md`
- **Safety fact:** paths under `/__spindle/` never get a record `Note` (`listener.rs:966-969`), so the new arm is not recorded or counted; answered in `reserved`, it never reaches `timed` (`:1355`) — unproven

## Decided when scoped

Each option below is the scoper's default A, taken by the coordinator on 2026-11-29.

- D1 answered in `reserved`, from `FAMILIES` (static, no host thread, no scrape sample, covers listener and router).
- D2 body: `FAMILIES` serialised with serde_json (the unit test holds it equal to the fixture).
- D3 other methods: `405` with `Allow: GET`.
- D4 query and `--observe-series aggregated`: query ignored, same answer in both modes.
- D5 proxy secret and bearer token: as every reserved route that is not a probe; no change.
- D6 `observe.yaml` untouched.

## Delivered

Wave 38, unit U2, merged into wave/38 at cd4b1a554 (unit 4f92ef046, adversary e689f74ce, round 2 a48aa38d9). Adversary round 1 found no red case in 6 cases and three documentation findings, fixed in round 2.

Changed from the plan, during the wave:

- The CHANGELOG entry, missing from the unit commit, came in round 2.
- The route is also named where the observing surface's routes are listed: the crate docs of `spindle-ingress` (`src/lib.rs`), the repository map in `AGENTS.md` and the observe concept page.
- The adversary's cases hold the route's path forms (a trailing slash, a different case or an extra segment answer 404), the proxy secret and the bearer token, that it writes no scrape sample, and that every family's labels match the samples `/__spindle/metrics` writes, in both series modes.
