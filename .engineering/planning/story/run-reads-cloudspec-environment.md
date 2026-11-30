---
format: aep.planning-md/3
id: story:run-reads-cloudspec-environment
kind: story
status: implemented
title: run reads the environment a generated Kubernetes deployment sets
relations:
- serves: vision:spindle
- depends_on: story:probes-answer-without-a-caller
scope:
- confidence: cited
  path: AGENTS.md
- confidence: inferred
  path: CHANGELOG.md
- confidence: cited
  path: Taskfile.yml
- confidence: cited
  path: crates/spindle-cli/src/cli.rs
- confidence: inferred
  path: crates/spindle-cli/src/cloudspec.rs
- confidence: cited
  path: crates/spindle-cli/src/main.rs
- confidence: cited
  path: crates/spindle-cli/src/serve.rs
- confidence: cited
  path: crates/spindle-cli/tests/spindle-cli/adversary_w49_u2.rs
- confidence: inferred
  path: crates/spindle-cli/tests/spindle-cli/cloudspec_environment.rs
- confidence: inferred
  path: crates/spindle-cli/tests/spindle-cli/main.rs
- confidence: cited
  path: crates/spindle-docs/src/status.rs
- confidence: cited
  path: crates/spindle-ingress/src/listener.rs
- confidence: cited
  path: crates/spindle-ingress/src/surface.rs
- confidence: cited
  path: crates/spindle-ingress/tests/spindle-ingress/adversary_w49_u2.rs
- confidence: inferred
  path: crates/spindle-ingress/tests/spindle-ingress/main.rs
- confidence: inferred
  path: crates/spindle-ingress/tests/spindle-ingress/secret_header.rs
- confidence: cited
  path: crates/spindle-target/src/bin/spindle-target-fixture.rs
- confidence: cited
  path: crates/spindle-target/src/process.rs
- confidence: cited
  path: crates/spindle-target/tests/spindle-target/target.rs
- confidence: cited
  path: scripts/gate-scripts.adversary-test.sh
- confidence: inferred
  path: website/data/status.json
- confidence: inferred
  path: website/docs/concepts/deployment-targets.md
- confidence: inferred
  path: website/docs/reference/cli.md
- confidence: inferred
  path: website/docs/status.md
revision: 37
transitions:
- {from: "draft", to: "proposed", at: "2026-11-29T20:40:19Z", actor: "human:operator", revision: 33, decided_on: {"recorded":{"review_outcome":10}}}
- {from: "proposed", to: "active", at: "2026-11-29T20:40:19Z", actor: "human:operator", revision: 34, decided_on: {"recorded":{"review_outcome":10}}}
- {from: "active", to: "implemented", at: "2026-11-30T03:59:28Z", actor: "human:operator", revision: 37, decided_on: {"recorded":{"test_result":2,"review_outcome":11}}}
---
# run reads the environment a generated Kubernetes deployment sets

## Outcome

A served `b10x-spindle run` takes the `CLOUDSPEC_ESS_*` variables that cloudspec's generated
Kubernetes manifests set as defaults of its flags; a flag given on the command line wins. The
mapping is the one table in D2: the specification directory, the port, the caller header, the
secret header (a new flag, `Spindle-Proxy-Secret` by default) and the secret's value. A pod started
from such a manifest, with `run --environment <file> --address 0.0.0.0` as its arguments, serves
the mounted system on the port the manifest names, behind the trusted proxy's two headers, and
answers the manifest's `httpGet` probes at `/livez` and `/readyz`, which
`story:probes-answer-without-a-caller` serves (this story depends on it). A `CLOUDSPEC_ESS_*`
variable `run` does not act on (`CLOUDSPEC_ESS_SYSTEM`, `CLOUDSPEC_ESS_DOMAIN`, an unknown one) is
named in one stderr line, not refused; today's single-header
variable `CLOUDSPEC_ESS_TRUSTED_CALLER_HEADER` is not read, and set without a caller header it
stops the run. Lines are read at 8e674418b (`wave/49`).

## Why

cloudspec's generator writes one Deployment of the runtime image per ESS system and hands the
runtime its settings only through the environment: `CLOUDSPEC_ESS_SYSTEM_DIR` (the mount,
`/etc/cloudspec/ess-system`), `CLOUDSPEC_ESS_DOMAIN` or `CLOUDSPEC_ESS_SYSTEM`,
`CLOUDSPEC_ESS_PORT`, and the trusted caller's variables, then each configuration entry under its
own name (`docs/layers/runtimes.md` § "ESS systems on Kubernetes" at f2d90bcf;
`crates/cloudspec/src/generate/ess.rs:64-69`). At f2d90bcf the trusted caller is one header
carrying the secret, with no caller identity (`ess.rs:305-309`, `runtimes.md:100-111`); asked on
2026-11-29, cloudspec moves to spindle's two headers, `CLOUDSPEC_ESS_CALLER_HEADER`,
`CLOUDSPEC_ESS_SECRET_HEADER` and `CLOUDSPEC_ESS_TRUSTED_CALLER_TOKEN` (a `secretKeyRef`, so the
variable holds the secret's value). The secret reaches the pod only as a variable: a file would
need a volume the manifest does not write.

Spindle reads none of them: its run flags read `SPINDLE_*` variables only (`--console`
`SPINDLE_SETTING_CONSOLE`, `crates/spindle-cli/src/cli.rs:440`; `--component` `SPINDLE_COMPONENT`,
`:1205`), `--trusted-caller-secret` takes a file (`:503`, read by `serve::proxy_secret`,
`crates/spindle-cli/src/serve.rs:170-195`), and the secret's header is the constant
`Spindle-Proxy-Secret` (`crates/spindle-ingress/src/surface.rs:1334`).

Requested by a consumer running spindle on Kubernetes from cloudspec's generated manifests.

## Decisions

- D1: the mechanism. A: clap's `env` on each flag one variable maps to, as `--component` reads
  `SPINDLE_COMPONENT` (`cli.rs:1205`) and `--console` `SPINDLE_SETTING_CONSOLE` (`:440`); clap
  takes the variable only where the flag is absent, so a flag wins. B: one merge step in code after
  parsing. **A taken** for the four variables that map to a flag; the ones that map to no flag (the
  token, the system, the domain, the retired single header) and the unknown ones are read in one
  new module, `crates/spindle-cli/src/cloudspec.rs`. A consequence of A, stated in the help: clap
  counts a value from the environment as given (`clap_builder` 4.6.7, `ValueSource::is_explicit`,
  every source but a default), so its conflicts apply: with `CLOUDSPEC_ESS_PORT` set, `run
  --stdin`, `--scenario` and `--component` exit 2 naming `--port`, as they do with the flag. An
  empty variable is a value: an empty `CLOUDSPEC_ESS_PORT` exits 2 as `--port ''` does (cloudspec
  writes no entry it has no value for).
- D2: the mapping, one table. The system, port and directory variables are cloudspec's at f2d90bcf
  (`docs/layers/runtimes.md` § "ESS systems on Kubernetes"; `crates/cloudspec/src/generate/ess.rs:64-69`).
  The trusted-caller variables are the ones cloudspec announced on 2026-11-29 for its move to
  spindle's two-header shape (binding `trusted_caller: {caller_header, secret_header, secret,
  key?}`), relayed by the coordinator; they are not on cloudspec's main at f2d90bcf, so the names
  are this story's assumption until cloudspec lands them. The help of each flag names its
  variable; `website/docs/concepts/deployment-targets.md` carries the same table.

  | Variable | What `run` does with it | Read by |
  |---|---|---|
  | `CLOUDSPEC_ESS_SYSTEM_DIR` | the specification directory, `<SPEC>` | clap `env` |
  | `CLOUDSPEC_ESS_PORT` | `--port` | clap `env` |
  | `CLOUDSPEC_ESS_CALLER_HEADER` | `--trusted-caller-header`: the header carrying the caller's JSON | clap `env` |
  | `CLOUDSPEC_ESS_SECRET_HEADER` | `--trusted-caller-secret-header` (new): the header carrying the proxy's secret, `Spindle-Proxy-Secret` when unset (D3) | clap `env` |
  | `CLOUDSPEC_ESS_TRUSTED_CALLER_TOKEN` | the proxy's secret itself, in place of `--trusted-caller-secret <FILE>` (D3) | `cloudspec.rs` |
  | `CLOUDSPEC_ESS_SYSTEM` | not acted on; named in D6's line (D5) | `cloudspec.rs` |
  | `CLOUDSPEC_ESS_DOMAIN` | not acted on; named in D6's line (D5) | `cloudspec.rs` |
  | `CLOUDSPEC_ESS_TRUSTED_CALLER_HEADER` | not read; set while no caller header is given, `run` exits 1 (D3) | `cloudspec.rs` |
  | any other `CLOUDSPEC_ESS_*` | named in one stderr line, then ignored (D6) | `cloudspec.rs` |

- D3: the trusted caller. **Decided by the coordinator on cloudspec's answer: A, two headers.**
  Options were A: two headers, the caller's JSON (`{"actor": …, "caller": {…}}`,
  `crates/spindle-ingress/src/surface.rs:195-218`) in one and the secret in the other; B: the
  secret alone in one header, no caller proven; C: both accepted. cloudspec today (f2d90bcf,
  `ess.rs:64-69`, `:305-309`, `runtimes.md:100-111`) sends one header carrying the secret and no
  caller, and moves to A.
  - The secret header becomes configurable: a new flag `--trusted-caller-secret-header <NAME>`
    (clap `env` `CLOUDSPEC_ESS_SECRET_HEADER`, default `Spindle-Proxy-Secret`), today the constant
    `Surface::SECRET_HEADER` (`surface.rs:1330-1334`). Options: A a flag with the variable
    (taken: it works outside Kubernetes too and shows in the help); B the variable alone, read in
    `cloudspec.rs`.
  - The API, decided by the coordinator: one additive builder, `Surface::secret_header(self, name:
    &str) -> Result<Self, SurfaceError>`, beside `requiring_secret` (`surface.rs:1560-1571`, the fn at `:1568`). A
    surface holds the name in a new field, `Surface::SECRET_HEADER` when the builder is not called
    (`:1658`), so every existing caller keeps today's header. `proving_callers` (`:1444-1452`) and
    `Reaching::proving_callers` (`:1296-1312`) keep their signatures, and no ingress test file is
    edited (twelve call it, `grep -rl proving_callers crates/spindle-ingress/tests`). `run` calls
    the builder on the surface `reaching.proving_callers` returns (`crates/spindle-cli/src/serve.rs:436-442`)
    when the flag or its variable is given.
  - Where the check runs: `Surface::proving` (`:1468-1489`) keeps checking the caller header
    against `SECRET_HEADER` (`:1474-1480`); the builder checks the new name: it is an HTTP field
    name and, case aside, not the surface's caller header. Either failure is
    `SurfaceError::Header`, which carries the configured secret header beside the refused name
    (`Header { header, secret_header }`, today `Header(String)` at `:1069-1072`; no code outside
    `surface.rs` matches it) and its text (`:1114-1119`) names that header instead of the constant.
    A caller header spelled `Spindle-Proxy-Secret` stays refused even beside another secret header,
    since `proving` runs first; stated in the flag's help. `run` prints the error and exits 1
    before listening.
  - What reads the name: `presents` and `proven` (`crates/spindle-ingress/src/listener.rs:1309-1327`)
    take it as an argument; `unproxied` (`:1094-1097`, after `story:probes-answer-without-a-caller`
    changed that hunk), the console refusal that reads `unproxied` (`:1172`, unchanged) and the
    caller's proof (`:1206`) pass it; the docs of `proving_callers`, the field and
    `requiring_secret` (`surface.rs:1071`, `:1182`, `:1421`, `:1442`, `:1561`) and the startup line
    (`serve.rs:458-468`) name it. Given without `--trusted-caller-header`, the flag exits 1, as a
    secret file without one does.
  - The token: its value is the secret (cloudspec writes it from a `secretKeyRef`, which sets a
    value; confirmed in cloudspec's answer), checked as the file's text is (`serve.rs:170-195`: one
    trailing newline dropped, not empty, visible ASCII only); the check moves into one function
    both sources call, and its errors name the variable, never the value.
    `--trusted-caller-secret <FILE>` given wins. The startup line names the variable where it names
    the file today. The token without a caller header exits 1 as a secret file without one does
    (`crates/spindle-cli/src/main.rs:825-837`), and it counts as the secret for the check off
    loopback (`main.rs:778-789`).
  - `CLOUDSPEC_ESS_TRUSTED_CALLER_HEADER`, today's single-header name, is not read: a proxy that
    sends one header cannot prove a caller. Set while no caller header is given (neither
    `CLOUDSPEC_ESS_CALLER_HEADER` nor `--trusted-caller-header`), `run` exits 1 before listening,
    naming it and `CLOUDSPEC_ESS_CALLER_HEADER`. Set beside a caller header, it is named in D6's
    line and ignored.
- D4: the address. No variable names one, and the image's entrypoint takes a subcommand
  (`ENTRYPOINT ["/b10x-spindle"]`, `AGENTS.md:282-283`), so the container's arguments carry `run`
  already. A: `--address 0.0.0.0` and `--environment <file>` stay arguments. B: a set
  `CLOUDSPEC_ESS_PORT` makes `run` bind `0.0.0.0`. **A taken**: no variable moves a listener off
  loopback by itself; the docs page shows the arguments.
- D5: the system and the domain. Options: A `CLOUDSPEC_ESS_SYSTEM` that is not the loaded system's
  name (`ir.system()`, `main.rs:117`) and `CLOUDSPEC_ESS_DOMAIN` unless the system is that one
  domain exit 1 before listening; B serve only the components that own the domain; C name both in
  D6's one stderr line and refuse nothing. **C taken (coordinator, round 2)**: neither maps to a
  flag, and no decider has asked for a new refusal. Serving one domain of a larger system is a later
  story, not drafted here.
- D6: what is named. Every set `CLOUDSPEC_ESS_*` variable `run` does not act on (outside D2's table,
  `CLOUDSPEC_ESS_SYSTEM`, `CLOUDSPEC_ESS_DOMAIN`, and `CLOUDSPEC_ESS_TRUSTED_CALLER_HEADER` beside a
  caller header) is named, sorted, in one stderr line before listening, never its value; the run
  goes on. Configuration entries are written under their
  own names (`ess_configuration_env_name` refuses a `CLOUDSPEC_` prefix), so none is read; a
  setting still reaches spindle as `SPINDLE_SETTING_<NAME>` (`crates/spindle-cli/src/database.rs:101-112`).
- D7: the other tests. The gate's test command (`Taskfile.yml:85`, task
  `check:the_tests_pass_within_the_budget`) runs nextest under `env -u` for each variable of D2's
  table (the eight named), one hunk, so a developer's shell cannot change an existing case. The new
  module sets the variables explicitly on its own children. No other test file changes. The
  postgres and macOS lanes (`Taskfile.yml:209`, `:227`) are not changed: CI sets no `CLOUDSPEC_*`
  variable. POSIX sh, `env -u` as GNU and BSD `env` take it.
- D8: help and documents: the help of `<SPEC>` (`cli.rs:359-360`), `--port` (`:411-415`),
  `--trusted-caller-header` and `--trusted-caller-secret` (`:477-503`) names each variable, and the
  new `--trusted-caller-secret-header` sits beside them. `run` gains an after-help (`#[command(
  after_help = …)]` on `Command::Run`, `cli.rs:358`; no command has one today) holding one block,
  "Kubernetes environment (cloudspec)", that lists the eight variables of D2, one per line: the
  name, then the flag it defaults (`<SPEC>`, `--port`, `--trusted-caller-header`,
  `--trusted-caller-secret-header`), "the secret, in place of --trusted-caller-secret" for the
  token, "named on stderr" for `CLOUDSPEC_ESS_SYSTEM` and `CLOUDSPEC_ESS_DOMAIN`, and "not read;
  exits 1 without a caller header" for `CLOUDSPEC_ESS_TRUSTED_CALLER_HEADER`. The CLI reference
  generator reads the long about only (`crates/spindle-docs/src/cli.rs:71-72`), so the block
  reaches the website through D2's table in `deployment-targets.md`, not `cli.md`; the generated
  `website/docs/reference/cli.md`; a section "Running in a Kubernetes pod" in
  `website/docs/concepts/deployment-targets.md` with D2's table and D3's two headers; in
  `crates/spindle-docs/src/status.rs` the item "Caller proven by a trusted proxy header"
  (`:464-470`, which names `Spindle-Proxy-Secret`) names the flag, and a new item says what this
  story serves; the generated `website/docs/status.md` and
  `website/data/status.json`; the spindle-cli row of `AGENTS.md:40`, one line; `CHANGELOG.md`
  `[Unreleased]` `### Changed`: one bullet saying that `run` now reads the `CLOUDSPEC_ESS_*`
  variables of D2 from its environment, a set one acting as its flag, conflicts included (D1).

## Acceptance

Cases in a new module `crates/spindle-cli/tests/spindle-cli/cloudspec_environment.rs`, each
starting `b10x-spindle run` with the variables set explicitly on its own child's environment.
"The caller header" below is `CLOUDSPEC_ESS_CALLER_HEADER`'s value, carrying a caller's JSON.

- `a_generated_deployment_environment_serves_the_run`: `run --environment
  examples/environments/laptop.toml` and no `<SPEC>`, `--port` or trusted-caller flag, with
  `CLOUDSPEC_ESS_SYSTEM_DIR=examples/rally/ess`, `CLOUDSPEC_ESS_PORT=<a free port>`,
  `CLOUDSPEC_ESS_CALLER_HEADER`, `CLOUDSPEC_ESS_TRUSTED_CALLER_TOKEN` and
  `CLOUDSPEC_ESS_SYSTEM=rally`: the start line names that port; `/__spindle/seed` answers `200` with
  `Spindle-Proxy-Secret: <token>` and `403` without it; a command with the caller header and the
  secret runs. Fails before: `run` exits 2, `<SPEC>` missing.
- `a_generated_deployment_answers_the_probe_aliases`: the first case's run answers `GET /livez` and
  `GET /readyz` `200` with no header. Fails before: `run` exits 2; it needs
  `story:probes-answer-without-a-caller` merged first (`depends_on`).
- `the_secret_header_is_the_one_named`: as the first case with
  `CLOUDSPEC_ESS_SECRET_HEADER=X-Proxy-Token`: a command with the caller header and `X-Proxy-Token:
  <token>` runs; with the token in `Spindle-Proxy-Secret` instead it answers `403`. Fails before.
- `a_configured_secret_header_is_admitted_and_the_default_refused` (new module
  `crates/spindle-ingress/tests/spindle-ingress/secret_header.rs`, its `mod secret_header;` line in
  `tests/spindle-ingress/main.rs`): on a listener serving `Surface::proving_callers(..)` then
  `.secret_header("X-Proxy-Token")`, a command with the caller header and `X-Proxy-Token: <secret>`
  runs, the same with the secret in `Spindle-Proxy-Secret` answers `403`; `.secret_header("X-CALLER")`
  on a surface proving callers in `X-Caller` returns `SurfaceError::Header` holding and naming both
  names, and one that is no field name (`"X Token"`) is refused the same way. Fails before: the builder does not exist.
- `a_secret_header_that_names_the_caller_header_exits_1`: `--trusted-caller-secret-header` equal to
  the caller header in another case, and one that is no HTTP field name, each exit 1 naming both
  flags. Fails before: the flag does not exist (exit 2).
- `a_flag_wins_where_the_variables_start_the_run` (red first): with `CLOUDSPEC_ESS_SYSTEM_DIR`,
  `CLOUDSPEC_ESS_PORT=<p1>`, `CLOUDSPEC_ESS_CALLER_HEADER` and `CLOUDSPEC_ESS_TRUSTED_CALLER_TOKEN`
  set and no `<SPEC>`, the flags `--port <p2>` and `--trusted-caller-secret <FILE>` are given: the
  run listens on `p2`, not `p1`; a request carrying the file's secret is answered, one carrying the
  token answers `403`. Fails before: exits 2, `<SPEC>` missing.
- `a_flag_wins_over_its_variable` (guard): `--port <p2>` with `CLOUDSPEC_ESS_PORT=<p1>` and every
  flag given listens on `p2`. Passes before too (the variable is not read); it holds the precedence
  once it is.
- `the_token_is_checked_as_the_secret_file_is`: with the caller header set, an empty token and one
  holding a space each exit 1 naming `CLOUDSPEC_ESS_TRUSTED_CALLER_TOKEN`; stderr holds neither
  value. Fails before: neither variable is read and the run serves.
- `the_token_without_a_caller_header_exits_1`: the token variable alone exits 1 naming it and
  `--trusted-caller-header`. Fails before: the run serves.
- `the_single_header_variable_alone_exits_1`: `CLOUDSPEC_ESS_TRUSTED_CALLER_HEADER` and the token,
  without `CLOUDSPEC_ESS_CALLER_HEADER` or `--trusted-caller-header`, exit 1 before listening,
  naming `CLOUDSPEC_ESS_TRUSTED_CALLER_HEADER` and `CLOUDSPEC_ESS_CALLER_HEADER`; beside
  `CLOUDSPEC_ESS_CALLER_HEADER` it is named in the unknown-variable line and the run serves. Fails
  before: the run serves without a word.
- `the_startup_line_names_the_variable_not_the_secret`: on the first case's run, stderr names
  `CLOUDSPEC_ESS_TRUSTED_CALLER_TOKEN` and the secret header, and holds no byte sequence of the
  token.
- `a_token_admits_an_address_off_loopback`: `--address 0.0.0.0 --port 0` with the caller header
  and token variables prints its start line; without the token it exits 2 naming
  `--trusted-caller-secret`. Fails before: exits 2 with both variables set. The case talks to the
  listener over 127.0.0.1 only.
- `the_variables_run_does_not_act_on_are_named_once`: `CLOUDSPEC_ESS_SYSTEM=other`,
  `CLOUDSPEC_ESS_DOMAIN=table`, `CLOUDSPEC_ESS_ZONE=a` and `CLOUDSPEC_ESS_AREA=b` on rally give one
  stderr line naming `CLOUDSPEC_ESS_AREA`, `CLOUDSPEC_ESS_DOMAIN`, `CLOUDSPEC_ESS_SYSTEM` and
  `CLOUDSPEC_ESS_ZONE`, in that order and none of their values, and the run serves rally. Fails
  before: no line.
- `a_variable_counts_as_its_flag_for_conflicts`: `run --stdin` with `CLOUDSPEC_ESS_PORT` set exits
  2 naming `--port`. Fails before: the run reads stdin.
- `the_run_help_names_each_variable`: `run --help` ends with D8's block "Kubernetes environment
  (cloudspec)", holding one line per variable of D2's eight, each with what D8 says of it (the flag
  it defaults, the secret, "named on stderr", "not read"), and the options list
  `--trusted-caller-secret-header`. Fails before: no such block or flag.
- Guard: every existing case passes unchanged under the gate's test command, which unsets the eight
  variables (D7). In this story's own diff no file under `crates/spindle-ingress/tests` is edited but
  `main.rs`'s new `mod` line and the new module (other stories of the wave edit that directory too),
  and every case there passes with the default header.
- `task docs-check` passes with the regenerated `website/docs/reference/cli.md`,
  `website/docs/status.md` and `website/data/status.json`.
- Each case is loopback only, makes no network request and ends within 60 s; the crate's test step
  stays within 120 s.

## Scope

Derived 2026-11-29 by one scoping pass at 8e674418b (`wave/49`) and cloudspec f2d90bcf, revised
after rounds 1 and 2 of the plan critics and the coordinator's decisions. Every line is **cited**
(read from the tree) or **inferred**.

- Primary surface: `crates/spindle-cli`, the arguments of `run` and the checks before it listens;
  `crates/spindle-ingress`, the secret header — cited
- `crates/spindle-cli/src/cli.rs`: `<SPEC>` `:359-360`, `--port` `:411-415`,
  `--trusted-caller-header` and `--trusted-caller-secret` `:477-503` (the new
  `--trusted-caller-secret-header` beside them); the mechanism read at `:440` and `:1205`. `--port`
  `:411-415` and `--address` `:416-423` are separate hunks one line apart: this story edits
  `--port` only — cited
- `crates/spindle-cli/src/main.rs`: the dispatch of `Command::Run` `:267-336`, `Execute`
  `:677-721`, the check off loopback `:778-789`, the secret `:825-837` — cited
- `crates/spindle-cli/src/serve.rs`: `proxy_secret` field `:133-135`, `proxy_secret` `:170-195`,
  the call of `reaching.proving_callers` `:436-442` (the builder after it), the startup line
  `:458-468` — cited
- `crates/spindle-ingress/src/surface.rs`: the `Header` variant `:1069-1072` and its text
  `:1114-1119`, the field `:1182-1183`, `SECRET_HEADER`'s doc `:1330-1334`, the docs `:1071`,
  `:1421`, `:1442`, `:1561`, the builder beside `requiring_secret` `:1560-1571`, the default
  `:1658`; `proving` `:1468-1489`, `proving_callers` `:1444-1452`, `Reaching::proving_callers`
  `:1296-1312` and the caller's JSON `:195-218` read, not changed — cited
- `crates/spindle-ingress/src/listener.rs`: `unproxied` `:1094-1097`, the console refusal `:1172`
  (reads `unproxied`, unchanged), the caller's proof `:1206`, `proven` and `presents`
  `:1309-1327` — cited
- `crates/spindle-cli/src/cloudspec.rs` (new: D2's table, the token, the single-header check and
  D6's line) and its `mod` line in `crates/spindle-cli/src/main.rs` — inferred
- `Taskfile.yml:85` (the gate's test command, task `check:the_tests_pass_within_the_budget`
  `:80-85`): `env -u` for D2's eight variables, one hunk — cited. No other test file changes.
- Tests: `crates/spindle-cli/tests/spindle-cli/cloudspec_environment.rs` (new) and its `mod` line in
  `crates/spindle-cli/tests/spindle-cli/main.rs`;
  `crates/spindle-ingress/tests/spindle-ingress/secret_header.rs` (new) and its `mod secret_header;`
  line in `crates/spindle-ingress/tests/spindle-ingress/main.rs`, in alphabetical order between
  `mod router;` (`:51`) and `mod served;` (`:52`) — cited (the lines), inferred (the module); no other ingress test file is
  edited; `examples/rally/ess`, `examples/environments/laptop.toml` read — cited
- Documents: `crates/spindle-docs/src/status.rs` (`:464-470` names the flag; a new item after the
  HTTPS item `:478-484`) and `AGENTS.md:40` (one line) — cited;
  `website/docs/concepts/deployment-targets.md` (new section), `website/docs/status.md`,
  `website/data/status.json` and `website/docs/reference/cli.md` (generated), `CHANGELOG.md`
  `[Unreleased]` `### Changed` (D8) — inferred
- Read, not changed: cloudspec `docs/layers/runtimes.md` § "ESS systems on Kubernetes"
  (`:100-111`), `crates/cloudspec/src/generate/ess.rs:64-69`, `:305-309`,
  `contracts/core/ess_runtime.yaml` at f2d90bcf — cited

Collisions and merge order (wave 49):

- `story:probes-answer-without-a-caller` (this story `depends_on` it) merges first; this story
  rebases on it. Shared files:
  - `cli.rs`: the doc comment of `--trusted-caller-header` and `--trusted-caller-secret` (`:477-503`;
    that story `:486-490`): one hunk. `--port` `:411-415` (this story) and `--address` `:416-423`
    (that story) are separate hunks one line apart.
  - `listener.rs`: that story reorders `:1094-1106`; this one passes the secret header in
    `:1094-1097` (overlapping, taken in merge order), at `:1206` and in `:1309-1327`, and reads
    `:1172` unchanged.
  - `surface.rs`: that story `:1101-1110`, `:1264-1273`; this one the lines above: separate hunks,
    `:1101-1110` and `:1114-1119` adjacent.
  - `status.rs:464-470`: both edit the item "Caller proven by a trusted proxy header"; that story
    first. That story leaves the HTTPS item `:478-484` unchanged; this one inserts after it.
  - `AGENTS.md`: that story `:38` and `:287`, this one `:40`: one line each, separate lines; that
    story first.
  - Ingress tests: that story edits `health.rs` and `adversary_w31_u3.rs`; this one adds
    `secret_header.rs` and its `mod` line and edits no other ingress test file.
- `story:command-input-decimal-text` (its recorded scope):
  - `crates/spindle-ingress/tests/spindle-ingress/main.rs`: its `mod decimal_wire;` goes between
    `concurrent_reads` and `ess_http_shapes`, this story's `mod secret_header;` between `router` and
    `served`: separate lines.
  - `AGENTS.md:40`: it edits the same spindle-cli row (the `spindle-egress/1` token), one line
    shared; it merges after this story and rebases its edit of that line on this one.
  - `cli.rs:255` (the egress help) and `status.rs:502` (the webhook item) are its hunks, apart from
    this story's `cli.rs:359-360`, `:411-415`, `:477-503` and `status.rs:464-470` and the item
    inserted after `:484`.
- `story:value-source-through-a-stored-reference` edits `status.rs:278`: a hunk apart from this
  story's. Neither it nor `story:command-input-decimal-text` touches `listener.rs`, `surface.rs` or
  `crates/spindle-cli/tests/spindle-cli/main.rs` (their recorded scopes).
  `story:view-filter-on-optional-field` shares only `CHANGELOG.md`.
- Generated `website/docs/status.md`, `website/data/status.json` and
  `website/docs/reference/cli.md`: the later merge regenerates them (`task docs-generate`).
  `CHANGELOG.md` `[Unreleased]`: one bullet per story.
- Merge order of the five wave 49 stories: `story:probes-answer-without-a-caller`, this story,
  `story:value-source-through-a-stored-reference`, `story:view-filter-on-optional-field`,
  `story:command-input-decimal-text`.

## Delivered

Wave 49, unit U2, merged into wave/49 at e611684b3 (unit 5b0e46e6d, adversary merge ab0364c67 of d628635b1, round 2 b2fade290). The adversary's red cases: an empty caller header was refused naming the proxy's secret header; a caller header spelled the default named the default, not the configured, secret header; a secret header no proxy can carry (`Connection`, `Transfer-Encoding`, `Content-Length`, `Host`) let the run start.

Changed from the plan, during the wave:

- The deployment cases that run a command use `tests/fixtures/trusted-caller`: `examples/rally/ess` declares no actor, so no caller header proves a caller there and every command answers `403`. Rally is kept for the cases that run no command.
- `--trusted-caller-secret` and `--trusted-caller-secret-header` sit in a flattened, boxed `cli::ProxySecret`, as `ListenerTls` does, to keep `Command` under clippy's `large_enum_variant` limit; argument ids and help order are unchanged.
- `SurfaceError::Header` names whichever header is at fault (`Option<String>`, `None` for a surface proving no caller); a refusal names the configured secret header.
- Both headers refuse `Connection`, `Keep-Alive`, `Proxy-Connection`, `TE`, `Trailer`, `Transfer-Encoding`, `Upgrade`, `Proxy-Authenticate`, `Proxy-Authorization`, `Content-Length`, `Content-Type`, `Host` and `Expect`.
- The process launcher (`crates/spindle-target/src/process.rs`) strips inherited `CLOUDSPEC_ESS_*` as it strips `SPINDLE_*`, so an instance `deploy` launches inside a generated deployment does not exit 2 on a variable meant for its parent.
- The token variable with `--stdin`, `--scenario` or `--component` exits 2 naming the variable, as `--trusted-caller-secret` does.
- The PostgreSQL and macOS lanes unset the eight variables too; `scripts/gate-scripts.adversary-test.sh` pins those lines with the new prefix.
