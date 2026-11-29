---
format: aep.planning-md/3
id: story:request-histogram-operation-labels
kind: story
status: draft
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
  path: crates/spindle-ingress/src/observe.rs
- confidence: cited
  path: crates/spindle-ingress/src/observe/metrics.rs
- confidence: cited
  path: crates/spindle-ingress/tests/spindle-ingress/observe.rs
- confidence: cited
  path: ess/fixtures/observe/metrics/families.json
- confidence: inferred
  path: website/docs/concepts/observe.md
revision: 4
---
# The request histogram names the operation it routed

## Outcome

`spindle_http_request_duration_seconds` (`crates/spindle-ingress/src/observe/metrics.rs:80-88`,
labels `method` and `route` today) also carries the `domain`, `kind` and `name` of the operation a
request routed to, from the vocabulary of `story:observe-label-vocabulary`, so a reader can split
ingress time by command or view as the deeper families of `story:store-and-kernel-durations` do.
An unrouted request, and a request of kind `console`, has an empty `name`.

## Why

Part 2 of `story:store-and-kernel-durations`, split off when wave 39 was scoped on 2026-11-29. It
changes an existing family's exposition, which `story:observe-label-vocabulary` (its D1 A) kept
fixed, and four tests pin those labels; it edits `metrics.rs` `FAMILIES` and `families.json` like
the first part, so it runs after it.

## Acceptance

- `the_request_histogram_names_the_routed_operation` (spindle-ingress `tests/spindle-ingress/observe.rs`):
  each sample of a routed request carries the routed command's or view's `domain`, `kind` and `name`.
- `an_unrouted_request_has_an_empty_name` (same file): a request to no route is counted with an
  empty `name`.
- `a_console_request_has_an_empty_name` (same file): a request of kind `console` is counted with
  an empty `name`.
- `metrics::tests::an_aggregated_scrape_drops_the_specified_labels`: an aggregated scrape writes
  `domain` and `name` empty on the request histogram.
- `ess/fixtures/observe/metrics/families.json` lists the request histogram with its new labels, and
  `metrics::tests::the_families_are_the_specified_families` holds it equal to `FAMILIES`.
- The tests that pin the request histogram's labels (`tests/spindle-ingress/observe.rs:457`,
  `adversary_prometheus.rs:238`, `metrics.rs:848-849`) expect the new label set.

## Scope

Derived 2026-11-29 from the `story-scoper` report of `story:store-and-kernel-durations` at
9e4fdd80f. Every line is **cited** (read from the story or the tree) or **inferred** (a reading
that could be wrong).

- **Primary surface:** `crates/spindle-ingress/src/observe.rs`: the request duration key
  `[String; 2]` (`:614`, `:665`, built at `:782`, counted `:797-803`) and `Note` (`:507-512`,
  `operation` = the routed command's or view's qualified name, `listener.rs:1366-1376`) — cited
- **Files:** `crates/spindle-ingress/src/observe/metrics.rs` (the request histogram `:80-88`,
  `KEPT_LABELS` `:770`) and `ess/fixtures/observe/metrics/families.json`; `SPECIFIED_LABELS`
  already holds `domain` and `name` from `story:store-and-kernel-durations`
  — cited
- **Tests that pin the labels:** `crates/spindle-ingress/tests/spindle-ingress/observe.rs:457`,
  `crates/spindle-cli/tests/spindle-cli/adversary_prometheus.rs:238`, `metrics.rs:848-849` (the
  expected request histogram lines of `an_aggregated_scrape_drops_the_specified_labels`) — cited
- **Documents:** `website/docs/concepts/observe.md:56-67`, `CHANGELOG.md` `[Unreleased]` — inferred
- **Would collide with:** `story:store-and-kernel-durations` (`metrics.rs`, `families.json`); it
  runs after that story

## Proposed decisions

Taken from the scoper's D2 A for `story:store-and-kernel-durations`; to be confirmed when this
story is scoped for a wave.

- The request histogram keeps `method` and `route` and gains `domain`, `kind` and `name`; `name` is
  empty when unrouted and for `kind="console"`.
- No change to `SPECIFIED_LABELS`: `story:store-and-kernel-durations`, which this story depends on,
  adds `domain` and `name` to it, so the aggregated mode already empties them.
