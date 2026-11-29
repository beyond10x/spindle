---
format: aep.planning-md/3
id: story:console-pages-specified
kind: story
status: draft
title: The observability console's sources and pages are specified in spindle.observe
relations:
- serves: vision:spindle
- decomposes: epic:observability-console
- depends_on: story:observe-label-vocabulary
scope:
- confidence: inferred
  path: CHANGELOG.md
- confidence: cited
  path: Taskfile.yml
- confidence: inferred
  path: crates/spindle-cli/tests/spindle-cli/console_pages.rs
- confidence: inferred
  path: crates/spindle-cli/tests/spindle-cli/main.rs
- confidence: cited
  path: crates/spindle-observe-api
- confidence: inferred
  path: docs/design/observe.md
- confidence: cited
  path: ess/domains/observe.yaml
- confidence: cited
  path: ess/fixtures/observe/console
- confidence: cited
  path: ess/generated/jsonschema
- confidence: cited
  path: ui/src/api/generated
revision: 7
---
# The observability console's sources and pages are specified in spindle.observe

## Outcome

Guardrail 7: a console page and its sources have no home in any ESS document of this repository.
`spindle.observe` declares them before the console is built:

- a console source: one Prometheus URL and one or more model URLs;
- a page kind for system, domain, component, command, view, event, external, store, and the
  request page;
- what a page shows: per series, rate, errors and the p50, p95 and p99 of the family whose `level`
  matches the page, chosen from `MetricFamilies` by `level`, `kind`, `unit` and labels, never by a
  family name written into the console;
- where each page comes from, for one model:
  - domain, command, view, event and external pages: one per node of that kind in the model's
    topology (`spindle.observe.NodeKind`, `ess/domains/observe.yaml:619-627`);
  - component pages: one per component of the IR the model URL answers at `/api/model` (the
    topology has no component node);
  - store pages: one per component that the families report at level `store` (the topology has no
    store node, and a model URL does not expose its environment's store binding);
  - one system page and one request page per model.

Lines are read at aeab6df53 (`wave/45`).

## Decisions

- D1: one new root, `spindle.observe.ConsolePages`, holds `sources` (`ConsoleSource`: `prometheus`,
  a URL; `models`, one or more URLs) and `pages` (a list of `ConsolePage`). It joins
  `OBSERVE_ROOTS` (`Taskfile.yml:7`), the fixture check's list (`:369`) and its validate-bundle
  lines (`:371-382`).
- D2: a new enum `ConsolePageKind`: `system`, `domain`, `component`, `command`, `view`, `event`,
  `external`, `store`, `request`. `NodeKind` stays as it is: it is the `spindle-topology/1` wire
  format (`observe.yaml:619-627`, `:741-747`) and has no component, store, system or request.
- D3: the specification states the `MetricLevel` (`observe.yaml:559-571`) each page kind reads:
  command→`command`, view→`view`, external→`external`, store→`store`, request→`ingress`,
  event→`binding` (the `kind` label carries `event`, `:609-617`). System, domain and component pages
  read every level, filtered by nothing, by the `domain` label and by the `component` label.
- D4: a page's measures (`ConsoleMeasure`: `rate`, `errors`, `p50`, `p95`, `p99`) are each chosen
  by a rule `{level, kind, unit, labels}`; the label set is part of the rule because level, kind
  and unit alone do not pick one family (the command level has two seconds histograms and three
  counters with unit `none`, `ess/fixtures/observe/metrics/families.json:28-57`, `:236-241`). `rate` is the
  histogram's `_count`. A page kind whose level has no counter that the rule can pick for
  `errors` carries no `errors` measure; the fixture shows that as an absent measure, never as a
  family name.
- D5: one store page per IR component when at least one store-level family carries the
  `component` label (`families.json:140-169`). Families give label names, not values
  (`observe.yaml:536-540`); filtering by live series is `story:console-model-pages`. Rally: 3.
- D6: rally declares no external cause, so a second fixture,
  `ess/fixtures/observe/console/served-review-pages.json`, is derived from
  `crates/spindle-cli/tests/fixtures/served-review`, which asks external causes
  (`crates/spindle-cli/tests/spindle-cli/topology.rs:7-8`).
- D7: page ids follow `TopologyNode.id` (`observe.yaml:645-656`), such as
  `command:<qualified name>`, plus `component:<name>`, `store:<component>`, `system:<system>` and
  `request:<system>`. Each page carries its model URL.
- D8: a cargo test in `crates/spindle-cli/tests/spindle-cli/console_pages.rs` derives both fixtures
  from the IR (`spindle_spec::load`, as `topology.rs:270-271`), with no server, and compares them
  with the committed files, so a stale fixture fails.

## Acceptance

- `ess specify validate --path ess --strict-requires` (`Taskfile.yml:351`) exits 0 with
  `ConsolePages` declared.
- `task check:every_fixture_answer_validates_against_its_schema` validates both console fixtures
  against the `ConsolePages` bundle.
- `task check:the_generated_types_have_no_drift` passes, and `types.rs` and `types.ts` define
  `ConsolePages` and `ConsolePageKind`.
- `rally_pages_hold_one_page_per_topology_node`: the domain, command, view, event and external page
  ids equal the IR's sets (3 / 5 / 3 / 8 / 0).
- `rally_pages_hold_one_component_page_per_component`: exactly `rally-table`, `rally-player-west`
  and `rally-player-east`.
- `rally_pages_hold_one_store_page_per_store_component`: 3 pages (D5).
- `rally_pages_hold_one_system_and_one_request_page`.
- `no_console_page_names_a_family`: no string in either fixture equals a `name` in
  `families.json`.
- `served_review_pages_hold_its_external_causes`: one external page per `<command>/<outcome>` the
  served-review topology has.
- `the_console_fixtures_are_derived_from_the_ir` (D8): the derived pages equal the committed files.
- Each case runs without a server, network or model call, within 60 s.

## Shared files

`story:trace-nouns-specified` also edits `ess/domains/observe.yaml`, `crates/spindle-observe-api/`
and `ui/src/api/generated/`; it runs after this story.

## Scope

Derived 2026-11-29 by one scoping pass at aeab6df53 (`wave/45`). Every line is **cited** or
**inferred**.

- `ess/domains/observe.yaml`: new nouns beside `MetricKind` `:518-522`, `MetricFamily` `:524-546`,
  `MetricFamilies` `:548-557`, `MetricLevel` `:559-571`, `MetricUnit` `:573-580`,
  `MetricLabelKind` `:609-617` and `NodeKind` `:619-627` — cited
- `Taskfile.yml`: `OBSERVE_ROOTS` `:7` gets the new root; `generate:observe` `:341-346`;
  `check:the_observe_domain_validates` `:348-352`; `check:the_generated_types_have_no_drift`
  `:354-360`; the fixture check `:362-382`, its `for` list `:369` and validate-bundle lines
  `:371-382` each get one entry — cited
- Rewritten by `generate:observe`: `ess/generated/jsonschema/`, `crates/spindle-observe-api/`
  (`types.rs`, `source.schema.json`, `types-report.json`, `.ess-output/state.json`),
  `ui/src/api/generated/` (`types.ts` and the same three) — cited
- `ess/fixtures/observe/console/rally-pages.json` (new) — cited
- Rally inputs: `examples/rally/ess/components.yaml:2,20,34`;
  `domains/table.yaml:98,141,380,466-497,507`; `west.yaml`, `east.yaml` `:35,92,102,114`; rally
  declares no external cause — cited
- `crates/spindle-cli/tests/spindle-cli/console_pages.rs` (new) and `main.rs` (one `mod` line),
  loading the IR as the `surface` helper does (`topology.rs:270-271`) — inferred
- `docs/design/observe.md` § 6 (`:226`), `CHANGELOG.md` — inferred
- Not touched: `crates/spindle-ingress`, `ui/src/` outside `api/generated`, `NodeKind`'s
  variants — inferred
- Would collide with: anything that regenerates the observe projections or edits `observe.yaml`,
  `OBSERVE_ROOTS` or the fixture check's `for` list; wave 45 changed `observe.yaml`,
  `families.json` and the generated files, so wave 46 branches after wave 45 lands; regenerate,
  never resolve generated files by hand — cited

