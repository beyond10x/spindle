---
format: aep.planning-md/3
id: review-result:wave57-adversary-U1-r1
kind: review-result
status: active
title: Adversary, round 1, on wave 57 U1
relations:
- reviews: story:component-process-observe
revision: 1
---
unit: wave 57 U1 story:component-process-observe, unit commit fba5d459b (cases at 4bee21a16 on adv/w57-observe)
verdict: CONFIRMED (one red case on the unit commit; one topology mutant the unit's suite misses, caught by an added case)
cases: executed 341→343 (spindle-ingress), 1041→1045 (spindle-cli), red 1
origin: introduced 4 / pre-existing 0 / undecided 0
wrote-outside-worktree: 18 paths, all in the assigned scratch directory (part 6); the mutant copy is deleted
needs-coordinator: the 6 added cases move `test.workspace.tests` in `kpi/baseline/test.json` by 6 if adopted; the CLI mutant run did not start (the pool refused it for disk space, part 3)

## 1. Diff (`git --no-pager diff --stat fba5d459b 4bee21a16`)

```
 .../tests/spindle-cli/adversary_w57_u1.rs          | 267 +++++++++++++++++++++
 crates/spindle-cli/tests/spindle-cli/main.rs       |   1 +
 .../tests/spindle-ingress/adversary_w57_u1.rs      | 244 +++++++++++++++++++
 .../spindle-ingress/tests/spindle-ingress/main.rs  |   1 +
 4 files changed, 513 insertions(+)
```

All four paths are test files. No implementation file was touched.

## 2. Cases added

First runs, cases alone:

- `cargo nextest run -p spindle-cli --locked --no-fail-fast -E 'test(adversary_w57_u1)'` exited
  100: 4 run, 3 passed, 1 failed.
- `cargo nextest run -p spindle-ingress --locked --no-fail-fast -E 'test(adversary_w57_u1)'`
  exited 100 the first time: the cascade case opened `audit` with `Host::component`, which refuses
  a component with an external cause bound and no decider. That was a fault in the case, not a
  finding. The case now opens through `Host::component_deciding`. The rerun exited 0: 2 passed.

1. `adversary_w57_u1_observe_listen_is_not_dropped_beside_an_ingress`
   (`crates/spindle-cli/tests/spindle-cli/adversary_w57_u1.rs:194`). It launches `shelf` of
   `notes`, which is reached in process only, with `--observe --observe-listen
   127.54.57.1:<held port>` and the token. It also gets the setting `ingress`, with the listener
   handed over. Two results pass: an exit 1 before listening that names `--observe-listen`, or a
   listener at that address that answers a scrape without the token `401` once the listening
   line is printed. **RED now** (0.037 s):
   ```
   panicked at crates/spindle-cli/tests/spindle-cli/adversary_w57_u1.rs:244:9:
   the shelf printed its listening line and nothing listens at --observe-listen 127.54.57.1:32825 (Connection refused (os error 111)); its reserved routes are on its ingress at 127.0.0.1:42907 instead:
   {"component":"shelf","listening":"127.0.0.1:43845","peers":{}}
   ```
2. `adversary_w57_u1_observe_listen_requires_component_and_observe` (cli `:51`). Clap refuses
   `--observe-listen` without `--observe` and without `--component`, with
   `MissingRequiredArgument`. It parses with both. **GREEN now** (0.007 s). No unit case covered
   the `requires_all`.
3. `adversary_w57_u1_the_address_is_checked_before_the_token` (cli `:142`). `shelf` with
   `--observe-listen 0.0.0.0:1` and no token fails two checks. It exits 1 naming the address and
   "loopback", not `SPINDLE_SETTING_INGRESS_TOKEN`, and prints no listening line. **GREEN now**
   (0.026 s).
4. `adversary_w57_u1_an_ingress_is_checked_before_the_address_and_the_token` (cli `:164`). `pad`,
   which is networked, has its ingress set, `--observe-listen 0.0.0.0:1` and no token, so it fails
   three checks. It exits 1 naming `--observe-listen` and "reached over the network", not the
   loopback refusal and not the token. **GREEN now** (0.026 s).
5. `adversary_w57_u1_each_rally_process_keeps_exactly_its_bindings`
   (`crates/spindle-ingress/tests/spindle-ingress/adversary_w57_u1.rs:133`). The topology of each
   rally component host is checked as literal sets:
   - table: all five binding nodes, the `invokes` edges {east-moves, west-moves → MovePaddle;
     tick → Tick} and the `carries` edges {BallMoved → east-watches, west-watches};
   - each player: exactly `<own>-moves` and `<own>-watches`, one `invokes` edge, one `carries`
     edge and one domain.

   **GREEN now** (0.028 s). It catches mutant M1 (part 3).
6. `adversary_w57_u1_the_cascade_external_cause_stays_with_its_component` (ingress `:204`).
   - `desk` keeps `audit-taken` by its `carries` edge, and has no `external` node, no `asks` edge
     and no `invokes` edge.
   - `audit` keeps it by its `invokes` edge and holds only `external:relay.audit.Audit/*` nodes.
   - `desk`'s `routes` edges reach only `relay.desk.*`.

   **GREEN now** (0.008 s).

No case runs over 0.04 s.

## 3. Suite, run after the cases existed

- `cargo nextest run -p spindle-ingress --locked --no-fail-fast` exited 0:
  `Summary [6.649s] 343 tests run: 343 passed, 0 skipped`.
- The same with `-E 'not test(adversary_w57_u1)'` exited 0:
  `Summary [6.657s] 341 tests run: 341 passed, 2 skipped`.
- `cargo nextest run -p spindle-cli --locked --no-fail-fast` exited 100:
  `Summary [10.133s] 1045 tests run: 1041 passed, 4 failed, 117 skipped`. The failures:
  - `adversary_w57_u1::adversary_w57_u1_observe_listen_is_not_dropped_beside_an_ingress`, case 1;
  - `deploy::the_ui_is_served_from_the_binary`, `observe_panel::the_panel_is_one_self_contained_page`
    and `observe_panel::the_panel_may_be_framed`. These three fail because the worktree has no
    `ui/dist` (the build warns about it), as in the wave 56 rounds. They are not findings.
- The same with `-E 'not test(adversary_w57_u1)'` exited 100:
  `Summary [10.147s] 1041 tests run: 1038 passed, 3 failed, 121 skipped`. The failures are the
  same 3 UI cases.
- `cargo clippy -p spindle-cli -p spindle-ingress --tests --locked -- -D warnings` exited 0.
  `rustfmt --check --edition 2024` is clean on both new files.

Mutant runs, on a `git archive` copy of fba5d459b plus the four test files in the scratch
directory:

- **M1**, `crates/spindle-ingress/src/observe/topology.rs:230`: the binding filter is replaced by
  `true`, so every binding is kept.
  - Command: `cargo nextest run -p spindle-ingress --locked --no-fail-fast -E
    'test(adversary_w57_u1) | test(topology)'`.
  - Result: exit 100. The unit's `topology::a_split_host_topology_holds_its_own_component` and
    `a_periodic_bindings_invokes_edge_counts_the_ticks_its_timer_fired` **pass**. Case 5 fails:
    ```
    panicked at crates/spindle-ingress/tests/spindle-ingress/adversary_w57_u1.rs:172:9:
    assertion `left == right` failed: rally-player-west keeps its own two bindings, and neither the table's `tick` nor east's: ...
      left: {"binding:east-moves", "binding:east-watches", "binding:tick", "binding:west-moves", "binding:west-watches"}
     right: {"binding:west-moves", "binding:west-watches"}
    ```
  - The unit's case reads `notes`, whose one binding both components keep. The rally CLI case
    compares command nodes only. So no unit case sees a binding node that should be left out.
  - The cascade case failed in that run because it was compiled before the `component_deciding`
    fix. It was not counted.
- **M2**, `crates/spindle-cli/src/component.rs:599-616`: the order of `observed_where` is reversed
  to token, loopback, ingress.
  - The run did not start: `slot: job 86051 waiting: 38.0 GB free ... builds need 40.0 GB`. It
    was cancelled, and the copy (1.2 GB) was deleted.
  - Reading the cases, not run: each unit refusal case fails one check only, so M2 leaves them
    green.
    - `observe_listen_is_refused_beside_an_ingress` has the token and `127.0.0.1:1`.
    - `observe_listen_off_loopback_is_refused` has the token.
    - `observe_listen_needs_the_token_setting` has `127.0.0.1:1`.
  - Cases 3 and 4 each fail more than one check, and under M2 each would name the token first.

## 4. Findings (they cover fba5d459b)

| # | file:line | verdict | origin | finding | what reaches it |
|---|---|---|---|---|---|
| F1 | crates/spindle-cli/src/component.rs:412 | CONFIRMED | introduced | `surfaced` picks the ingress wherever `SPINDLE_SETTING_INGRESS` is set, and `observed_where` (:599) decides by `networked`, from the specification. On a component reached in process only that is also given the setting `ingress`, `--observe-listen` passes every check and is never bound. The reserved routes go to the ingress, and the process says nothing (case 1, red). The CLI help says such a component "has no ingress" and answers on `--observe-listen`. Fix: refuse `--observe-listen` wherever the ingress variable is set (check the variable in `observed_where`), or choose the surface by reach. Severity: warning. | A hand-run `run --component` of an in-process component with `SPINDLE_SETTING_INGRESS` set, which `run` has accepted since before this unit. Also a placement whose own `settings` carry `ingress` (control.rs:675-684 passes `plan.entry.settings` through), but `deploy` passes no `--observe-listen` (D5). |
| F2 | crates/spindle-ingress/src/observe/topology.rs:230 | CONFIRMED | introduced | No unit case has a component that should leave out a binding. With mutant M1 every split topology holds every binding node, and the unit's cases stay green (run). Fix: adopt case 5. Severity: note. | Every split rally process under `--observe`: a player would show the other player's bindings and the table's `tick`. |
| F3 | crates/spindle-cli/src/component.rs:599 | CONFIRMED | introduced | The Outcome fixes the order of the four start checks, and each unit case fails one check only, so reversing them leaves the suite green. Reasoned from the cases' setups; the mutant run was refused by the pool for disk space. Fix: adopt cases 3 and 4. Severity: note. | An operator who gets two things wrong at once, for example an off-loopback address and no token, is told about the later one first. |
| F4 | crates/spindle-cli/src/component.rs:904 | CONFIRMED | introduced | `--observe-listen 127.0.0.1:0` is accepted and binds a port the system chose. No line names it: the listening line holds only the link listener. So the scrape address cannot be learned. Reasoned from the code, not run. Fix: refuse port 0, or add the observe address to the listening line. Severity: note. | `run --component shelf --observe --observe-listen 127.0.0.1:0`, a value the help and docs do not exclude. |

## 5. Attacked and not broken

- The listener's guard: `401` without the token and `403` for a foreign `Host` (unit cases).
  `guarded` refuses an address off loopback (listener.rs:509-517), which a second layer would
  catch even if `observed_where` did not.
- It routes no operation: `Surface::routed` builds routes only from `components` (surface.rs:1762),
  and with `&[]` it builds none. The console is off by default (`console: false`, :1791), and no
  binding is given. `/api/model`, `ShelveNote` and `WriteNote` answer `404` (unit case).
- The proxy-secret arm: the ingress surface is the same `proving_callers` surface as before, and
  every reserved route but the probes needs the secret (listener.rs:1186-1195; unit case).
- The start checks:
  - `requires_all` holds (case 2).
  - The order holds on fba5d459b (cases 3 and 4).
  - `--observe-listen` beside a networked component is refused (unit case).
- One recorder, counted once:
  - `decisions.rs:167` is the only place an external answer is recorded.
  - The decider gets a clone of the surface's `Recorder`, and clones share it.
  - Both unit external cases match the exact sample `... 1`, so a double count would fail them.
- Metrics: `spindle_commands_total` comes from the placed components' counters, and the unit's
  notes and rally cases pin it per process and summed. The families route is the same static list
  on every observing surface.
- Topology leaks across split-view, notes, rally and the cascade:
  - each edge kind is filtered on both ends (`emits`, `carries`, `invokes`, `routes`), or belongs
    to a node of a kept domain (`asks`, `contains`);
  - cases 5 and 6, and the unit's notes case.
- Admission timing: `component`, `component_deciding` and `component_supplied` all open through
  `open_component`, so `run --component` and `play --component` both time it. On a refusal
  nothing is timed.
- A one-process `run` and `deploy` answer as before:
  - with every component placed, `run_elsewhere` is empty, and `routes.retain` keeps every route,
    because each command and view node exists;
  - the `tasks.json` topology cases pass in the suite;
  - `deploy` passes no new flag, and `play` passes `observe: None`.
- Documents: the CLI reference, `website/docs/concepts/observe.md`, `docs/design/observe.md`,
  `CHANGELOG.md`, `README.md`, `website/docs/examples/rally.md` and `AGENTS.md` match the code,
  apart from the "has no ingress" premise in F1.

## 6. Paths written outside the worktree

All are under `<local path>`:

- logs: `u1-alone-ingress.log`, `u1-alone-ingress-2.log`, `u1-alone-cli.log`,
  `u1-mutant-ingress.log`, `u1-mutant-cli.log`, `u1-suite-ingress.log`,
  `u1-suite-ingress-deselected.log`, `u1-suite-cli.log`, `u1-suite-cli-deselected.log`,
  `u1-clippy.log`;
- markers: `u1-alone.done`, `u1-suite.done`, `u1-mutant.done` (touched by hand to release the
  wait loops after the CLI mutant job was cancelled);
- scripts and messages: `u1-alone.sh`, `u1-mutant.sh`, `u1-suite.sh`, `u1-commit-msg.txt`;
- this report, `U1-r1.md`;
- `mutant-u1/`: a `git archive` copy of fba5d459b, 1.2 GB with its `target/`, deleted locally.
  The build node may keep a mirror of that path, as in wave 56.

## 7. Findings block

```findings
[
  {"file": "crates/spindle-cli/src/component.rs", "line": 412, "category": "acceptance", "severity": "warning", "verdict": "CONFIRMED", "origin": "introduced", "message": "an in-process component given the setting ingress drops --observe-listen without a word and answers the reserved routes on the ingress instead, because the surface is chosen by the variable and the checks by reach"},
  {"file": "crates/spindle-ingress/src/observe/topology.rs", "line": 230, "category": "mutant", "severity": "note", "verdict": "CONFIRMED", "origin": "introduced", "message": "no unit case has a component that must leave out a binding, so keeping every binding node leaves the unit's suite green"},
  {"file": "crates/spindle-cli/src/component.rs", "line": 599, "category": "mutant", "severity": "note", "verdict": "CONFIRMED", "origin": "introduced", "message": "each unit refusal case fails one start check only, so the Outcome's order of the four checks is untested"},
  {"file": "crates/spindle-cli/src/component.rs", "line": 904, "category": "judgement", "severity": "note", "verdict": "CONFIRMED", "origin": "introduced", "message": "--observe-listen with port 0 binds a port no line reports, so the scrape address cannot be learned"}
]
```
