---
format: aep.planning-md/3
id: story:request-histogram-operation-labels
kind: story
status: implemented
title: The request histogram names the operation it routed
relations:
- serves: vision:spindle
- decomposes: epic:runtime-observability-depth
- depends_on: story:store-and-kernel-durations
scope:
- confidence: inferred
  path: CHANGELOG.md
- confidence: cited
  path: crates/spindle-cli/tests/spindle-cli/adversary_prometheus.rs
- confidence: cited
  path: crates/spindle-cli/tests/spindle-cli/observe.rs
- confidence: cited
  path: crates/spindle-ingress/src/listener.rs
- confidence: cited
  path: crates/spindle-ingress/src/observe.rs
- confidence: cited
  path: crates/spindle-ingress/src/observe/metrics.rs
- confidence: inferred
  path: crates/spindle-ingress/src/surface.rs
- confidence: inferred
  path: crates/spindle-ingress/tests/spindle-ingress/adversary_w35_u2.rs
- confidence: cited
  path: crates/spindle-ingress/tests/spindle-ingress/adversary_w40_u5.rs
- confidence: cited
  path: crates/spindle-ingress/tests/spindle-ingress/main.rs
- confidence: inferred
  path: crates/spindle-ingress/tests/spindle-ingress/observe.rs
- confidence: inferred
  path: crates/spindle-observe-api
- confidence: inferred
  path: docs/design/observe.md
- confidence: inferred
  path: ess/domains/observe.yaml
- confidence: cited
  path: ess/fixtures/observe/metrics/families.json
- confidence: inferred
  path: ess/generated
- confidence: inferred
  path: ui/src/api/generated
- confidence: inferred
  path: website/docs/concepts/observe.md
revision: 16
transitions:
- {from: "draft", to: "proposed", at: "2026-11-29T04:50:16Z", actor: "human:operator", revision: 12, decided_on: {"recorded":{"review_outcome":9}}}
- {from: "proposed", to: "active", at: "2026-11-29T04:50:16Z", actor: "human:operator", revision: 13, decided_on: {"recorded":{"review_outcome":9}}}
- {from: "active", to: "implemented", at: "2026-11-29T07:29:41Z", actor: "human:operator", revision: 16, decided_on: {"recorded":{"test_result":2,"review_outcome":10}}}
---
## Outcome

`spindle_http_request_duration_seconds` (`crates/spindle-ingress/src/observe/metrics.rs:80-89`,
labels `method` and `route` today) also carries the `domain`, `kind` and `name` of the operation a
request routed to, from the vocabulary of `story:observe-label-vocabulary`. A reader can then split
ingress time by command or view, as the families of `story:store-and-kernel-durations` do. An
unrouted request and a request of kind `console` have an empty `domain` and an empty `name`.

## Why

Part 2 of `story:store-and-kernel-durations`, split off when wave 39 was scoped on 2026-11-29. That
story landed in wave 39 (release 0.33.0) and added `domain` and `name` to `SPECIFIED_LABELS`. This
story changes the exposition of an existing family, which `story:observe-label-vocabulary` (its
D1 A) kept fixed, and five tests pin those labels.

## Acceptance

- `the_request_histogram_names_the_routed_operation`
  (`crates/spindle-ingress/tests/spindle-ingress/observe.rs`): each sample of a routed request
  carries the `domain`, `kind` and `name` of the command or view it routed to.
- `an_unrouted_request_has_an_empty_name` (same file): a request to no route is counted with an
  empty `domain` and an empty `name`.
- `a_console_request_has_an_empty_name` (same file): a request of kind `console` is counted with an
  empty `domain` and an empty `name`.
- `metrics::tests::an_aggregated_scrape_drops_the_specified_labels` (`metrics.rs:850`): an
  aggregated scrape writes the request histogram as
  `{method="method-value",route="",domain="",kind="kind-value",name=""}` (`:894-895`).
- `ess/fixtures/observe/metrics/families.json` lists the request histogram with its new labels, and
  `metrics::tests::the_families_are_the_specified_families` (`metrics.rs:769`) holds it equal to
  `FAMILIES`. The family count stays 21.
- The tests that pin the request histogram's labels expect the new label set:
  `crates/spindle-ingress/tests/spindle-ingress/observe.rs:457`
  (`a_slow_view_read_shows_in_its_route_duration_series_only`),
  `crates/spindle-cli/tests/spindle-cli/adversary_prometheus.rs:238`
  (`adversary_concurrent_requests_are_each_counted_once`), `metrics.rs:894-895`,
  `crates/spindle-cli/tests/spindle-cli/observe.rs:979-982`
  (`the_metrics_count_a_scripted_request_sequence`) and `:1365-1368`
  (`a_reset_leaves_counters_and_the_log_intact`).
- `the_model_counts_the_families_it_specifies` (`crates/spindle-ingress/tests/spindle-ingress/observe.rs`):
  the number in the `MetricLabel` description's sentence "The N families specified with the
  vocabulary", read from the generated schema the way `adversary_w35_u2.rs:308` (`description`)
  reads it, equals the number of families in `families.json`. It fails before the change: the
  sentence says 18 and the fixture lists 21 since wave 39. The two tests of `adversary_w35_u2.rs`
  that read the sentence's exception (`:345`, `:444`) keep passing.
- `slot task check:the_observe_domain_validates check:the_generated_types_have_no_drift`
  (`Taskfile.yml:319-330`) exits 0 after the change of `ess/domains/observe.yaml` and the
  regenerated `ess/generated`. It fails on the model edit without the regeneration (shown once).

## Decided when scoped

The coordinator took each option on 2026-11-29; D4 was corrected after critic round 1. Settled by the code at 96bde3947: no change to
`SPECIFIED_LABELS` (`metrics.rs:318-328`); `name` is the qualified name, as U4 of wave 39 used it
(`crates/spindle-telemetry/src/catalogue.rs:207-210`); `kind` stays kept in aggregated mode
(`KEPT_LABELS`, `metrics.rs:815-819`).

- D1 A: label order `method, route, domain, kind, name`.
- D2 A: `domain` comes from the specification when the route is built (`surface.rs` `route()`
  `:1935-1950`, where the IR is in scope), carried on `Route` and on `Note`. Rejected B: splitting
  the qualified name at its last dot, because no check shows that every qualified name splits so.
- D3 A: `domain` is empty for a console request and for an unrouted request.
- D4 A: the sentence "The 18 families specified with the vocabulary … keep their own labels"
  (`ess/domains/observe.yaml:592-595`, `docs/design/observe.md:307-310`) is amended in this story.
  Its count becomes 21, the families listed since wave 39 added three, and the request histogram
  is named as carrying `domain`, `kind` and `name` beside its own `method` and `route`. The
  generated schema under `ess/generated` is regenerated (`task generate:observe`,
  `Taskfile.yml:312-317`).

## Scope

Derived 2026-11-29 by `story-scoper` at 96bde3947, after wave 39's U4. Every line is **cited** (read
from the story or the tree) or **inferred** (a reading that could be wrong).

- **Primary surface:** `crates/spindle-ingress/src/observe.rs`, unchanged since 9e4fdd80f: `Note`
  `:507-512` (`Note::unrouted` `:516`), the duration key `Ring::durations` (`[String; 2]`, `:614`),
  `Traffic::durations` `:665`, the key built at `:783`, counted at `:798-803`, read out at
  `:918-921` — cited
- **Files:** `crates/spindle-ingress/src/observe/metrics.rs`: the request histogram in `FAMILIES`
  (`:80-89`), `exposition` (`:587-595`), the unit test's expected lines (`:894-895`);
  `ess/fixtures/observe/metrics/families.json`, the request histogram entry — cited
- **Files:** `crates/spindle-ingress/src/listener.rs:1366-1395` `noted()`. For a command or view
  `operation` is `route.operation.name()` (`:1370`). For a console request it is
  `<METHOD> <path>` (`:1379-1383`), so `name` does not copy `operation` there — cited
- **Also likely:** `crates/spindle-ingress/src/surface.rs`, `Route` (`:127-170`) gains the
  operation's domain, filled in `route()` (`:1935-1950`) — inferred
- **Tests:** the three new tests in `crates/spindle-ingress/tests/spindle-ingress/observe.rs`; the
  five pinning tests named in Acceptance — cited. A comment only:
  `crates/spindle-ingress/tests/spindle-ingress/adversary_w35_u2.rs:509-510` — inferred
- **Unchanged, read:** the family count 21, so the help text (`crates/spindle-cli/src/cli.rs:495`)
  and the README (`:143`) need no edit — cited
- **Documents:** `CHANGELOG.md` `[Unreleased]` `### Changed`; `website/docs/concepts/observe.md:69-70`;
  `docs/design/observe.md:307-310`; `ess/domains/observe.yaml:592-595`; `ess/generated` — inferred
- **Would collide with:** no other unit of wave 40. It touches only spindle-ingress, the CLI's
  observe and prometheus tests, the observe model and docs.
- **Safety fact:** only `metrics::exposition` reads the request duration key (`git grep` of
  `.durations`: `observe.rs:614`, `:665`, `:695`, `:798`, `:918`), and no consumer outside tests,
  docs and the fixture reads the family. Prometheus queries on `{method,route}` still match: labels
  are added, none removed. Unproven.
- Not established: how `ess/generated` is regenerated and what that costs.

## Delivered

Wave 40, unit U5, merged into wave/40 at dd1aaed9f (unit f4ba7b44b and 6f6e45589). The adversary found no defect. Its two cases (one server, five requests, both series modes) are kept as guard tests, and round 2 fixed its two doc notes.

Changed from the plan, during the wave:

- `spindle_http_request_duration_seconds` carries `method`, `route`, `domain`, `kind` and `name`. The domain is read from the specification when the route is built, and is carried on `Route` and `Note`. Console and unrouted requests write an empty domain and name. A console request writes `kind="console"`. Aggregated mode keeps `method` and `kind`.
- The "18 families" sentence now reads 21, which `the_model_counts_the_families_it_specifies` checks.
- `adversary_w40_u5.rs` and `website/docs/concepts/observe.md` were outside the planned scope and were added.
- Merged first, before U1 and U2, whose adversaries were still running. It shares no file with them except `CHANGELOG.md`.
