---
format: aep.planning-md/3
id: story:test-step-headroom
kind: story
status: implemented
title: The Gate's workspace test step keeps 30 s of headroom under its 120 s budget
relations:
- serves: vision:spindle
- decomposes: epic:kpi-ratchet
scope:
- confidence: cited
  path: AGENTS.md
- confidence: cited
  path: CHANGELOG.md
- confidence: cited
  path: crates/spindle-capability/src/environment.rs
- confidence: cited
  path: crates/spindle-capability/src/lib.rs
- confidence: cited
  path: crates/spindle-capability/tests/spindle-capability/environment.rs
- confidence: cited
  path: crates/spindle-capability/tests/spindle-capability/main.rs
- confidence: cited
  path: crates/spindle-channel/tests/spindle-channel/adversary.rs
- confidence: cited
  path: crates/spindle-cli/src/calls.rs
- confidence: cited
  path: crates/spindle-cli/src/cloudspec.rs
- confidence: cited
  path: crates/spindle-cli/src/component.rs
- confidence: cited
  path: crates/spindle-cli/src/egress.rs
- confidence: cited
  path: crates/spindle-cli/src/main.rs
- confidence: cited
  path: crates/spindle-cli/src/token.rs
- confidence: cited
  path: crates/spindle-cli/tests/spindle-cli/adversary_w31_u4.rs
- confidence: cited
  path: crates/spindle-cli/tests/spindle-cli/adversary_w31_u7.rs
- confidence: cited
  path: crates/spindle-cli/tests/spindle-cli/adversary_w48_u1.rs
- confidence: cited
  path: crates/spindle-cli/tests/spindle-cli/caller_token.rs
- confidence: cited
  path: crates/spindle-cli/tests/spindle-cli/conform.rs
- confidence: cited
  path: crates/spindle-cli/tests/spindle-cli/egress.rs
- confidence: cited
  path: crates/spindle-cli/tests/spindle-cli/main.rs
- confidence: cited
  path: crates/spindle-cli/tests/spindle-cli/run_component.rs
- confidence: cited
  path: crates/spindle-conformance/tests/spindle-conformance/adversary_conform.rs
- confidence: cited
  path: crates/spindle-conformance/tests/spindle-conformance/adversary_w17_conformance.rs
- confidence: cited
  path: crates/spindle-conformance/tests/spindle-conformance/explore.rs
- confidence: cited
  path: crates/spindle-conformance/tests/spindle-conformance/fixture.rs
- confidence: cited
  path: crates/spindle-conformance/tests/spindle-conformance/gate.rs
- confidence: cited
  path: crates/spindle-conformance/tests/spindle-conformance/main.rs
- confidence: cited
  path: crates/spindle-conformance/tests/support/once.rs
- confidence: cited
  path: crates/spindle-conformance/tests/support/suite.rs
- confidence: cited
  path: crates/spindle-host/src/host.rs
- confidence: cited
  path: crates/spindle-host/src/host/component.rs
- confidence: cited
  path: crates/spindle-host/src/lib.rs
- confidence: cited
  path: crates/spindle-host/tests/spindle-host/adversary_links.rs
- confidence: cited
  path: crates/spindle-ingress/src/listener.rs
- confidence: cited
  path: crates/spindle-ingress/src/surface.rs
- confidence: cited
  path: crates/spindle-ingress/tests/spindle-ingress/adversary_w31_u3.rs
- confidence: cited
  path: crates/spindle-ingress/tests/spindle-ingress/adversary_w33_u1.rs
- confidence: cited
  path: crates/spindle-ingress/tests/spindle-ingress/grants.rs
- confidence: cited
  path: crates/spindle-ingress/tests/spindle-ingress/limits.rs
- confidence: cited
  path: crates/spindle-kernel/tests/spindle-kernel/main.rs
- confidence: cited
  path: crates/spindle-kernel/tests/spindle-kernel/placement.rs
- confidence: cited
  path: crates/spindle-kernel/tests/spindle-kernel/resting_rows.rs
- confidence: cited
  path: crates/spindle-kpi/tests/samples/kpi-33363af34/ess-kpi-test.json
- confidence: cited
  path: crates/spindle-kpi/tests/samples/kpi-33363af34/kpi-baseline-test.json
- confidence: cited
  path: crates/spindle-kpi/tests/spindle-kpi/check.rs
- confidence: cited
  path: crates/spindle-qemu/src/bin/probe.rs
- confidence: cited
  path: crates/spindle-qemu/tests/spindle-qemu/adversary_w40_u3.rs
- confidence: cited
  path: crates/spindle-qemu/tests/spindle-qemu/adversary_w43_u2.rs
- confidence: cited
  path: crates/spindle-qemu/tests/spindle-qemu/main.rs
- confidence: cited
  path: crates/spindle-qemu/tests/spindle-qemu/off_linux.rs
- confidence: cited
  path: ess/kpi/test.json
- confidence: cited
  path: kpi/baseline/test.json
- confidence: cited
  path: scripts/kpi-catalogue.adversary-test.sh
- confidence: cited
  path: website/docs/concepts/capabilities.md
- confidence: cited
  path: website/docs/concepts/environment-and-admission.md
revision: 8
transitions:
- {from: "draft", to: "proposed", at: "2026-11-30T16:58:55Z", actor: "human:operator", revision: 4, decided_on: {"recorded":{"review_outcome":9}}}
- {from: "proposed", to: "active", at: "2026-11-30T16:58:55Z", actor: "human:operator", revision: 5, decided_on: {"recorded":{"review_outcome":9}}}
- {from: "active", to: "implemented", at: "2026-12-01T09:10:59Z", actor: "human:operator", revision: 8, decided_on: {"recorded":{"test_result":2,"review_outcome":10}}}
---
# The Gate's workspace test step keeps 30 s of headroom under its 120 s budget

## Outcome

The Gate's workspace test step (`test.workspace.step_ms`, `cargo nextest run --workspace --locked`
under `scripts/within.sh 120`) ends within 90 s on every CI runner, slow ones included. The 120 s
step budget and the 60 s per-test kill stay as they are. The step gets cheaper in two ways, and
neither adds threads, shards or time:

- 15 of the 16 tests that sit through a fixed product bound of 5 to 12.5 s run that bound short,
  at most 1 s. The bound is set through a parameter of the type that owns it, or through a field
  of a document the process already reads. No `run` flag is added. A fast case holds each product
  default.
- Spindle's own specification (`ess/`) is compiled and its conformance suite synthesised once per
  test run, not once per test. The 33 tests of the conformance group read a shared fixture,
  built under an exclusive file lock.

Relations: `decomposes epic:kpi-ratchet`, `serves vision:spindle`. This is a budget defect of that
epic, as `story:kpi-sampled-band-holds-runner-spread` was. Every line reference is read at
33363af34.

## Why

What this story serves:

- The epic's outcome: "Test figures: test count and skipped count (no test is lost), the test
  step's time, the slowest test" (`.engineering/planning/epic/kpi-ratchet.md:41-42`).
- The workspace rule "Tests stay fast". A step near its budget is held by the KPI band and by the
  120 s bound.
- The order the operator gave after pull request 146: "a gate that fails on runner spread is a
  defect" (`.engineering/planning/story/kpi-sampled-band-holds-runner-spread.md:131`).

On 33363af34 (pull request 149, run 46452698723, attempt 1) the step measured 100.2 s. Its band
edge is 106.8 s and its budget 120 s, so the next slow runner fails the Gate. On 2026-11-30 the
step also measured 75.1, 100.6, 95.7, 99.2, 74.3 and 99.8 s on the six Gate attempts of run
46411284396 (one commit, 2756 tests). On the local build node it measured 66-71 s. The step grows
with every test added.

### 1. Where the time goes

Source: each attempt's Gate log (`gh api repos/<owner>/spindle/actions/jobs/<id>/logs`; job ids
141822559225, 141833188699, 141838470595, 141844418591, 141849844304, 141854080154 and
141967199291), with nextest's `PASS [ x s]` line per test and its log timestamp.

- The step follows the summed test time. The sum of test durations per attempt is 580.2 and
  574.6 s on the two fast attempts, and 750.0 to 789.3 s on the five slow ones. The step is 7.7 to
  7.9 times smaller in every attempt, so the profile's 8 threads (`.config/nextest.toml:2`) are
  always occupied, and the step is the summed test time divided by 8.
- The runner is a standard `ubuntu-24.04` runner. The log does not print its core count. GitHub
  documents 4 vCPU for this runner on a public repository (inferred, not read from the log).
- The tests fall into two kinds, from the ratio of each test's time on the slow attempts 2, 4 and
  6 to its time on the fast attempts 1 and 5:

| kind | tests | fast (s) | slow (s) |
|---|---|---|---|
| waits on a fixed bound, ratio under 1.15 | 145 | 315.3 | 313.6 |
| CPU-bound, ratio 1.4 or more | 54 | 115.0 | 219.4 |
| between the two | 14 | 24.6 | 32.7 |
| under 0.5 s | 2543 | 122.5 | 217.4 |

- The tests that wait take 315 s of thread time on every runner, more than half of a fast run.
  All of the runner spread is in CPU work: the same test runs 1.5 to 3.8 times slower on a slow
  runner.
- While only waiting tests run, the CPU idles. In attempts 1 and 5, for 16.7 and 16.9 s of the
  step all 8 threads hold a waiting test; in the slow attempts 2 and 6, for 11.9 and 14.5 s. These
  spans fall in three places:
  - `spindle-cli` `adversary_w31_u4`, `adversary_w31_u7`, `adversary_w48_u1` and
    `adversary_console`, 8 to 16 s into the step;
  - `spindle-ingress` `adversary_w33_u1`, `adversary_w31_u3`, `grants` and `limits`, 45 to 55 s
    into the step;
  - the `spindle-qemu` probe cases, which end the step.

### 2. The 16 tests that wait 5 s or more

Each one waits for a product bound in real time. Its time is the same on fast and slow runners
(attempt 1 / attempt 2):

| test | s | bound it waits for |
|---|---|---|
| `spindle-cli` `adversary_w48_u1::a_call_slower_than_a_peers_settle_fails_only_that_request` | 12.5 / 12.6 | `SETTLE_WITHIN` 10 s, `crates/spindle-host/src/host/component.rs:63` |
| `spindle-cli` `adversary_w31_u7::the_pause_between_two_posts_of_one_event_is_at_most_five_seconds` | 11.5 / 11.5 | `BACKOFF_CAP` 5 s, `crates/spindle-cli/src/egress.rs:65` |
| `spindle-cli` `adversary_console::adversary_a_reset_whose_body_never_arrives_is_408_and_empties_nothing` | 10.3 / 10.1 | `BODY_READ` 10 s, `crates/spindle-ingress/src/listener.rs:45`; not cut (D2) |
| `spindle-ingress` `grants::the_transport_limits_stay_before_the_grant_check` | 10.4 / 10.4 | `BODY_READ` |
| `spindle-ingress` `adversary_w33_u1::a_client_still_sending_its_body_after_the_408_does_not_hold_the_cap` | 10.1 / 10.1 | `BODY_READ` |
| `spindle-ingress` `adversary_w33_u1::at_a_head_read_time_over_ten_seconds_a_paused_body_is_refused_at_ten_seconds` | 10.0 / 10.0 | `BODY_READ` |
| `spindle-ingress` `adversary_w31_u3::a_stalled_handshake_is_closed_at_the_header_read_bound` | 10.0 / 10.0 | `Limits::DEFAULT.head_read` 10 s, `crates/spindle-ingress/src/surface.rs:1233` |
| `spindle-host` `adversary_links::the_settle_bound_names_the_one_peer_that_did_not_settle` | 10.1 / 10.2 | `SETTLE_WITHIN` |
| `spindle-cli` `adversary_w31_u4::a_key_set_too_large_too_slow_or_without_a_usable_key_stops_the_run` | 10.0 / 10.1 | `FETCH` 10 s, `crates/spindle-cli/src/token.rs:59` |
| `spindle-ingress` `grants::an_ungranted_proven_caller_sending_a_malformed_command_request_is_refused_403` | 7.2 / 6.6 | `BODY_READ` (inferred) |
| `spindle-cli` `egress::an_event_committed_while_the_webhook_is_down_is_posted_when_it_returns` | 6.5 / 6.7 | `BACKOFF_CAP` (inferred) |
| `spindle-channel` `adversary::a_tcp_send_to_a_peer_that_stopped_reading_returns` | 5.3 / 5.4 | `DEFAULT_WRITE_TIMEOUT` 5 s, `crates/spindle-channel/src/tcp.rs:26` |
| `spindle-host` `adversary_links::a_busy_player_settles_the_tables_envelope_only_after_what_it_led_to_settles` | 5.1 / 5.2 | `WRITE_WITHIN` 5 s, `component.rs:59` (inferred) |
| `spindle-cli` `adversary_w31_u4::a_key_set_that_empties_breaks_and_refills_revokes_and_restores_its_keys` | 5.1 / 5.1 | the key set's refresh (inferred) |
| `spindle-qemu` `adversary_w40_u3::a_serving_probe_does_not_report_success_for_a_reply_never_acknowledged` | 5.0 / 5.0 | `LINGER` 5 s, `crates/spindle-qemu/src/bin/probe.rs:14` |
| `spindle-qemu` `adversary_w43_u2::a_calling_probe_ends_ok_naming_an_end_of_stream_never_acknowledged` | 5.0 / 5.0 | `LINGER` |

Together the 16 tests take 134.4 s of thread time on every runner.

### 3. The conformance group compiles `ess/` once per test

The group is 33 tests: `spindle-cli` `conform::`, and `spindle-conformance` `explore::`, `gate::`,
`adversary_w17_conformance::` and `adversary_conform::`. Their summed time is 59.1 s on attempt 1
and 111.0 s on attempt 2. Each test loads and compiles `ess/` and synthesises its suite again:

- `spindle-cli` `conform.rs`: each `gate` call (`:478`) runs `b10x-spindle conform` on `ess/`,
  which synthesises and runs the whole suite. `the_suite_counts_are_held` (`:565`) makes four such
  calls and `the_executed_set_is_held` (`:766`) makes three.
- `spindle-conformance` `explore.rs:58-68`: the IR sits in a `OnceLock`. Under nextest each test
  runs in its own process, so the IR is compiled once per test. This is the case the parent rules
  name.
- `gate.rs:90-95` and `:146-155`: `load` and `synthesize` in every test.
- `adversary_w17_conformance.rs:43-50`: `ess conform synthesize` as a child process.

### 4. What each mechanism buys

The estimate is a replay of each attempt's own log (scratch tool, not committed). Each test that
does not wait gets the CPU work its observed run implies on 4 cores, shared equally among the
tests running at once. The run is then replayed in its observed start order on 8 threads. Replayed
unchanged, it matches the observed step within 1 s on all seven attempts.

| change | fast attempts 1, 5 | slow attempts 2, 3, 4, 6 and run 46452698723 |
|---|---|---|
| none (replay) | 75.4, 74.7 | 100.8, 95.9, 99.5, 99.9, 100.5 |
| the 16 waits cut to 1 s | 63.7, 62.5 | 91.2, 86.5, 89.5, 89.5, 91.1 |
| the 15 waits of D2 cut to 1 s, the conformance group's work halved | 60.1, 59.2 | 83.3, 79.5, 83.1, 83.1, 83.3 |
| the 16 waits cut, the work cut to a third | 57.9, 56.7 | 80.0, 76.9, 80.2, 80.3, 80.3 |
| every wait of 2 s or more (49 tests) cut, the work cut to a third | 53.9 | 73.2 to 77.5 |
| 16 threads, no test changed (D1 C) | 54.7, 53.4 | 77.4 to 84.7 |

On 2 cores instead of 4, each row is 2 to 3 s higher. Cutting the waits alone leaves the slow
runners at 86 to 91 s, which is not 30 s of headroom. The conformance group carries the rest.
Leaving the console case at 10 s costs 0.3 to 0.7 s per attempt.

## Decisions

- D1 (default A): the mechanism.
  - A (default): cut the waits (Why § 2) and build the conformance product once (Why § 3). Both
    make tests cheaper, the form the parent rules accept. Together they replay at 79.5 to 83.3 s
    on the slow attempts and 59 to 60 s on the fast ones (Why § 4).
  - B: only the waits. This replays at 86 to 91 s on the slow runners, which leaves no headroom.
  - C: raise `test-threads` from 8 to 16. This replays at 77 to 85 s but makes no test cheaper.
    It also puts more contention on tests that assert their own time, which already stretch on
    slow runners (`metrics_read::a_metrics_read_and_a_command_sent_during_it_answer_within_the_budget`
    goes from 5.2 to 19.4 s, `resting_rows::…answers_in_under_20_ms` from 6.3 to 9.7 s). And it
    changes the gate's width on the shared local pool (`AGENTS.md:116-117`). Not taken. If anyone
    wants it, whether a thread count counts as a "shard" under the parent rule is the operator's
    ruling.
  - D: a larger runner. It costs money, so it is the operator's call, not a default.
- D2 (default A): how a test runs a bound short.
  - A (default): each bound becomes a value of the type that owns it, and the product default
    stays the named constant. In-process tests set the value directly. A child process takes the
    value from a document or setting it already reads, never from a new `run` flag, so
    `crates/spindle-cli/src/cli.rs` and `REFUSED_WITH_COMPONENT` stay untouched. One fast case
    per bound holds the default. Bound by bound:
    - `Limits` gains `body_read`, default `BODY_READ` 10 s. It is library only: the in-process
      ingress tests set it.
    - The console case is the one test that would need a new served-run flag for the body read.
      It stays at 10 s (Why § 4: 0.3 to 0.7 s).
    - The host's settle bound and write bound become values of the host's link settings, with
      defaults `SETTLE_WITHIN` and `WRITE_WITHIN`. A component process reads the settle bound
      from the setting `settle_within` (`SPINDLE_SETTING_SETTLE_WITHIN`) into `Linking`, the way
      `component.rs:522-528` reads the setting `ingress`. The environment document's settings
      carry it, and no flag is added. Whether a setting has to be declared in `ess/` first is
      inferred.
    - `BACKOFF_CAP` becomes the field `backoff_cap_ms` of an `[http.<name>]` call, beside its
      `timeout_ms` (`crates/spindle-capability/src/environment.rs:147-162`), default 5000.
    - `FETCH` becomes `fetch_seconds` of the caller-token mapping, beside its `refresh_seconds`
      (`crates/spindle-cli/src/token.rs:78-84`), default 10.
    - The probe's `LINGER` becomes a `--linger` argument of `spindle-qemu-probe` `serve` and
      `call` (`probe.rs:61-75`). The probe is a test and guest binary.
    - The channel case uses the existing `TcpChannel::with_write_timeout` (`tcp.rs:60-61`).
    - The end-to-end path the adversary cases test is kept.
  - B: a new `run` flag per bound. Each would add a line to `cli.rs` beside `request_timeout`
    (`:754`) and to the `--component` conflicts list (`:1300-1329`), and a row to
    `REFUSED_WITH_COMPONENT` (`crates/spindle-cli/tests/spindle-cli/run_component.rs:1017-1018`).
    That is the collision surface this default avoids.
  - C: one hidden environment variable per binary, read only to shorten bounds. That is a
    test-only path in the product, and a release would read it too.
  - D: move each child-process case into an in-process case. That drops the end-to-end path the
    adversary found its defects on.
- D3 (default A): the conformance group's shared fixture.
  - A (default): one fixture per test run under `target/`, keyed by the digest of `ess/`'s files
    and the `ess` pin. It holds the loaded specification, the synthesised suite and the suite `ess
    conform synthesize` writes. The build runs under one exclusive file lock:
    - The first test process takes `flock` on a lock file under `target/`, builds into a temporary
      directory beside the published one, and publishes it with one atomic `rename`.
    - Every other process blocks on the same lock, then finds the published copy under the
      current key and reads it.
    - A published copy whose key does not match the current digest is rebuilt under the same lock.
    - `conform.rs` passes the cached suite with `--suite`, as `task check:conformance` does
      (`Taskfile.yml:152-157`). A test that needs a failing or skipping copy of `ess/` still writes
      its own; those copies are not cached.
    - `.config/nextest.toml` stays unchanged: the lock needs no setup script.
  - B: a nextest setup script that builds the fixture before the tests. It changes
    `.config/nextest.toml`, and a run of one test with `cargo test` would not get the fixture.
  - C: a committed generated suite with a digest check. That adds a committed artifact that every
    change to `ess/` regenerates.
- D4 (default A): the measured commit and the KPI.
  - A (default): the 20 Gate attempts are made on the wave 54 integration commit: the pull
    request head after every wave-54 unit is merged, including the new process cases of
    `committed-events-survive-restart`. Wave 53 seeded from its own pull request's attempts the
    same way. The 90 s ceiling holds on that commit.
    - `test.workspace.step_ms` is seeded from those 20 attempts with `task kpi:seed
      FIGURE=test.workspace.step_ms RUNS=<file>` (`Taskfile.yml:588-593`). Its rule is
      `ceil(150 * max(max - median, median - min) / median)`, merged into `main` with wave 53.
    - A better median needs no decision: `authorized_by` is needed only for a wider band.
    - `test.workspace.slowest_ms` is not re-seeded. Its slowest test, `metrics_read`, is
      CPU-bound and this story does not touch it.
    - With this commit no `depends_on` edge is needed.
  - B: leave the baseline. The current band (40 %, lower edge 45.8 s) would still pass, but the
    ratchet would not hold the gain.
- D5 (default A): merge order. This story merges first, and `committed-events-survive-restart`
  and `front-ingress` rebase onto it. The shared hunks are listed under Scope.

## Acceptance

Each test ends within 60 s and the crate's test step stays within 120 s. Every case is filesystem
or loopback only, with no network request and no model call. New cases go into the existing
`tests/<crate>/main.rs` binary of their crate.

- Each bound shortened under D2 has a case that holds its product default:
  - `spindle-ingress` `limits::the_default_body_read_is_ten_seconds`: `Limits::DEFAULT.body_read
    == BODY_READ == 10 s`;
  - `spindle-host` `adversary_links::the_default_settle_and_write_bounds_are_ten_and_five_seconds`;
  - `spindle-cli` `run_component::a_component_reads_its_settle_bound_from_the_setting`: the
    setting `settle_within` of 1 s fails a slow call in under 3 s, and without the setting the
    bound is 10 s;
  - `spindle-capability` `environment::an_http_call_backs_off_at_most_five_seconds_by_default`:
    `backoff_cap_ms` defaults to 5000, and a value outside its range is refused, naming it;
  - `spindle-cli` `caller_token::the_key_fetch_bound_defaults_to_ten_seconds`: `fetch_seconds`
    defaults to 10, and a value outside its range is refused, naming it;
  - `spindle-qemu` `off_linux::the_probe_lingers_five_seconds_by_default`.
  Each fails before the change, because the value it reads does not exist yet. Each runs under
  3 s.
- The 15 tests of Why § 2 other than the console case run their bound at 1 s or less, and keep
  their assertions on the mechanism (refused 408, peer named, cap reached, probe ends OK). On each
  attempt of "the step on the integration commit" (below), nextest's `PASS` line for each of the
  15 reads under 2.5 s.
- `spindle-conformance` `fixture::the_suite_fixture_is_built_once_under_concurrency`:
  - It starts 8 child processes of the test binary at once, each calling the fixture's entry
    point and so each opening the lock file as its own file description. A counter file the
    builder appends to holds exactly one line. All 8 return byte-equal suites.
  - Run again with one byte changed in a copy of `ess/`, the counter gains exactly one line, and
    the published copy carries the new key.
  - The published suite equals the bytes `ess conform synthesize` writes for `ess/`, which
    `adversary_w17_conformance::the_library_suite_is_the_suite_ess_writes` keeps checking.
  - Before the change the case fails, because the fixture does not exist.
- `grep -n "OnceLock" crates/spindle-conformance/tests/spindle-conformance/explore.rs` prints
  nothing. The 33 tests of the conformance group read the fixture. On each attempt of "the step on
  the integration commit", their summed time is at most 30 s on the fastest attempt and at most
  56 s on the slowest: half of the 59.1 s and 111.0 s of Why § 3.
- The step on the integration commit: on 20 Gate attempts of the wave 54 integration commit (D4),
  every `within: X s of 120 s` line of the test step reads at most 90 s. The report lists the 20
  times beside the seven of Why, with each attempt's summed test time.
- The report names every test over 5 s in those 20 attempts with its time (parent rule), and the
  ten slowest tests the step prints.
- `task kpi:seed FIGURE=test.workspace.step_ms RUNS=<file of the 20 attempts>` writes a spread of
  20 runs and a median under 76299 into `kpi/baseline/test.json`. The report quotes the
  percent it writes into `ess/kpi/test.json` and the line of its output that prints that percent.
  `task check:kpi` passes on the pull request.
- `git diff` against the base shows no change to `.config/nextest.toml` (`test-threads = 8`,
  `slow-timeout` 30 s × 2), to the `within.sh 120` of `Taskfile.yml:141`, to
  `crates/spindle-cli/src/cli.rs`, or to `REFUSED_WITH_COMPONENT`.
- `task check` passes locally. Its test step ends within 120 s and no test runs over 60 s. Each
  added test is timed, and any test over 5 s is named with its time.

## Scope

Each line is **cited** (read at 33363af34) or **inferred**.

- **Bounds (D2), product code:**
  - `crates/spindle-ingress/src/listener.rs:41-45` (`BODY_READ`) and `:1224-1255` (the body read
    takes `limits().body_read`). Cited.
  - `crates/spindle-ingress/src/surface.rs:1202-1235` (`Limits`, `DEFAULT`), with the new field
    `body_read`. Cited.
  - `crates/spindle-host/src/host/component.rs:59-63` (`WRITE_WITHIN`, `SETTLE_WITHIN`) and
    `:909-922` (their use). Cited. Where the host takes its link settings is inferred.
  - `crates/spindle-cli/src/component.rs:34-43` (`Linking`, a `settle_within` beside
    `link_within`) and `:522-528` (the setting variable, as for `ingress`). Cited.
  - `crates/spindle-cli/src/main.rs:289-300` (`run`) and `:412-418` (`play`), the two `Linking`
    literals, each gaining `settle_within` beside `link_within`. Cited.
  - `crates/spindle-cli/tests/spindle-cli/run_component.rs`: the new case
    `a_component_reads_its_settle_bound_from_the_setting`, appended after the last case. Cited.
  - `crates/spindle-capability/src/environment.rs:147-162` (`HttpCall`, `backoff_cap_ms` beside
    `timeout_ms`) and its range check near `:213-220`. Cited.
  - `crates/spindle-cli/src/egress.rs:65` (`BACKOFF_CAP`) and `:598`. Cited.
  - `crates/spindle-cli/src/token.rs:59` (`FETCH`), `:78-84` (the mapping's fields, `fetch_seconds`
    beside `refresh_seconds`), `:279-281` (its range check) and `:532-533`. Cited.
  - `crates/spindle-qemu/src/bin/probe.rs:14` (`LINGER`), `:61-75` (the subcommands) and
    `:113-124`. Cited.
  - If the environment document's `[http.<name>]` and settings are specified in `ess/`
    (`spindle.environment`), that domain and its generated schemas change too. Inferred.
- **The 15 tests cut (Why § 2), cited:**
  - `crates/spindle-cli/tests/spindle-cli/adversary_w48_u1.rs:438`, `adversary_w31_u7.rs:377`,
    `adversary_w31_u4.rs:748`, `:899`, `egress.rs:412`;
  - `crates/spindle-ingress/tests/spindle-ingress/grants.rs:385`, `:416`,
    `adversary_w33_u1.rs:763`, `:1307`, `adversary_w31_u3.rs:450`;
  - `crates/spindle-host/tests/spindle-host/adversary_links.rs:414`, `:506`;
  - `crates/spindle-channel/tests/spindle-channel/adversary.rs:386`;
  - `crates/spindle-qemu/tests/spindle-qemu/adversary_w40_u3.rs:144`, `adversary_w43_u2.rs:318`.
  - Not cut: `crates/spindle-cli/tests/spindle-cli/adversary_console.rs:248`.
- **Conformance fixture (D3):**
  - `crates/spindle-conformance/tests/spindle-conformance/explore.rs:58-68`, `gate.rs:90-95` and
    `:146-155`, `adversary_w17_conformance.rs:43-50`, and `adversary_conform.rs:95`. Cited.
  - `crates/spindle-cli/tests/spindle-cli/conform.rs:68-81` (`run_spec`), `:478-495` (`gate`),
    `:558-562` (`report_of`), and the tests at `:223`, `:264`, `:328`, `:565`, `:652`, `:683`,
    `:712`, `:733` and `:766`. Cited.
  - A new module `fixture.rs` in `crates/spindle-conformance/tests/spindle-conformance/`, or a
    test-support function in `spindle-conformance` that `spindle-cli`'s tests also call. Inferred.
- **New cases:** the six default cases of Acceptance, in existing modules of each crate's
  `tests/<crate>/main.rs`. Inferred.
- **KPI (D4):** `kpi/baseline/test.json:12-24` and `ess/kpi/test.json:24-33`. Cited.
- **Documents:**
  - `AGENTS.md:38`: the ingress row's "10 s" bounds, with the body read now a field of `Limits`.
    Cited.
  - `website/docs/` pages that state the `[http.<name>]` call's fields, the caller-token mapping's
    fields and the settings a component reads, for `backoff_cap_ms`, `fetch_seconds` and
    `settle_within`. Inferred. `website/docs/reference/cli.md` is not changed, since no flag is
    added.
  - `CHANGELOG.md` `[Unreleased]` (`:7`). Cited.
- **Read only:** `.config/nextest.toml:1-3`, `Taskfile.yml:130-144`, `scripts/within.sh`,
  `crates/spindle-cli/src/cli.rs` (`:754`, `:1300-1329`) and
  `crates/spindle-cli/tests/spindle-cli/run_component.rs:1017-1018`. Cited.
- **Other wave-54 stories it could collide with (D5: this story merges first):**
  - `committed-events-survive-restart`: the same `crates/spindle-host/src/host/component.rs`. It
    changes a component's start (the replay); this story changes `:59-63` and `:909-922`. Its new
    process cases are part of the integration commit measured under D4. Cited from its Scope.
    It also adds `state` to `Linking` (`crates/spindle-cli/src/component.rs:34-43`) and to the
    `main.rs` literals (`:289-300`, `:412-418`) beside this story's `settle_within`, and edits
    `run_component.rs` `:1013-1122`: adjacent lines, resolved by its rebase onto this story.
  - `front-ingress`: the same `listener.rs` and `surface.rs`. This story takes only the `Limits`
    field and the body read at `listener.rs:1224-1255`; `front-ingress` routes to a forwarder.
    Neither touches the other's `spindle-cli` files: this story does not touch `serve.rs` or
    `cli.rs`. Cited from its Scope.
  - `kpi-take-refuses-an-empty-measurement`: its Scope is `crates/spindle-kpi/src/rules.rs`,
    `baseline.rs`, `lib.rs` and `main.rs`, its tests, and the descriptions of `check:kpi` and
    `kpi:take` (`Taskfile.yml:560`, `:581`). This story edits none of these. It runs `task
    kpi:seed` and edits `kpi/baseline/test.json` and `ess/kpi/test.json`. No shared file. Cited
    from its Scope.
- **Not in this story:**
  - the CPU-bound tests outside the conformance group (`metrics_read`, `resting_rows`,
    `adversary_concurrent_reads`, `seed`; 54 tests, 115 / 219 s);
  - the 2543 tests under 0.5 s;
  - the thread count and the runner size (D1 C, D);
  - the console case's 10 s wait (D2).

## Delivered

Wave 54, unit U1, merged into wave/54 at aee27d89a and a06c280d4 (unit 68a041051, adversary cases 69114d4d2 merged at e097a38fc, round 2 7ebb7a8f9, round 3 2ac884ac7). The bounds the tests waited out are values of the type or document that owns them, each keeping its product default and held by one fast case: `Limits::body_read` (10 s), `spindle_host::LinkSettings` (settle 10 s, link write 5 s), the component setting `settle_within`, an `[http.<name>]` call's `backoff_cap_ms` (5000, 1 to 60000), a caller-token mapping's `fetch_seconds` (10, 1 to 60) and the qemu probe's `--linger` (5). No `run` flag was added; `.config/nextest.toml`, `crates/spindle-cli/src/cli.rs` and `REFUSED_WITH_COMPONENT` are unchanged. `tests/support/once.rs` builds a product once per test run under an exclusive file lock under `target/` and publishes it by `rename` under the digest of its sources; `ess/`'s suite, the two copies of `ess/` the `conform` cases write, and ESS's synthesis of `ess/` the kernel's placement cases read are built that way. `explore.rs` holds no `OnceLock`.

The step on the integration commit: the Gate job of run 46534549367 ran 20 times on a06c280d4 (2806 tests, 262 skipped, no failure). The workspace test step took 58.1 to 87.0 s, every attempt under the 90 s ceiling (before, on the seven attempts of Why: 74.3 to 100.6 s). Summed test time per attempt: 449.3 to 679.4 s (before: 574.6 to 789.3 s). `task kpi:seed` printed `kpi: seed: test.workspace.step_ms 65200 from 20 runs (46534549367/1 to 46534549367/20), min 58119, max 86977, band 51 %`; the band edge moves from 106.8 s to 98.5 s (5c247eac6, under `approval-record:wave54-approval`, as the band widened from 40 %).

The adversary found one red case and one mutant its cases missed: a `backoff_cap_ms` under 100 ms did not bound the first pause, a probe given a `--linger` too large for the clock panicked, and no case failed a probe that ignored `--linger`. Round 2 bounds the first pause by the cap, waits without a panic, and requires the shortened serve case to end within 3 s.

Changed from the plan, during the wave:

- The console case waits its 10 s body read (D2): 10.1 to 11.0 s on each attempt.
- `adversary_w31_u4::a_key_set_that_empties_breaks_and_refills_revokes_and_restores_its_keys` keeps its refresh wait: 5.05 to 5.10 s on 20 of 20 attempts, over the 2.5 s of the acceptance. The wait is the key set's refresh, not a bound this story moved.
- `adversary_links::a_busy_player_settles_the_tables_envelope_only_after_what_it_led_to_settles` read 4.16 s on 2 of 20 attempts (9 and 12), over 2.5 s; at most 1.0 s on the others. The other 13 of the 15 tests read at most 1.96 s on every attempt.
- The conformance group (33 tests) summed 25.9 s on the fastest attempt (at most 30 s) and 56.7 s on the slowest, 0.7 s over its 56 s; the two `fixture::` cases add 1.7 to 4.7 s.
- Round 3 cut synthesis repeated per test after the first 20 attempts (59.3 to 90.9 s, two over 90 s); the measurement above is the second set of 20 attempts.
- The tests over 5 s in the 20 attempts, with their highest time: `metrics_read::a_metrics_read_and_a_command_sent_during_it_answer_within_the_budget` 23.6 s, `adversary_append::a_long_list_keeps_every_element_in_order_on_memory` 13.3 s, `explore::a_seeded_walk_over_spindles_own_specification_agrees_with_ess_interpreter` 13.3 s, the console case 11.0 s, `resting_rows::a_view_read_of_forty_rows_beside_a_hundred_thousand_events_answers_in_under_20_ms` 9.8 s, two `adversary_concurrent_reads` cases 9.6 and 9.2 s, `adversary_w33_u4::adv3_every_character_is_written_by_the_escape_and_reads_back` 9.3 s, `resting_rows::opening_a_log_of_large_rows_holds_the_rows_that_rest_not_their_history` 9.0 s, `explore::a_command_answered_already_ended_changes_nothing` 9.0 s, and five more between 5.1 and 6.4 s. Each is CPU-bound and none is a wait this story names.
- The workspace test count rose from 2764 to 2776 in the unit; the wave's counts are taken once on the integration commit (27f749ad8).
- `fetch_seconds` is documented in the CHANGELOG and `AGENTS.md`; the CLI reference page does not list it.
