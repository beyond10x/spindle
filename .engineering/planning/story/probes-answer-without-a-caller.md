---
format: aep.planning-md/3
id: story:probes-answer-without-a-caller
kind: story
status: implemented
title: The liveness and readiness routes answer a probe that carries no caller
relations:
- serves: vision:spindle
scope:
- confidence: cited
  path: AGENTS.md
- confidence: inferred
  path: CHANGELOG.md
- confidence: cited
  path: crates/spindle-cli/src/cli.rs
- confidence: cited
  path: crates/spindle-cli/tests/spindle-cli/adversary_w49_u1.rs
- confidence: inferred
  path: crates/spindle-cli/tests/spindle-cli/caller_token.rs
- confidence: cited
  path: crates/spindle-cli/tests/spindle-cli/main.rs
- confidence: cited
  path: crates/spindle-cli/tests/spindle-cli/seed/adversary_w28_u4.rs
- confidence: cited
  path: crates/spindle-cli/tests/spindle-cli/seed/readiness.rs
- confidence: cited
  path: crates/spindle-docs/src/status.rs
- confidence: cited
  path: crates/spindle-ingress/src/lib.rs
- confidence: cited
  path: crates/spindle-ingress/src/listener.rs
- confidence: cited
  path: crates/spindle-ingress/src/observe.rs
- confidence: cited
  path: crates/spindle-ingress/src/surface.rs
- confidence: cited
  path: crates/spindle-ingress/tests/spindle-ingress/adversary_w31_u3.rs
- confidence: cited
  path: crates/spindle-ingress/tests/spindle-ingress/adversary_w49_u1.rs
- confidence: cited
  path: crates/spindle-ingress/tests/spindle-ingress/health.rs
- confidence: cited
  path: crates/spindle-ingress/tests/spindle-ingress/main.rs
- confidence: cited
  path: scripts/release-linux-binary.adversary-test.sh
- confidence: cited
  path: scripts/release-linux-binary.sh
- confidence: inferred
  path: website/data/status.json
- confidence: cited
  path: website/docs/concepts/capabilities.md
- confidence: cited
  path: website/docs/concepts/observe.md
- confidence: inferred
  path: website/docs/reference/cli.md
- confidence: inferred
  path: website/docs/status.md
revision: 24
transitions:
- {from: "draft", to: "proposed", at: "2026-11-29T20:40:19Z", actor: "human:operator", revision: 20, decided_on: {"recorded":{"review_outcome":10}}}
- {from: "proposed", to: "active", at: "2026-11-29T20:40:19Z", actor: "human:operator", revision: 21, decided_on: {"recorded":{"review_outcome":10}}}
- {from: "active", to: "implemented", at: "2026-11-30T03:59:27Z", actor: "human:operator", revision: 24, decided_on: {"recorded":{"test_result":2,"review_outcome":11}}}
---
# The liveness and readiness routes answer a probe that carries no caller

## Outcome

On a served `b10x-spindle run`, `GET /__spindle/live` and `GET /__spindle/ready` answer a request
that carries no caller in every caller mode: none, `--fixed-actor`, `--trusted-caller-header` with
`--trusted-caller-secret`, and `--caller-token`. `GET /livez` and `GET /readyz` answer as aliases
of the two, the paths cloudspec's `ess_runtime` contract names (`probes: {alive: /livez, ready:
/readyz}`, `contracts/core/ess_runtime.yaml` at cloudspec f2d90bcf). `/__spindle/seed`, every other
route under `/__spindle/`, the console routes and the model's routes keep their guard. A Kubernetes
`httpGet` probe then works behind the trusted proxy. Lines are read at 8e674418b (`wave/49`).

## Why

On a trusted-caller run both probes answer `403` without the proxy's secret
(`crates/spindle-ingress/src/listener.rs:1094-1106`: `unproxied` `:1094-1097`, the refusal off
loopback `:1101-1103`, the refusal of a reserved route `:1104-1106`). A Kubernetes `httpGet` probe
takes its headers as literal values (`httpHeaders` has no `secretKeyRef`), so sending
`Spindle-Proxy-Secret` would write the secret into the pod spec; the probes fell back to
`tcpSocket`, which shows only that the port accepts. Bearer-token mode already exempts the probes
(`surface::probe`, `crates/spindle-ingress/src/surface.rs:1264-1273`, used at `listener.rs:1077`;
help `crates/spindle-cli/src/cli.rs:521-523`). `/livez` and `/readyz` are not served:
`Reserved::of` (`crates/spindle-ingress/src/observe.rs:113-131`) knows only the `/__spindle/`
prefix. Reported on 0.26.0; the refusal still holds at 8e674418b.

Requested by a consumer running spindle on Kubernetes, whose generated manifests probe `/livez` and
`/readyz` with `httpGet` (cloudspec `docs/layers/runtimes.md` § "ESS systems on Kubernetes" at
f2d90bcf: "a liveness and a readiness probe, `httpGet` on `port` ... which a runtime answers without
a caller").

## Decisions

- D1: which routes answer without the proxy's secret. A: `live` and `ready` only. B: `live`,
  `ready` and `seed`, as bearer-token mode (`surface.rs:1264-1273`). **A taken.** The seed's state
  carries its counts, operator data; readiness already says whether the seed ended. A second
  predicate `surface::health(reserved)` (`Live | Ready`) sits beside `probe`; bearer-token mode
  keeps `probe`, seed included, unchanged.
- D2: where the exemption sits. In `answer` (`listener.rs:1062-1106`) a request whose `Reserved` is
  `Live` or `Ready` skips the two secret refusals (`:1101-1103`, `:1104-1106`), off loopback too.
  The `guard` check (`:1065-1071`: the loopback ingress token of `run --component` and `deploy`)
  stays first and unchanged: that listener binds loopback only (`listener.rs:482`), which no
  kubelet probe reaches. A probe stays unrecorded and uncounted, as every reserved route is
  (`:1060-1061`). Its answer is the status and the `spindle.observe.Liveness` or `Readiness` body,
  nothing of the request.
- D3: the aliases. A: `/livez` and `/readyz` are reserved, `Reserved::of` maps them to `Live` and
  `Ready`; a binding route at exactly that path is refused before listening by the existing check
  (`surface.rs:1632-1637`), its text (`:1101-1110`) naming the path rather than only `/__spindle/`.
  B: a model route at that path wins and the alias is not served there. C: aliases only behind a
  flag. **A taken**: one meaning per path, and every run answers the paths the contract names. An
  alias is the one segment `livez` or `readyz`, matched after percent-decoding as the prefix's first
  segment is (`observe.rs:116`); `/livez/`, `/livez/x` and `/LIVEZ` are not aliases. It answers
  `GET` only, `405` otherwise, as `observe.rs:1388-1390` does for the probes. A templated route such
  as `GET /{id}` no longer reaches `id = livez`, as it does not reach `__spindle` today. Both are
  breaking for such a model: the `CHANGELOG.md` bullet sits under `### Changed`, starts
  "**Breaking:**", and names the model affected: one whose binding serves a route at `/livez` or
  `/readyz` (refused before listening from now on) or whose templated route took `livez` or
  `readyz` as a value.
  The in-process router (`crate::route`, used by the Node and wasm exports) keeps refusing every
  reserved path on a proving surface, the aliases included (`crates/spindle-ingress/src/router.rs:133`,
  read, not changed): a `Request` carries no header, so it carries neither caller nor secret
  (`:118-119`). On a token surface it answers the probes and the aliases, through `probe` at `:122`.
  Only the listener answers a probe without the secret.
- D4: mutual TLS (`--tls-client-ca`). A: the probes stay `tcpSocket`: the client certificate is
  checked in the handshake, before any path is read (`cli.rs:1048-1053`,
  `website/docs/concepts/capabilities.md:150-158`). B: a second, plain listener for the probes
  (`--probe-port`). C: ask for the certificate optionally and refuse every path but the probes after
  the handshake. **A taken**: the handshake guarantee stays whole; B is a later story if asked. The
  texts only add that the aliases are covered by the handshake too.
- D5: the release check. `image-answers` (`scripts/release-linux-binary.sh:26-30`, `:341-355`, run
  by `.github/workflows/release.yml:570`) asserts `/__spindle/live` `403` without the secret, so it
  would refuse every release after this story. It changes to: `/__spindle/live` and `/livez` `200`
  without the secret; `/__spindle/seed` `403` without it and `200` with it (the seed route answers
  on every run, `observe.rs:1391`). Its case in `scripts/release-linux-binary.adversary-test.sh:373-416`
  follows. The workflow does not change. POSIX sh, as today.
- D6: the cases that assert the old `403` change where they ask a probe, and keep it for
  `/__spindle/seed`: `a_trusted_caller_run_guards_the_readiness_route_as_its_console`
  (`crates/spindle-cli/tests/spindle-cli/seed/readiness.rs:179-219`),
  `every_health_route_answers_403_without_the_proxy_secret`
  (`crates/spindle-cli/tests/spindle-cli/seed/adversary_w28_u4.rs:142-180`),
  `the_liveness_route_needs_no_observe` (`crates/spindle-ingress/tests/spindle-ingress/health.rs:241-261`)
  and `the_proxy_secret_is_required_over_tls`
  (`crates/spindle-ingress/tests/spindle-ingress/adversary_w31_u3.rs:591-610`, which moves its `403`
  to `/__spindle/seed`).
- D7: help and documents say it: `run`'s help at `cli.rs:416-423` (`--address`: every route
  "`/__spindle/` included"), `:486-490` (`--trusted-caller-header`: "`/__spindle/*` require the
  secret alone"), `:521-523` (`--caller-token`, add the aliases), `:1048-1053` (`--tls-client-ca`);
  `website/docs/concepts/observe.md:176-181` (the route table gains the aliases) and `:196-202`;
  `website/docs/concepts/capabilities.md:117-127`, `:138-140`, `:150-158`; the status item "Caller
  proven by a trusted proxy header" (`crates/spindle-docs/src/status.rs:464-470`) and the generated
  `website/docs/status.md` and `website/data/status.json`; `AGENTS.md:38` (spindle-ingress row) and
  `:287` (`image-answers`), one line each. The status item "HTTPS listener and client
  certificates" (`status.rs:478-484`, its text `:481`: "on every route, /__spindle/live and
  /__spindle/ready included") does not change: the handshake covers the aliases too, and that stays
  true; the mTLS texts that change are the help (`cli.rs:1048-1053`) and `capabilities.md:150-158`
  only.

## Acceptance

- `a_trusted_caller_run_answers_its_probes_without_the_secret` (`seed/readiness.rs`, replacing
  `a_trusted_caller_run_guards_the_readiness_route_as_its_console`): on a `--trusted-caller-header`
  run, `/__spindle/live`, `/__spindle/ready`, `/livez` and `/readyz` answer `200` without the secret
  and with a wrong one; `/__spindle/seed` answers `403` without it and `200` with it. Fails before:
  the probes answer `403`.
- `only_the_seed_route_needs_the_proxy_secret` (`seed/adversary_w28_u4.rs`, replacing
  `every_health_route_answers_403_without_the_proxy_secret`): live and ready `200` with no secret,
  a wrong one and the right one; seed `403`, `403`, `200`. Fails before.
- `the_liveness_route_needs_no_observe` (`health.rs`): on the `proving_callers` surface
  `/__spindle/live` answers `200` without the secret. Fails before.
- `the_proxy_secret_is_required_over_tls` (ingress `adversary_w31_u3.rs`): on a surface
  `requiring_secret`, the form a run off loopback serves, `/__spindle/live` answers `200` without the
  secret, `/__spindle/seed` and `/api/model` `403`, and `/__spindle/seed` `200` with it. Fails
  before on the first assertion.
- `the_probe_aliases_answer_as_their_routes` (`health.rs`, new): `/livez` and `/readyz` answer the
  status and body shape of `/__spindle/live` and `/__spindle/ready`, `/readyz` `503` once the
  listener is stopping; `POST /livez` answers `405` with `Allow: GET`; `/livez/`, `/livez/x` and
  `/LIVEZ` are not aliases (`404` on a surface with no route). Fails before: `/livez` is unrouted.
- `a_probe_alias_is_neither_recorded_nor_counted` (`health.rs`, new): on an observing surface, `GET
  /livez` and `GET /readyz` leave the totals of `/__spindle/requests` as they were. Fails before:
  each counts as `unrouted`.
- `a_binding_route_at_a_probe_alias_is_refused` (`health.rs`, new): a binding that serves
  `GET /livez` is refused `SurfaceError::Reserved`, its text naming `/livez`. Fails before: the
  surface builds.
- `the_in_process_route_refuses_the_probes_on_a_proving_surface` (`health.rs`, new): `spindle_ingress::route`
  on a `proving_callers` surface answers `/livez`, `/readyz`, `/__spindle/live` and
  `/__spindle/ready` `403` `{"refused": "not granted", "actor": null}`. Guard for the two
  `/__spindle/` paths (refused today, `router.rs:133`); fails before on the aliases, which today
  reach the routes and answer `404`.
- `a_token_run_answers_the_aliases_without_a_token` (`caller_token.rs`): on a `--caller-token` run
  `/livez` and `/readyz` answer `200` without a token; `/__spindle/requests` still `401`. Fails
  before on the aliases.
- Guard: `adversary2_console_paths.rs` (every spelling of `/__spindle/requests`, `metrics`,
  `topology`, `ui` and the console routes refused without the secret) and `exposed.rs`'s `unproxied`
  cases pass unchanged.
- `adversary_image_answers_off_container` (`scripts/release-linux-binary.adversary-test.sh`):
  `image-answers` passes when `/__spindle/live` answers `200` without the secret and
  `/__spindle/seed` `403` without and `200` with; it refuses a recorded `403` on `/__spindle/live`
  and a recorded `200` on `/__spindle/seed` without the secret. Fails before: the script expects
  `403` on live. Runs with stubbed `docker` and `curl`, no network.
- `the_run_help_names_the_probe_aliases`: `run --help` names `/livez` and `/readyz`, and its
  `--trusted-caller-header` text says the probes answer without the secret.
- `task docs-check` passes with the regenerated `website/docs/reference/cli.md` and
  `website/docs/status.md`.
- Each case is pure or loopback only, makes no network request and ends within 60 s; the crates'
  test steps stay within 120 s.

## Scope

Derived 2026-11-29 by one scoping pass at 8e674418b (`wave/49`). Every line is **cited** (read
from the tree) or **inferred**.

- Primary surface: `crates/spindle-ingress`, the order of checks in `answer` and the reserved paths
  — cited
- `crates/spindle-ingress/src/listener.rs`: `answer` `:1062-1106`, the token exemption `:1072-1083`,
  the secret refusals `:1094-1106` — cited
- `crates/spindle-ingress/src/observe.rs`: `Reserved` `:82-108`, `Reserved::of` `:113-131`, the
  probes' method check `:1388-1391` (read) — cited
- `crates/spindle-ingress/src/surface.rs`: `probe` `:1264-1273` (a `health` predicate beside it),
  the `Reserved` refusal text `:1101-1110`, the route check `:1632-1637` (read) — cited
- `crates/spindle-ingress/src/router.rs:118-135` (`routing`: the token exemption `:122`, the
  refusal on a proving surface `:133`): read, not changed — cited
- `crates/spindle-cli/src/cli.rs`: help `:416-423` (`--address`), `:486-490`, `:521-523`,
  `:1048-1053` — cited. `--address` `:416-423` and `--port` `:411-415` are separate hunks one line
  apart; this story edits `--address` only
- Tests changed: `crates/spindle-cli/tests/spindle-cli/seed/readiness.rs:179-219`,
  `crates/spindle-cli/tests/spindle-cli/seed/adversary_w28_u4.rs:142-180`,
  `crates/spindle-ingress/tests/spindle-ingress/health.rs:241-261`,
  `crates/spindle-ingress/tests/spindle-ingress/adversary_w31_u3.rs:591-610` — cited; new cases in
  `health.rs` and `crates/spindle-cli/tests/spindle-cli/caller_token.rs` — inferred
- `scripts/release-linux-binary.sh:26-30`, `:341-355`;
  `scripts/release-linux-binary.adversary-test.sh:373-416` — cited; `.github/workflows/release.yml:570`
  read, not changed — cited
- Documents: `website/docs/concepts/observe.md:176-181`, `:196-202`;
  `website/docs/concepts/capabilities.md:117-127`, `:138-140`, `:150-158`;
  `crates/spindle-docs/src/status.rs:464-470` (the item at `:478-484` read, not changed);
  `AGENTS.md:38`, `:287` — cited; `website/docs/status.md`, `website/data/status.json`,
  `website/docs/reference/cli.md` (generated) — inferred; `CHANGELOG.md` `[Unreleased]` `### Changed`,
  one bullet marked "**Breaking:**" (D3) — inferred
- Not touched: the TLS handshake (`crates/spindle-cli/src/listener_tls.rs`),
  `crates/spindle-cli/src/main.rs` — cited (the file), inferred (untouched)

Collisions and merge order (wave 49), revised after round 2 of the plan critics:

- `story:run-reads-cloudspec-environment` `depends_on` this story (its case
  `a_generated_deployment_answers_the_probe_aliases` reads `/livez`); this story merges first and
  that one rebases on it. Shared files:
  - `cli.rs`: the doc comment of `--trusted-caller-header` and `--trusted-caller-secret`
    (`:477-503`; this story `:486-490`): one hunk. `--address` `:416-423` (this story) and `--port`
    `:411-415` (that story) are separate hunks one line apart.
  - `listener.rs`: this story reorders `:1094-1106`; that one passes the configured secret header
    to `presents` in `:1094-1097`, `proven` at `:1206` and `:1309-1327`, and reads `unproxied` at
    `:1172` unchanged. `:1094-1097` overlaps and is taken in merge order; the rest are separate
    hunks.
  - `surface.rs`: this story `:1101-1110`, `:1264-1273`; that one the `Header` variant `:1069-1072`
    and its text `:1114-1119`, `SECRET_HEADER`'s doc `:1330-1334`, the field `:1182-1183`, the
    builder beside `requiring_secret` `:1560-1571` and the default `:1658`: separate hunks,
    `:1101-1110` and `:1114-1119` adjacent.
  - `status.rs:464-470`: both edit the item "Caller proven by a trusted proxy header"; this story
    first.
  - `AGENTS.md`: this story `:38` and `:287`, that one `:40`: one line each, separate lines; this
    story first.
  - Ingress tests: this story edits `health.rs` and `adversary_w31_u3.rs`; that one edits no ingress
    test file and adds one module (`secret_header.rs`) with its `mod` line in
    `crates/spindle-ingress/tests/spindle-ingress/main.rs`, which this story does not touch.
- `story:command-input-decimal-text` touches `crates/spindle-ingress` in `answer.rs`, `console.rs`,
  `wire.rs` and a new test module (its recorded scope), none of this story's ingress files. Its
  `cli.rs:255` (the egress help) and `status.rs:502` (the webhook item) are hunks apart from this
  story's `cli.rs:416-423`, `:486-490`, `:521-523`, `:1048-1053` and `status.rs:464-470`.
- `story:value-source-through-a-stored-reference` edits `status.rs:278`: separate hunk.
  `story:view-filter-on-optional-field` (`crates/spindle-host`) shares only `CHANGELOG.md`.
- Generated `website/docs/status.md`, `website/data/status.json` and
  `website/docs/reference/cli.md`: whichever merges later regenerates them (`task docs-generate`)
  instead of resolving by hand. `CHANGELOG.md` `[Unreleased]`: one bullet per story.
- Merge order of the five wave 49 stories: this story, `story:run-reads-cloudspec-environment`,
  `story:value-source-through-a-stored-reference`, `story:view-filter-on-optional-field`,
  `story:command-input-decimal-text`.

## Delivered

Wave 49, unit U1, merged into wave/49 at b5b3c91f7 (unit 6e7e71d58, adversary merge e72c2174a of 1f7128fa5, round 2 fc1e98c3d). The adversary's red case: the help of `--observe`, `--drain` and `--max-connections` still described every request outside `/__spindle/` as recorded or answered `503` while draining, which no longer holds for `/livez` and `/readyz`.

Changed from the plan, during the wave:

- `run`'s help (`--observe`, `--drain`, `--max-connections`, the drain and standby texts) and the `spindle-ingress` row of `AGENTS.md` name `/livez` and `/readyz` as exceptions; the generated CLI reference follows.
- The release check `image-answers` asks `/readyz` without the secret too, with refusal cases for a `/readyz` answering `404`, `403`, `503` or nothing.
- The rustdoc of `Surface::requiring_secret` and `Surface::proving_callers` and the crate doc of `spindle-ingress` say the probes and their aliases answer without the proxy's secret: applied on the wave branch after U2 (6a4c642a4), which edits the same doc comments.
- The case `the_run_help_names_the_probe_aliases` sits in `seed/readiness.rs`, the story naming no file for it.
