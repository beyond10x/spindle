---
format: aep.planning-md/3
id: review-result:wave56-adversary-U1-r1
kind: review-result
status: active
title: Adversary, round 1, on wave 56 U1
relations:
- reviews: story:cross-component-view-refused
revision: 1
---
unit: wave 56 U1 story:cross-component-view-refused, unit commit 45adb45ce (cases at 74cb08907 on adv/w56-views)
verdict: CONFIRMED (no red case on the unit commit; two mutants the unit's suite misses, both caught by the added cases)
cases: executed 345→348 (spindle-host), 1019→1023 (spindle-cli), red 0
origin: introduced 3 / pre-existing 0 / undecided 0
wrote-outside-worktree: 18 paths, all in the assigned scratch directory (part 6); the build node still holds its mirror of the removed mutant copy
needs-coordinator: none

## 1. Diff (`git --no-pager diff --stat 45adb45ce 74cb08907`)

```
 .../tests/spindle-cli/adversary_w56_u1.rs          | 314 ++++++++++++++++++++
 crates/spindle-cli/tests/spindle-cli/main.rs       |   1 +
 .../tests/spindle-host/adversary_w56_u1.rs         | 327 +++++++++++++++++++++
 crates/spindle-host/tests/spindle-host/main.rs     |   2 +
 4 files changed, 644 insertions(+)
```

All four paths are test files. No implementation file was touched. Two empty stray files
(`adversary_w56_u1.rs.new` and `.tail`, from a shell slip) were in
`crates/spindle-cli/tests/spindle-cli/` for under a minute and were removed before anything ran
and before the commit.

## 2. Cases added

Host cases are in `crates/spindle-host/tests/spindle-host/adversary_w56_u1.rs`. CLI cases are in
`crates/spindle-cli/tests/spindle-cli/adversary_w56_u1.rs`. Every case uses `split-view`. The host
cases add three views to a copy of it made per case, which leaves the fixture unchanged:

- `access.grants.Shelf` and `ShelfPage` (paged, `order_by: [name desc]`), both with source
  `access.resources.Resource`;
- `access.grants.Named`, with `filter: resource_id.name == param.wanted`.

ESS 0.99.2 admits all three (`ess specify validate`, toolchain 0.99.2: "valid").

First runs, cases alone:

- `cargo nextest run -p spindle-host --locked -E 'test(adversary_w56_u1)'` exited 0, 3 passed.
- `cargo nextest run -p spindle-cli --locked -E 'test(adversary_w56_u1)'` exited 100, 3 passed
  and 1 failed. The failure was a wrong assumption in the case, not a finding (case 6). The case
  was corrected and run alone again: exit 0, 4 passed.

1. `adversary_w56_u1_a_single_row_read_is_refused_by_name` (host :157). On a split `grants`
   host, `Host::view` and `Host::view_uncounted` of `Grants` and `LiveGrants` answer `R` / `R'`
   in each state: empty store, `g1` (no resource), `g2` (`r1`). On a host running both
   components, `view(Grants, g2)` answers `resource_name` `lamp`. **GREEN now** (0.012 s). It
   catches mutant M1 (part 4, F1):
   ```
   FAIL adversary_w56_u1::adversary_w56_u1_a_single_row_read_is_refused_by_name
   panicked at crates/spindle-host/tests/spindle-host/adversary_w56_u1.rs:148:25:
   access.grants.Grants: refused, not answered None
   ```
2. `adversary_w56_u1_a_view_whose_source_another_component_owns_is_refused` (host :218).
   - `reads_reaching({grants})` refuses `Shelf` and `ShelfPage` with `R`-shaped text, and
     `{grants, catalogue}` passes.
   - On a split `grants` host, each read path answers that text: `list`, a paged `listed_with`
     (`page 1, size 10`), `reader().list`, a paged `reader().listed_with`, and `view`.
   - A host running both components reads `Shelf`.

   **GREEN now** (0.014 s). It catches mutant M1 (its single-row read) and mutant M2 (F2):
   ```
   M1: panicked at .../adversary_w56_u1.rs:249:5: assertion `left == right` failed: single row
     left: "unsupported: catalogue is not running"
    right: "unsupported: view access.grants.Shelf reads access.resources.Resource, owned by component catalogue, which runs in another process"
   M2: panicked at .../adversary_w56_u1.rs:148:25: access.grants.Shelf: refused, not answered ()
   ```
3. `adversary_w56_u1_a_parameter_filter_through_a_reference_is_refused` (host :273).
   - `Named` with `wanted=lamp` is refused by name in three places: `reads_reaching({grants})`;
     the split host's `list_with`, on an empty store and after `g1`; and its reader.
   - A host running both components keeps `g2` only.

   **GREEN now** (0.013 s). No mutant was run for this case.
4. `adversary_w56_u1_catalogue_names_no_view_at_start` (cli :202). `catalogue` as
   `run --component` prints no `not served` line before it listens. **GREEN now** (0.03 s).
5. `adversary_w56_u1_a_component_trusting_its_front_names_the_view` (cli :217). `grants` with
   `--trusted-caller-header Spindle-Caller --trusted-caller-secret <file>` prints exactly the two
   lines (the `Some(trusting)` arm, component.rs:764). **GREEN now** (0.03 s).
6. `adversary_w56_u1_a_proving_front_names_the_view` (cli :244). A front with
   `--trusted-caller-header X-Caller --trusted-caller-secret <f1> --front-secret <f2>` prints the
   two view lines and none for `Holders` (front.rs:160 arm). **GREEN now** (0.02 s).
   - As first written, the case also read `GET /api/served` and got `403
     {"actor":null,"refused":"not granted"}` (adversary_w56_u1.rs:272). That is how a proving
     front answers a request without a proof. It comes from the console gating, which this diff
     does not change, so it is not a finding. The case was narrowed to the start lines.
7. `adversary_w56_u1_the_front_relays_the_filter_path_refusal` (cli :276). `LiveGrants` read at
   `grants` answers `501 {"refused": R'}`. Through a plain front it answers the same status and
   body bytes, on an empty store and after `g2`. **GREEN now** (0.05 s). The unit relays only
   `Grants`.

No case runs over 0.2 s.

## 3. Suite, run after the cases existed

- `cargo nextest run -p spindle-host --locked --no-fail-fast` exited 0:
  `Summary [6.698s] 348 tests run: 348 passed, 20 skipped`.
- The same with `-E 'not test(adversary_w56_u1)'` exited 0:
  `Summary [3.154s] 345 tests run: 345 passed, 23 skipped`.
- `cargo nextest run -p spindle-cli --locked --no-fail-fast` exited 100:
  `Summary [18.579s] 1023 tests run: 1020 passed, 3 failed, 117 skipped`. The 3 failures are
  `deploy::the_ui_is_served_from_the_binary` and
  `observe_panel::the_panel_is_one_self_contained_page` / `the_panel_may_be_framed`. They fail
  because this worktree has no `ui/dist`. They are not findings.
- The same with `-E 'not test(adversary_w56_u1)'` exited 100:
  `Summary [24.434s] 1019 tests run: 1016 passed, 3 failed, 121 skipped`. These are the same 3
  UI cases.
- `cargo clippy -p spindle-host -p spindle-cli --tests --locked -- -D warnings` exited 0.
  `rustfmt --check --edition 2024` on the four files is clean.

Mutant runs used a `git archive` copy of 45adb45ce plus the host cases, in the scratch directory,
built through the pool on the build node:

- **M1**: host.rs:2543-2545 (the `within` call in `row_of`) removed. Command:
  `cargo nextest run -p spindle-host -E 'test(cross_component_reads) | test(adversary_w56_u1)'`.
  Result: exit 100, `14 tests run: 12 passed, 2 failed`. All 10 `cross_component_reads` cases
  pass. Cases 1 and 2 fail.
- **M2**: host.rs:3723 `std::iter::once(ir.entity(&declared.source)).chain(` changed to
  `std::iter::empty().chain(`, so `within` checks the references only. Command: `-p spindle-host
  -p spindle-ingress -E 'test(cross_component_reads) | test(adversary_w56_u1) |
  test(split_views)'`. Result: exit 100, `15 tests run: 14 passed, 1 failed`. The unit's host
  cases and `split_views::a_view_across_processes_is_unserved_where_reach_is_given` pass. Case 2
  fails.

## 4. Findings (they cover 45adb45ce)

| # | file:line | verdict | origin | finding | what reaches it |
|---|---|---|---|---|---|
| F1 | crates/spindle-host/src/host.rs:2543 | CONFIRMED | introduced | No unit case drives the check in `row_of`. The unit's cases read lists only. With M1, `Host::view` of `Grants` on a split host answers `Ok(None)` on an empty store and the row for `g1`, so it depends on the data again, against D1 "`Host::row_of` ... call the check". All 10 `cross_component_reads` cases stay green under M1 (run). Fix: adopt cases 1 and 2. | `Host::view` / `view_uncounted` are public. The only callers in the tree read `rally.table.MatchState` (main.rs:567, component.rs:669), and no ingress route calls them. So the reach is an embedder or a later route. Severity: note. |
| F2 | crates/spindle-host/src/host.rs:3723 | CONFIRMED | introduced | No unit case drives `within`'s source check. The fixture declares no view whose source another component owns, and the story names that case "inferred ... whether ESS admits such a view is not verified". ESS 0.99.2 admits it. With M2, such a view on a split host is refused as `unsupported: catalogue is not running`, the text the story replaces, and `reads_reaching` passes it, so the surface lists it as served. The unit's host and ingress cases stay green under M2 (run). Fix: adopt case 2, or add `Shelf` to `split-view`. | Any model that declares a view in one component's domain over another component's entity. ESS validates such a model. Severity: note. |
| F3 | crates/spindle-cli/src/component.rs:764 (and front.rs:160) | CONFIRMED | introduced | No unit case starts `grants` trusting a front, or a proving front. A mutant that builds either arm with `Surface::proving_callers` (no reached set) would print no `not served` line and would stay green. Reasoned from the unit's cases, not run. Cases 5 and 6 pin both arms. | Every `run --component` given `--trusted-caller-header`, and every proving `run --front`. Severity: note. |

## 5. Attacked and not broken

- Related field, filter path and parameter filter through a reference: each is refused by name
  on every host read path (unit cases, case 3).
- A source owned by another component, plain and paged: refused on every read path (case 2).
- Paging or `order_by` through a reference, an aggregate read through one, a measure `where:`
  through one, and a two-hop chain: ESS 0.99.2 refuses each model (`ESS-VIEW-009`,
  `ESS-VIEW-003`). The host never sees one. Not raised.
- Refusal before a store is touched: `within` runs before `store_of`, `scan` and `read_from` on
  all three paths. Parameters are checked first (`listing`), so a bad parameter answers `400`
  before the `501`. The ingress parses them before the host anyway (`viewed`), and D1 places the
  check after `listing`. Not raised.
- One process: a served `run` reaches every component. `Host::new`, `Host::supplied` (embed) and
  `Host::reader` hold every component, so `within` passes. `spindle-embed` and `spindle-control`
  keep `Surface::new`, so `reads` applies. The CLI guard case and case 1's both-host read answer
  rows.
- Commands on the front's empty reached set: `foreign` with `Some(∅)` finds the same runner and
  owner as with `None` (supported.rs:358-387). Nothing changes.
- The control plane's `/api/views/<component>/<view>` lists `Grants` for a `grants` instance
  (`Surface::new`, control.rs:236). It relays the ingress's `501` with `R` as it came. That
  matches D1 "answer as before". Not raised.
- Start lines: `grants` prints exactly two lines (unit case). The trusting arm prints the same
  two (case 5), `catalogue` prints none (case 4), and so do both front arms.
- Front relay: `Grants` (unit) and `LiveGrants` (case 7) are relayed byte for byte.
- A proving front's `GET /api/served` answers `403` without a proof. The console gating is
  unchanged by this diff. Not raised.
- A refused read of a view whose source another component owns is counted on no component of
  the split host, because `viewed_by` names the source's owner and that host does not run it. It
  is a counter only and touches no store. Not raised.

## 6. Paths written outside the worktree

All are under `<local path>`:

- `probe/`: `foreign/`, `hop/`, `agg/` (fixture copies validated with ESS) and `extra.yaml`;
- logs: `alone-host.log`, `alone-cli.log`, `alone-cli2.log`, `mutant-m1.log`, `mutant-m2.log`,
  `suite-host.log`, `suite-host-deselected.log`, `suite-cli.log`, `suite-cli-deselected.log`,
  `clippy.log`;
- `wait-for.sh`, `commit-msg.txt`, `U1-r1.md`.

`mutant/` was a `git archive` copy of 45adb45ce. With its `target/` it was 2.3 GB. It was deleted
locally after the M2 run. The build node the build node still keeps its mirror of that path, including
the mutant's `target/`. The node's restricted shell refuses `rm`, so it was not removed there.

## 7. Findings block

```findings
- file: crates/spindle-host/src/host.rs
  line: 2543
  category: mutant
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: no unit case reads a single row on a split host, so removing the check in row_of leaves Host::view data-dependent and every unit case green
- file: crates/spindle-host/src/host.rs
  line: 3723
  category: mutant
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: no unit case declares a view whose source another component owns (ESS 0.99.2 admits one), so dropping the source from within's check is missed by the unit's host and ingress cases
- file: crates/spindle-cli/src/component.rs
  line: 764
  category: mutant
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: the trusting arm of the component's ingress and the proving arm of the front's surface have no case, so building either without the reached set would print no not-served line and stay green
```
