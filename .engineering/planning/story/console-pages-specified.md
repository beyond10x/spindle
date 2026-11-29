---
format: aep.planning-md/3
id: story:console-pages-specified
kind: story
status: implemented
title: The observability console's sources and pages are specified in spindle.observe
relations:
- serves: vision:spindle
- decomposes: epic:observability-console
- depends_on: story:observe-label-vocabulary
scope:
- confidence: cited
  path: AGENTS.md
- confidence: inferred
  path: CHANGELOG.md
- confidence: cited
  path: Taskfile.yml
- confidence: cited
  path: crates/spindle-cli/tests/spindle-cli/adversary_w46_u2.rs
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
revision: 15
transitions:
- {from: "draft", to: "proposed", at: "2026-11-29T15:49:26Z", actor: "human:operator", revision: 11, decided_on: {"recorded":{"review_outcome":9}}}
- {from: "proposed", to: "active", at: "2026-11-29T15:49:26Z", actor: "human:operator", revision: 12, decided_on: {"recorded":{"review_outcome":9}}}
- {from: "active", to: "implemented", at: "2026-11-29T17:21:00Z", actor: "human:operator", revision: 15, decided_on: {"recorded":{"test_result":2,"review_outcome":10}}}
---
# The observability console's sources and pages are specified in spindle.observe

## Outcome

Guardrail 7: a console page and its sources have no home in any ESS document of this repository.
`spindle.observe` declares them before the console is built:

- a console source: one Prometheus URL and one or more model URLs;
- a page kind for system, domain, component, command, view, event, external, store, and the
  request page;
- what a page shows: per series, rate, errors and the p50, p95 and p99 of the family whose `level`
  matches the page, chosen from `MetricFamilies` by `level`, `kind`, `unit`, labels and label values,
  never by a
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
  a URL; `models`, one or more URLs) and `pages` (a list of `ConsolePage`, each with its id, kind,
  model URL and measures). It joins `OBSERVE_ROOTS` (`Taskfile.yml:7`), the fixture check's list
  (`:369`) and its validate-bundle lines (`:371-382`).
- D2: a new enum `ConsolePageKind`: `system`, `domain`, `component`, `command`, `view`, `event`,
  `external`, `store`, `request`. `NodeKind` stays as it is: it is the `spindle-topology/1` wire
  format (`ess/domains/observe.yaml:619-627`, `:741-747`) and has no component, store, system or
  request.
- D3: each node page kind reads one `MetricLevel` (`observe.yaml:559-571`): command→`command`,
  view→`view`, external→`external`, store→`store`, request→`ingress`, event→`binding`. The
  system, domain and component pages hold one section per level, each with that level's rules
  (D4), filtered by nothing, by the `domain` label value or by the `component` label value; a
  family without that label is left out of a domain or component section. A section exists only
  for a level with at least one `histogram` family: `admission`, `queue` and `deployment` have
  none and hold no section.
- D4: a page's measures come from two rules, never from a family name:
  - `ConsoleLatencyRule {level, unit: seconds, labels}`: every `histogram` family at the level
    whose labels include the rule's labels. It picks one or more families; the page shows one
    panel per family, titled by the family's `summary`, with rate (the histogram's `_count`), p50,
    p95 and p99. The store level picks `spindle_store_read_duration_seconds` and
    `spindle_store_append_duration_seconds`, two panels
    (`ess/fixtures/observe/metrics/families.json:155-170`).
  - `ConsoleErrorRule {level, labels, label, values}`: the one `counter` family at the level whose
    labels include the rule's labels and `label`, counted where `label` takes one of `values`. A
    label is usable only when `spindle.observe` enumerates its values: `status_class`
    (`StatusClass`, `observe.yaml:666-672`), whose request-page `values` are `[4xx, 5xx]`, and
    `result`, for
    which this story adds the enum `spindle.observe.ViewReadResult` (`answered`, `refused`, the
    values `spindle_view_reads_total` writes, `families.json:188-194`), whose view-page `values` are
    `[refused]`. Every
    other page kind carries no `errors` measure in this story; the fixture shows it absent.
  A node page selects its node's series by label values taken from its id: `domain`, `kind` and
  `name` where the family carries them, otherwise the one label that carries the node
  (`command` for `spindle_commands_total`, `families.json:28-33`). An event page reads the
  `binding` level through the bindings its event travels (the topology's `carries` edges,
  `observe.yaml:632-638`), selecting `kind` `binding` and `name` each binding; an event that no
  binding carries has a page with no measures. The request page selects by no label: it reads
  every series of its level for its model.
- D5: one store page per IR component when at least one store-level family carries the
  `component` label (`families.json:140-170`). Families give label names, not values
  (`observe.yaml:536-540`); filtering by live series is `story:console-model-pages`. Rally: 3.
- D6: rally declares no external cause, so a second fixture,
  `ess/fixtures/observe/console/served-review-pages.json`, is derived from
  `crates/spindle-cli/tests/fixtures/served-review`, which asks 3 external causes
  (`crates/spindle-cli/tests/spindle-cli/topology.rs:542-544`). It exists only to exercise the
  external page kind; the epic's second model for the console is `story:console-model-pages`'.
- D7: page ids follow `TopologyNode.id` (`observe.yaml:645-656`), such as
  `command:<qualified name>`, plus `component:<name>`, `store:<component>`, `system:<system>` and
  `request:<system>`. An id is unique within one model; each page carries its model URL, so two
  models' pages differ by it. Both fixtures name the sources `http://127.0.0.1:9090` (Prometheus)
  and one model URL, `http://127.0.0.1:4000/`.
- D8: a cargo test in `crates/spindle-cli/tests/spindle-cli/console_pages.rs` derives both fixtures
  from the IR (`spindle_spec::load`, as `topology.rs:270-271`) and `families.json`, with no server,
  and compares them with the committed files, so a stale fixture fails. The test's derivation is
  the reference the console's own (`story:console-model-pages`) is checked against; it ships in no
  crate.

## Acceptance

- `ess specify validate --path ess --strict-requires` (`Taskfile.yml:351`) exits 0 with
  `ConsolePages` declared.
- `task check:every_fixture_answer_validates_against_its_schema` validates both console fixtures
  against the `ConsolePages` bundle.
- `task check:the_generated_types_have_no_drift` passes, and `types.rs` and `types.ts` define
  `ConsolePages`, `ConsolePageKind`, `ConsoleLatencyRule`, `ConsoleErrorRule` and `ViewReadResult`.
- `rally_pages_hold_one_page_per_topology_node`: the domain, command, view, event and external page
  ids equal the IR's sets (3 / 5 / 3 / 8 / 0).
- `rally_pages_hold_one_component_page_per_component`: exactly `component:rally-table`,
  `component:rally-player-west` and `component:rally-player-east`.
- `rally_pages_hold_one_store_page_per_store_component`: 3 pages (D5).
- `rally_pages_hold_one_system_and_one_request_page`: exactly `system:rally` and `request:rally`.
- `served_review_pages_hold_its_external_causes`: 3 external pages, one per `<command>/<outcome>`
  of the served-review topology.
- `every_latency_rule_picks_histograms_of_its_level`: against `families.json`, each latency rule in
  either fixture picks one or more families, each a `histogram` in `seconds` at the rule's level;
  the store rule picks exactly 2.
- `every_error_rule_picks_one_counter`: each error rule picks exactly one `counter` family at its
  level carrying its `label`, and each of its `values` is a variant of that label's enum
  (`StatusClass` for `status_class`, `ViewReadResult` for `result`); only the request and view
  pages carry an error rule, with `values` `[4xx, 5xx]` and `[refused]`.
- `each_node_page_reads_its_level`: every node page's rules name the level D3 gives its kind; the
  system, domain and component pages hold one section per level.
- `every_node_page_selects_a_family`: every command, view, external, store and request page has a
  latency rule that picks at least one family carrying the labels it selects by; every event page
  of an event a binding carries reads each of those bindings, and every other event page holds no
  measure.
- `the_sources_name_every_page_model`: each fixture has one Prometheus URL and one model URL, and
  every page's model URL is one of the sources' models.
- `no_console_page_names_a_family`: no string in either fixture equals a `name` in
  `families.json`.
- `the_console_fixtures_are_derived_from_the_ir` (D8): the derived pages equal the committed files.
- Each case runs without a server, network or model call, within 60 s.

## Shared files

`story:trace-nouns-specified` also edits `ess/domains/observe.yaml`, `crates/spindle-observe-api/`
and `ui/src/api/generated/`; it runs after this story.

## Scope

Derived 2026-11-29 by one scoping pass at aeab6df53 (`wave/45`). Every line is **cited** or
**inferred**.

- `ess/domains/observe.yaml`: new nouns (and the enum `ViewReadResult`) beside `MetricKind` `:518-522`, `MetricFamily` `:524-546`,
  `MetricFamilies` `:548-557`, `MetricLevel` `:559-571`, `MetricUnit` `:573-580`,
  `MetricLabelKind` `:609-617` and `NodeKind` `:619-627` — cited
- `Taskfile.yml`: `OBSERVE_ROOTS` `:7` gets the new root; `generate:observe` `:341-346`;
  `check:the_observe_domain_validates` `:348-352`; `check:the_generated_types_have_no_drift`
  `:354-360`; the fixture check `:362-382`, its `for` list `:369` and validate-bundle lines
  `:371-382` each get one entry — cited
- Rewritten by `generate:observe`: `ess/generated/jsonschema/`, `crates/spindle-observe-api/`
  (`types.rs`, `source.schema.json`, `types-report.json`, `.ess-output/state.json`),
  `ui/src/api/generated/` (`types.ts` and the same three) — cited
- `ess/fixtures/observe/console/rally-pages.json` and `served-review-pages.json` (new, D6) — cited
- Rally inputs: `examples/rally/ess/components.yaml:2,20,34`;
  `domains/table.yaml:98,141,380,466-497,507`; `west.yaml`, `east.yaml` `:35,92,102,114`; rally
  declares no external cause — cited
- `crates/spindle-cli/tests/spindle-cli/console_pages.rs` (new) and `main.rs` (one `mod` line),
  loading the IR as the `surface` helper does (`topology.rs:270-271`) — inferred
- `docs/design/observe.md` § 6 (`:226`): one paragraph naming `ConsolePages` and its two rules;
  `CHANGELOG.md` `### Added` — inferred
- Not touched: `crates/spindle-ingress`, `ui/src/` outside `api/generated`, `NodeKind`'s
  variants — inferred
- Would collide with: anything that regenerates the observe projections or edits `observe.yaml`,
  `OBSERVE_ROOTS` or the fixture check's `for` list; wave 45 changed `observe.yaml`,
  `families.json` and the generated files, so wave 46 branches after wave 45 lands; regenerate,
  never resolve generated files by hand — cited

## Delivered

Wave 46, unit U2, merged into wave/46 at 687e40109 (unit ae39eab8f, adversary merge f4e400da1 of 1620971b4, round 2 f75883079). The adversary's red case: the `ConsolePages` schema accepted error values no enum of the label holds (`refused` on a request page, `5xx` on a view page).

Changed from the plan, during the wave:

- D4: `ConsoleErrorRule` holds `status_classes: Optional<List<StatusClass>>` or `results: Optional<List<ViewReadResult>>`, with an invariant that exactly the list matching `label` is present; `values` is gone. `ViewReadResult` is reached through `ConsolePages`, so D1's one new root holds.
- D8: `console_pages::the_node_pages_are_the_topology_nodes` compares the node pages with the nodes `GET /__spindle/topology` serves, for both fixtures.
- Component pages hold one section per level with a histogram (6 for rally).
- Not taken: `ConsoleSelection.value` is a `String`; where `label` is `kind` its values come from `MetricLabelKind`, so the schema accepts a kind no enum holds.
