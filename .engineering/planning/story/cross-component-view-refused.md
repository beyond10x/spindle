---
format: aep.planning-md/3
id: story:cross-component-view-refused
kind: story
status: implemented
title: A view that needs another process's store is refused by name
relations:
- serves: vision:spindle
- decomposes: epic:split-run
- depends_on: story:run-one-component
- depends_on: story:front-ingress
- depends_on: story:view-paging
scope:
- confidence: cited
  path: AGENTS.md
- confidence: cited
  path: CHANGELOG.md
- confidence: cited
  path: crates/spindle-cli/src/component.rs
- confidence: cited
  path: crates/spindle-cli/src/front.rs
- confidence: cited
  path: crates/spindle-cli/src/main.rs
- confidence: cited
  path: crates/spindle-cli/tests/fixtures/split-view
- confidence: cited
  path: crates/spindle-cli/tests/fixtures/split-view/domains/grants.yaml
- confidence: cited
  path: crates/spindle-cli/tests/fixtures/split-view/domains/resources.yaml
- confidence: cited
  path: crates/spindle-cli/tests/fixtures/split-view/environment.toml
- confidence: cited
  path: crates/spindle-cli/tests/fixtures/split-view/system.yaml
- confidence: cited
  path: crates/spindle-cli/tests/spindle-cli
- confidence: cited
  path: crates/spindle-cli/tests/spindle-cli/adversary_w56_u1.rs
- confidence: cited
  path: crates/spindle-cli/tests/spindle-cli/front.rs
- confidence: cited
  path: crates/spindle-cli/tests/spindle-cli/main.rs
- confidence: cited
  path: crates/spindle-cli/tests/spindle-cli/split_view.rs
- confidence: cited
  path: crates/spindle-host/src/host.rs
- confidence: cited
  path: crates/spindle-host/src/host/reader.rs
- confidence: cited
  path: crates/spindle-host/src/lib.rs
- confidence: cited
  path: crates/spindle-host/tests/spindle-host/adversary_w56_u1.rs
- confidence: cited
  path: crates/spindle-host/tests/spindle-host/cross_component_reads.rs
- confidence: cited
  path: crates/spindle-host/tests/spindle-host/main.rs
- confidence: cited
  path: crates/spindle-ingress/src/surface.rs
- confidence: cited
  path: crates/spindle-ingress/tests/spindle-ingress
- confidence: cited
  path: crates/spindle-ingress/tests/spindle-ingress/main.rs
- confidence: cited
  path: crates/spindle-ingress/tests/spindle-ingress/split_views.rs
- confidence: cited
  path: docs/design/spindle.md
- confidence: cited
  path: kpi/baseline/test.json
- confidence: cited
  path: website/docs/concepts/specification.md
revision: 10
transitions:
- {from: "draft", to: "proposed", at: "2026-12-01T12:42:10Z", actor: "human:operator", revision: 6, decided_on: {"recorded":{"review_outcome":6}}}
- {from: "proposed", to: "active", at: "2026-12-01T12:42:10Z", actor: "human:operator", revision: 7, decided_on: {"recorded":{"review_outcome":6}}}
- {from: "active", to: "implemented", at: "2026-12-01T14:49:52Z", actor: "human:operator", revision: 10, decided_on: {"recorded":{"test_result":2,"review_outcome":7}}}
---
# A view that needs another process's store is refused by name

## Outcome

In a split run, a view whose answer reads an entity that a component in another process owns is
refused by name, whatever rows the stores hold. Today the same read may answer rows, an empty list,
or a `501` that names the wrong cause.

- A view reads another component's entity through its source or through a reference of its source
  (a field `{related: {via, field}}`, or a filter path `<via>.<field>`). Where that component does
  not run in the process, the host refuses the read before it reads any row:
  `unsupported: view <view> reads <entity>, owned by component <component>, which runs in another
  process` (D1). `run --component` and `play --component` both run such a host
  (`Host::component`).
- The view's route answers `501` with that text, for an empty store too.
- `run --component` prints one `not served` line for each such view before it listens, and then
  listens and serves its other routes (D3). `admit --component <name>` prints the same line.
- `run --front` names the view in its start lines and in `GET /api/served` (`"served": false`,
  that reason). It forwards a read of the view and relays the component's `501` byte for byte
  (D2).
- A view that reads only the entities its own component owns is served as before. In one process
  (a served `run`, `run` on stdin, the embedded and browser hosts), every view is read as before,
  from each entity's owner's store.

This closes the epic's acceptance line "A view that reads another process's store answers `501`
with its named refusal" (`.engineering/planning/epic/split-run.md:94`) and its outcome line
(`:28`). The epic leaves "Views joined across processes" out (`:107`).

Relations:

- `decomposes epic:split-run`.
- `depends_on story:run-one-component`, `story:front-ingress` and `story:view-paging`. All three
  are delivered. `story:front-ingress` still reads `status: active` at 8054cd589; its Delivered
  section names wave 55.

Every line reference is read at 8054cd589 (`wave/55`, wave 55 integrated and closed).

## Why

The epic's outcome: "A view whose answer needs a store in another process is refused with a named
refusal" (`.engineering/planning/epic/split-run.md:28`).

### What a split component answers today

- A view is read from the store of the component that owns its source (`Host::row_of`,
  `crates/spindle-host/src/host.rs:2539-2555`; `Host::list_of`, `:2704-2717`). A referenced row is
  loaded from its owner's store (`Far::referenced` `:3828-3870`, through `loading_from`
  `:3809-3814` and `store_of` `:4137-4145`). The draft cited `host.rs:1206-1208` and
  `:1719-1738`, and so does the epic's table (`split-run.md:61`). Both have moved.
- `Host::component` holds only its own component's store (`crates/spindle-host/src/host/component.rs:557-614`;
  `peers` at `:617-633` tells running components apart by `self.components`).
- A component's ingress answers each request on the host's thread (`exchange.serve(host)`,
  `crates/spindle-cli/src/component.rs:792-803`). A view read there goes to `Host::listed_with`
  (`crates/spindle-ingress/src/answer.rs:286-293`). So on a split component, a view with a related
  field over another component's entity answers:
  - `200` with no rows where the source holds no row;
  - `200` with rows where every reference is empty (`crate::view::references` skips an empty
    reference, `crates/spindle-host/src/view.rs:1812-1834`);
  - `501` `unsupported: <owner> is not running` where one row names a referenced row
    (`host.rs:4144`).
  The answer depends on the data, and the text names no view.
- The read beside the host's thread (`Reader::list_of`, `crates/spindle-host/src/host/reader.rs:422-437`)
  refuses every such read as `<owner> is read on the host's thread only`. That text is wrong for
  a split run.
- Nothing names the view before a request. `spindle_host::reads` (`host.rs:3684-3703`) checks
  only that some component owns each entity. So the surface does not mark the route
  (`crates/spindle-ingress/src/surface.rs:2172-2176`), `admit --component` lists nothing
  (`crates/spindle-cli/src/main.rs:1670-1688`), and the front lists the view as served in
  `GET /api/served`. `run --component` prints no `not served` line at all: its ingress builds the
  surface and prints nothing of it (`component.rs:728-787`).

### The front

`run --front` builds its surface with `Surface::fixing_callers`, `proving_callers` or
`verifying_tokens` with no reached set (`crates/spindle-cli/src/front.rs:142-176`). It prints that
surface's report before it listens (`:195-197`) and answers `GET /api/served` from it (`:229`).
It forwards each checked request to the component whose surface carries the route
(`Forwarding::forward`, `:359-425`) and relays its status and body (`:382-390`). A view's route
belongs to the component that owns the view's domain (`surface.rs:1425`, ESS's
`bound_routes`). So the draft's `the_front_passes_the_refusal_on` needs no new forwarding: it
needs the component to answer the named `501`, and the front's own surface to name the view.

### What can read another component's entity

At the pinned ESS 0.99.2, a view reads beyond its source only through
`ResolvedView::references` (`ess-compiler` `src/ir.rs:2413`): one hop, by a related field or a
filter path through a reference (`ResolvedView::reads_through`, `:2674`). The rest reads nothing
of another entity:

- a computed field (`expr:`) reads the source row (`view.rs:1849`);
- an aggregation beside a reference is already refused (`view.rs:113-137`);
- parameters read no entity;
- `absent:` is refused (`view.rs:88-89`).

There is no join. A second case is inferred: a view whose source entity another component's
domain holds, served on the component that owns the view's domain. The host reads it from the
source's owner (`host.rs:2539-2555`). Whether ESS admits such a view is not verified.

ESS says nothing about views across components or processes. Its HTTP binding serves a view on
the component that owns its domain (ESS `docs/design/http-presentation-binding.md:180`). The
refusal is Spindle's, as it is for commands (`story:cross-component-related-reads`).

### The precedent for commands

`story:cross-component-related-reads` gave commands a reached set:

- `spindle_kernel::takes_reaching` (`crates/spindle-kernel/src/supported.rs:123-130`);
- `Surface::reaching` and `Reaching` (`surface.rs:1367-1416`, `:1545-1555`);
- `route()` passes the set to `refuse` (`surface.rs:2094-2183`, `:2250-2296`).

A served `run` reaches every component (`crates/spindle-cli/src/serve.rs:447-453`), and so does
`admit` without `--component` (`main.rs:1613-1617`). For views, `route()` still calls `reads` with
no reached set (`surface.rs:2172-2176`). This story gives views the same set.

## Decisions

- D1 (default A): where the refusal is decided.
  - A (default): in the host, before any row is read, and in a reaching check beside `reads` for
    the surface.
    - The check is one function in `host.rs` beside `readable` (`:3688-3703`). Given the view
      and the components a host runs, it refuses the first entity, the source and then each
      reference in the compiler's order, that a component not in that set owns. The refusal is
      `HostError::Unsupported` with the Outcome's text.
    - `Host::row_of` (`:2539`) and `Host::list_of` (`:2704-2710`) call the check with
      `self.components` before `store_of`. `Reader::list_of` (`reader.rs:422-437`) calls it with
      its components before `read_from`. A one-process host runs every component, so its answers
      do not change.
    - `spindle_host::reads_reaching(ir, view, reached)` sits beside `reads` (`host.rs:3684`) and
      is re-exported beside it (`crates/spindle-host/src/lib.rs:31-36`). `reads` keeps its
      signature.
    - `route()` (`surface.rs:2172-2176`) calls `reads_reaching` where a reached set is given, with
      the route's own component counted as reached, and `reads` where none is given.
      `Surface::new` and the other constructors without a set do not change, so
      `spindle-embed` (`crates/spindle-embed/src/lib.rs:174`) and `spindle-control`
      (`crates/spindle-control/src/control.rs:236`) answer as before.
  - B: only at the surface. Mark the route `Unserved::Ingress`, so the listener answers `501`
    before the host. Not taken: `Host::listed_with` and `Reader` stay data-dependent for every
    caller that is not a listener (`play --component`, the conformance target).
  - C: keep the per-request failure and only print the lines. Not taken: an empty store still
    answers `200`.
- D2 (default A): what the front does with such a view.
  - A (default): the front's surface reaches each route's own component alone. It is built
    through `Surface::reaching` with an empty set (`front.rs:142-176`).
    - For commands this equals today's construction: `foreign` with an empty set finds the same
      runner and owner as with none (`supported.rs:358-387`).
    - For views, the route's own component counts as reached (D1 A).
    - The front's start lines and `GET /api/served` then name the view. The front still forwards
      the read and relays the component's `501` (`front.rs:382-390`), so one place decides the
      answer and the front keeps "the answer is the component's answer".
    - A named constructor in place of the empty set is the implementor's choice, if the report
      names it.
  - B: the front answers the `501` itself and forwards nothing: a branch before `forward`
    (`front.rs:281-311`). Not taken: two places would build the text, and the front would answer
    for a component it did not ask.
  - C: leave the front as it is. Not taken: `GET /api/served` would list the view as served.
- D3 (B, the coordinator's decision in round 1): what `run --component` prints before it listens.
  - B (decided): only the refused-view lines.
    - The ingress builds its surface through `Surface::reaching` with the component alone
      (`component.rs:752-765`).
    - It prints one line per route whose operation is a view and whose `unserved` is
      `Unserved::Host`. Each line is `Route::not_served` (`surface.rs:409-418`), on stderr with
      the `b10x-spindle: ` prefix the component's other lines carry (`component.rs:798-809`).
      This is the same filter `admit` applies to views (`main.rs:1678-1684`).
    - Reasoning: the epic asks only that the view be refused by name (`split-run.md:28`, `:94`).
      Printing not-served commands and refused outcomes would be a second change to what every
      component prints, and no acceptance line asks for it. `admit --component` already names
      those (`main.rs:1613-1660`).
    - The cost: a component's start lines stay narrower than what a served `run` prints
      (`serve.rs:1022-1043`) and what `run --front` prints (`front.rs:195-197`). Widening them
      is left to a story that asks for it.
  - A (recommended in round 0, not taken): every line of `Surface::report`
    (`surface.rs:1938-1953`). It reaches past the epic.
- D4 (default A): the fixture.
  - A (default): a new `crates/spindle-cli/tests/fixtures/split-view/`, used by every new case,
    host, ingress and CLI alike. No existing fixture changes.
    - It is modelled on `crates/spindle-host/tests/fixtures/related` (`format: ess/34`), with
      both components `reached_by: network`.
    - `catalogue` owns `access.resources`: the entity `access.resources.Resource` and the
      command `AddResource`, as `related/domains/resources.yaml:8-22`, `:28-45`.
    - `grants` owns `access.grants`. Its entity `access.grants.Grant` holds `resource_id:
      Optional<access.resources.ResourceId>` with the relation `{kind: references, target:
      access.resources.Resource, via: resource_id}`, as `related/domains/grants.yaml:8-22`.
    - `IssueGrant` stores `resource_id: input.resource_id` and reads nothing of the catalogue,
      as `related/domains/grants.yaml:24-43`, which has no `related:` and no `when_related:`.
      So a split `grants` host takes it: `takes` refuses a read or a write of another
      component's entity, not a stored identity (`supported.rs:123-130`, `:358-387`). This is
      inferred.
    - The `grants` views:
      - `access.grants.Grants`: `grant_id`, `holder` and `resource_name: Optional<String>` with
        `field: {related: {via: resource_id, field: name}}`. That is the related-field branch,
        written as `related/domains/grants.yaml:83-92` writes it.
      - `access.grants.LiveGrants`: `grant_id` and `holder`, with `filter: resource_id.state ==
        Active`. That is the filter-path branch, written as
        `crates/spindle-host/tests/fixtures/filter-through/domains/tasks.yaml:86` writes it.
      - `access.grants.Holders`: `grant_id` and `holder`, which read only the source.
    - The field form is ESS's `ViewFieldSource {related: ViewRelated {via, field}}`, with
      unknown fields denied (`ess-domain` `src/view/navigation.rs:38-58` at ESS 0.99.2;
      `schemas/generated/ess.schema.json:4513`, `:4531`). The `related` fixture, written in
      that form, compiles in `crates/spindle-host/tests/spindle-host/related.rs` today.
    - `environment.toml` is as `front-split/environment.toml`: `channel = ["tcp"]` and
      `ingress.network = ["http-loopback"]`.
    - No event binding joins the two components, so neither waits for a link.
    - `front-split` stays unchanged, since `the_front_answers_the_model_and_served_routes` lists
      its routes (`crates/spindle-cli/tests/spindle-cli/front.rs:1275-1355`).
  - B: add the views to `front-split` or `cross-component-reads`. Not taken: either changes
    delivered cases.
  - Not covered by a case: a view whose source another component owns. That case is inferred
    (Why), and the fixture does not declare one.

## Acceptance

Each case fails before the change, or is named a guard. Every listener binds on loopback. No case
makes a network request off loopback or a model call. Each case ends within 60 s, every wait
bounded by `START_WITHIN`, and the `spindle-host`, `spindle-ingress` and `spindle-cli` test steps
stay within 120 s. New cases go into each crate's one test binary.

Every case uses `split-view` (D4). `R` is the refusal of `access.grants.Grants`: `unsupported:
view access.grants.Grants reads access.resources.Resource, owned by component catalogue, which
runs in another process`. `R'` is the same refusal for `access.grants.LiveGrants`.

### Host cases

These go in `crates/spindle-host/tests/spindle-host/cross_component_reads.rs`. The fixture is read
as `../spindle-cli/tests/fixtures/split-view`, as `:58-60` reads `metering-split`. The hosts are
`split_host(…, "grants")` and `one_host` (`:105-120`).

- `a_split_host_refuses_a_view_across_processes_before_reading`.
  - Setup: a split `grants` host with an empty store.
  - After the change: `list` of `access.grants.Grants` is refused with `R`, and `list` of
    `access.grants.LiveGrants` is refused with `R'`.
  - Before the change: both answer `Ok` with no rows. No row exists, so no reference is loaded
    (`host.rs:2704-2717`).
- `a_split_host_refuses_it_whatever_the_rows_hold`.
  - Setup: on a split `grants` host, `IssueGrant` `g1` is sent with `resource_id: null`, and
    `access.grants.Grants` is listed. Then `IssueGrant` `g2` is sent with `resource_id: "r1"`,
    and the view is listed again. No resource row exists anywhere.
  - After the change: both reads are refused with `R`.
  - Before the change: the first read answers one row (`g1`, no `resource_name`), because an
    empty reference is skipped (`view.rs:1812-1834`). The second answers `unsupported: catalogue
    is not running`, because `g2`'s reference is loaded from a store this host does not run
    (`host.rs:3855`, `:4144`).
- `a_reader_refuses_a_view_across_processes_by_name`.
  - Setup: a split `grants` host with an empty store, read through `host.reader().list(…)`.
  - After the change: `access.grants.Grants` is refused with `R`.
  - Before the change: it is refused as `catalogue is read on the host's thread only`
    (`reader.rs:424-437`).
- `reads_reaching_names_the_view`.
  - On the fixture's model, `spindle_host::reads_reaching` with `{grants}` is refused with `R`
    for `Grants` and with `R'` for `LiveGrants`. With `{grants, catalogue}` both pass.
    `access.grants.Holders` passes with `{grants}`.
  - Before the change: the function does not exist, so the case does not compile.
- Guard `a_one_host_view_across_components_is_read_as_before`. On `one_host`, `AddResource` `r1`
  is sent with name `lamp`, then `IssueGrant` `g2` with `r1`. `access.grants.Grants` answers
  `g2` with `resource_name` `lamp`, and `LiveGrants` lists `g2`. It passes before and after.

### Ingress case

This is a new module of `crates/spindle-ingress/tests/spindle-ingress/`, with the fixture read as
`../spindle-cli/tests/fixtures/split-view`.

- `a_view_across_processes_is_unserved_where_reach_is_given`.
  - Under `Surface::reaching({grants}).fixing_callers(&ir, &["grants"], None, &[])`, the
    `Grants` and `LiveGrants` routes are `Unserved::Host` with `R` and `R'`, and `Holders` is
    served. Under `Surface::reaching(&BTreeSet::new())` the marks are the same.
  - Before the change, all three routes are served under both.
  - The guard half, which passes before and after: `Surface::new(&ir, &["grants"], None)` marks
    none of the three.

### CLI cases

These go in a new module `crates/spindle-cli/tests/spindle-cli/split_view.rs`. `catalogue` and
`grants` are launched as `run --component` the way `split_component` launches them
(`front.rs:506-527`), and the front is started as `front` starts it (`:280`).

- `a_view_across_processes_is_named_at_start`.
  - After the change: `grants` prints exactly two `not served` lines on stderr before its
    listening line, one for `access.grants.Grants` (reason `R`) and one for `LiveGrants`
    (reason `R'`). It prints none for `Holders` and no other `not served` line (D3 B).
  - Before the change: it prints no `not served` line (`component.rs:728-787`).
- `the_refused_view_answers_501`.
  - The read is `GET` of `access.grants.Grants` at `grants`' ingress, once on an empty store and
    once after `IssueGrant` `g2` with `resource_id: "r1"`, sent to the same ingress.
  - After the change: each read answers `501` with `R`.
  - Before the change: the first read answers `200` with `{"rows": []}`. The second answers
    `501` with `unsupported: catalogue is not running`.
- `the_front_passes_the_refusal_on`.
  - The same two reads go through `run --front` over both components.
  - After the change: each answers the same status and the same body bytes as the direct read.
  - Before the change: the front relays `200` with no rows for the first read, and the case
    asserts `501` with `R`.
- `the_front_names_the_refused_view`.
  - After the change: the front prints the two `not served` lines of the first case before it
    listens. In its `GET /api/served`, the rows for `Grants` and `LiveGrants` have `"served":
    false` with `reason` `R` and `R'` (`crates/spindle-ingress/src/console.rs:559-562`), and the
    row for `Holders` has `"served": true`.
  - Before the change: all three rows are `"served": true`.
- `admit_names_the_view_for_a_component`.
  - After the change: `admit --component grants` prints the two `not served` lines.
  - Before the change: it prints none (`main.rs:1678`, `Surface::new` with no reached set).
- Guard `admit_without_a_component_names_no_view`: `admit` without `--component` prints no
  `not served` line for the three views.
- Guard `a_refused_view_does_not_stop_the_process`: after its start lines, `grants` prints its
  listening line, and `IssueGrant` `g1` sent to its ingress answers its declared status.
- Guard `a_local_view_is_served`: after `g1`, `access.grants.Holders` answers `g1`'s row at
  `grants`' ingress and through the front.
- Guard `one_process_serves_the_view_across_components`: in a served `run` of `split-view`,
  `AddResource` `r1` (`lamp`) and `IssueGrant` `g2` with `r1` are sent. `Grants` then answers
  `g2` with `resource_name` `lamp`.

### Unchanged and passing

- the rest of `cross_component_reads.rs`, `related.rs`, `front.rs`, `run_component.rs`,
  `split_causes.rs` and `split_restart.rs`;
- every `spindle-ingress` and `spindle-embed` test.

### Other checks

- `task docs-check` passes. `cargo clippy --workspace --all-targets -- -D warnings` passes.
- The report names each new case's measured time, and any case over 5 s by name.

## Scope

Every line reference is read at 8054cd589. Each line is **cited** (read in the tree) or
**inferred** (a reading that could be wrong). The full list of files the change lands on comes
first, and its details follow.

### Files the change lands on

- `crates/spindle-host/src/host.rs`. Cited.
- `crates/spindle-host/src/host/reader.rs`. Cited.
- `crates/spindle-host/src/lib.rs`. Cited.
- `crates/spindle-ingress/src/surface.rs`. Cited.
- `crates/spindle-cli/src/component.rs`. Cited.
- `crates/spindle-cli/src/front.rs`. Cited.
- `crates/spindle-cli/src/main.rs`. Cited.
- `crates/spindle-cli/tests/fixtures/split-view/system.yaml`,
  `.../domains/resources.yaml`, `.../domains/grants.yaml` and `.../environment.toml`, all new.
  Inferred.
- `crates/spindle-host/tests/spindle-host/cross_component_reads.rs`. Cited.
- `crates/spindle-ingress/tests/spindle-ingress/split_views.rs` (new) and
  `crates/spindle-ingress/tests/spindle-ingress/main.rs` (its `mod` line). Inferred name.
- `crates/spindle-cli/tests/spindle-cli/split_view.rs` (new) and
  `crates/spindle-cli/tests/spindle-cli/main.rs` (its `mod` line beside `:100`). Inferred name.
- `crates/spindle-cli/tests/spindle-cli/front.rs`: its helpers become `pub(super)`, and no case
  changes. Inferred.
- `website/docs/concepts/specification.md`, `docs/design/spindle.md`, `AGENTS.md` and
  `CHANGELOG.md`. Cited.

### Details

- **Primary surface:** the view check in `host.rs` and the reaching view check in `surface.rs`
  `route()`. Cited.
- **`crates/spindle-host/src/host.rs`:** cited.
  - The new check and `reads_reaching` go beside `reads` and `readable` (`:3684-3703`).
  - The check is called in `row_of` (`:2534-2580`, before `store_of` at `:2555`) and in
    `list_of` (`:2704-2717`, before `:2710`).
  - The documentation of `Host::view` (`:2465-2501`) and of `list_with` names the refusal.
- **`crates/spindle-host/src/host/reader.rs`:** the check goes in `list_of` (`:422-437`), before
  the lookups after `read_from` (`:491-506`). Cited.
- **`crates/spindle-host/src/lib.rs:31-36`:** `reads_reaching` is re-exported beside `reads`.
  Cited.
- **`crates/spindle-ingress/src/surface.rs`:** cited.
  - The view arm of `route()` (`:2172-2176`) changes.
  - The `Unserved::Host` doc (`:386-389`) and the `Reaching` docs (`:1367-1416`, `:1545-1555`)
    name views.
- **`crates/spindle-cli/src/component.rs`:** in `ingress` (`:728-787`), the surface is built
  through `Surface::reaching` with the component (`:752-765`), and the refused-view lines are
  printed before the listener is bound (D3 B). Cited.
- **`crates/spindle-cli/src/front.rs`:** `surface` (`:142-176`) is built reaching each route's
  own component (D2). The forward loop (`:249-313`) and `Forwarding` (`:333-505`) are not
  touched. Cited.
- **`crates/spindle-cli/src/main.rs`:** `unserved_views` (`:1670-1688`) builds its surface
  through `Surface::reaching` with the component given, or with every component, as
  `unsupported_outcomes` builds its set (`:1613-1617`). Cited.
- **Tests:**
  - `cross_component_reads.rs`: the new cases go beside `:370`, with a path function for
    `split-view` beside `:54-60`. Cited.
  - The ingress and CLI modules are as listed above. Inferred.
  - The `front.rs` helpers the CLI module reuses are `listening` `:226`, `front` `:280`,
    `request` `:113` and `split_component` `:506`. `split_component` takes the fixture as an
    argument, or a sibling helper does. Inferred.
- **Fixture:** `split-view`, D4. Inferred.
- **Documents:**
  - `website/docs/concepts/specification.md` § Views (`:137-150`): one paragraph on a split run,
    beside the commands' paragraph (`:97-106`). Cited.
  - `docs/design/spindle.md` § 11: the row "a read of another component's entity" (`:438`)
    gains views, or a new row follows it. Which of the two is inferred.
  - `AGENTS.md`: the rows `crates/spindle-host/` (`:32`, `reads_reaching`),
    `crates/spindle-ingress/` (`:38`, a view refused by reach) and `crates/spindle-cli/` (`:40`,
    `--component` names its refused views). Cited.
  - `CHANGELOG.md`: one entry under `## [Unreleased]` (`:7`). The section is inferred as
    `### Changed`, since a split component's answer for such a view changes.
  - `website/docs/reference/cli.md`: unchanged, since no flag changes. Inferred.
- **Read only:** cited.
  - `crates/spindle-host/src/view.rs` (`:81-137`, `:1812-1834`): the check reads
    `ResolvedView::references` and the source and changes nothing here.
  - `crates/spindle-kernel/src/supported.rs:123-130`, `:358-387`;
  - `crates/spindle-cli/src/serve.rs:447-453`, `:1022-1043`;
  - `crates/spindle-ingress/src/answer.rs:286-293`, `:438-446`;
  - `crates/spindle-ingress/src/console.rs:545-570`;
  - `crates/spindle-host/tests/fixtures/related`, the model for `split-view`.
- **Not touched:** cited.
  - `crates/spindle-embed`.
  - `crates/spindle-control`: `view_paths` (`control.rs:234-249`) keeps `Surface::new` and
    lists the view, and its read gets the component's `501`.
  - `crates/spindle-kernel` and `cli.rs`.
  - `Cargo.toml` and `Cargo.lock`.
  - Every existing fixture.
  - `.engineering/planning/`.
- **Would collide with:**
  - `story:front-ingress` (delivered): this story changes only `front.rs` `surface`
    (`:142-176`), the construction that story's D8 A chose, and reuses its test helpers. Cited.
  - `story:kubernetes-render` (draft, `epic:kubernetes-target`): it edits `main.rs` for
    `Render`. This story edits only `unserved_views` there. Low. Cited.
  - `story:kubernetes-scrape-marks` and `story:console-image-published` (drafts,
    `epic:kubernetes-target`): no shared file. Cited.
  - No other draft of `epic:split-run` remains.
  - `story:component-process-observe` (draft, `epic:runtime-observability-depth`): it scopes
    `crates/spindle-cli/src/component.rs`, and both would edit the surface built in `ingress`.
    Inferred.
  - Any unit that edits `surface.rs` `route()` or `Reaching`, or `host.rs` `readable`.
- **Not in this story:**
  - Reading another process's store for a view, which the epic excludes (`split-run.md:107`).
  - The other `not served` lines on a component's start (D3 B).
  - `deploy` launching a front.
  - The epic's stale `host.rs` citations (`split-run.md:61`), which are the coordinator's.
- **Confidence:**
  - High for the host and the surface: both copy the commands' reached set line for line.
  - Medium:
    - D2's empty set at the front;
    - where the CLI cases' helpers live;
    - that a split `grants` host takes `IssueGrant`, which stores an identity and reads nothing
      of the catalogue.
  - Low for the case of a view whose source another component owns, which no case covers.

## Delivered

Wave 56, unit U1, merged into wave/56 at 4fc56f483 (unit 45adb45ce, adversary cases 74cb08907 merged at 121317419). A host given the set of components it reaches refuses a view whose answer reads an entity owned by a component outside that set, through its source or through a reference (a related field or a filter path), before it reads any row: in `row_of`, `list_of` and `Reader::list_of`, through `reads_reaching` beside `reads`. The surface answers such a view's route `501` with the refusal "view <view> reads <entity>, owned by component <component>, which runs in another process". `run --component` prints one line per refused view before listening and no other `not served` line (D3 B); `run --front` names it in its start lines and `/api/served` and relays the component's `501` unchanged; `admit --component` names it. A one-process run and an embedded host read such a view as before. The cases run on the new `split-view` fixture; no existing fixture changed.

The adversary found no red case. It added seven cases: a single-row read on a split host, a view whose source another component owns (ESS 0.99.2 accepts one; the plan had left it unverified), the trusting component arm and the proving front arm. Two of them fail against mutants the unit's suite let through: the check removed from `row_of`, and the source dropped from the check. ESS refuses paging, sorting or aggregating through a reference, a measure `where:` through one, and a chain of two hops, so none of those reaches the check.

Changed from the plan, during the wave:

- The front cases give `catalogue` an address nothing listens on instead of starting it; no read in those cases reaches it.
- The guard `a_refused_view_does_not_stop_the_process` asserts `202` for `IssueGrant`, as ESS answers it.
- One adversary case on a proving front reads the start lines only: `GET /api/served` without a proof answers `403` there, which this story does not change.
- The workspace test count rose from 2831 to 2846 in the unit; the wave's count is taken once on the integration commit after U2 merges.
