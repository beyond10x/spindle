# Spindle: deploy a specification, and a generic runtime runs it

Design, 2026-11-04. Started as a brainstorm; § 3a and § 11 record the operator's decisions of that
day. "The case study" below is a production call-routing service (calls, agents, offers, a backend
that bridges media) whose code and specification were traced outside this repository; only
neutral facts about it appear here.

The survey behind § 2 read ESS 0.58.0 (conclusions re-checked on 0.85.0), substrate, entity-runtime,
eventlog, canon, mantle, loom and workflow on 2026-11-04. Operator decision, 2026-11-04: service-sdk
is out of scope, not read and not depended on; Spindle works at a lower, more technical level.

---

## 1. The idea

Today ESS models the **domain**: entities, lifecycles, commands with outcomes, events, views,
actors, components, bindings. It is used to derive contracts and conformance suites, and its
interpreter (`ess-conformance` `interpret/execute.rs`) runs a model in memory as a test oracle.

The idea: make the specification the deploy unit.

```mermaid
flowchart LR
  A[ESS domain spec<br/>what the system means] --> L[lowering]
  O[overlay spec<br/>how it must run:<br/>partitions, atomicity, timers,<br/>delivery, durability, budgets] --> L
  M[mechanism modules<br/>pure functions: scoring,<br/>backoff, ranking] --> L
  L --> K[kernel program<br/>versioned, loadable,<br/>digest-addressed]
  K --> B[bundle: tar.gz + manifest]
  B -->|upload = deploy| D[deploy service]
  D --> V[microVM / confined workload]
  V --> R[b10x-ess-runtime<br/>generic binary, event loop]
  R --> S[substrate:<br/>files, processes, network,<br/>secrets, endpoints]
```

Two properties make it worth more than code generation:

1. **One semantics, three uses.** The kernel program is executed by the production runtime, by the
   conformance oracle, and by a deterministic simulator. A spec that passes conformance in the
   simulator runs with the same instruction semantics in production; there is no generated code
   that can drift from the model.
2. **Deterministic steps.** Every state change is a pure step `(cell state, message) → (new state,
   events, effects)`. Recovery is replay, failover is handing over a log position, and every
   production incident can be replayed offline.

## 2. Where the pieces stand (verified in the source files above)

| need | nearest existing piece | state |
|---|---|---|
| execute commands from a model | ESS model interpreter, `interpret/execute.rs:348` | shipped, test-only; its design forbids use as a runtime (`ess-model-driven-interpretation-design-v0.1.md:150-161`) |
| deterministic guard + transition kernel | entity-runtime `entity-core`, IO-free, `decide_before_load` / `continue_with` | shipped 0.30.3; no loop, no timers |
| ESS → kernel lowering | `ess/crates/generate/ess-entity-runtime` | library only, refuses about 41 constructs, no CLI verb |
| loadable compiled model | none; `EssIr` is unversioned and Serialize-only (`formats.md:161`) | gap |
| guard expressions | `ess_primitives::predicate::Predicate`, three-valued, typed | shipped; no arithmetic |
| communicating machines, channels, logical timers | `ess-protospec/1` sidecar, `ess verify protocol run\|explore` | experimental, model evidence only |
| durable log, snapshots, projections | eventlog 0.9.1 (file, SQLite, PostgreSQL) | shipped; no timers, no push subscription |
| wire bindings | `ess-http/1` (origin/main), `ess-transport/1,2` (NATS subjects) | shipped as contracts; consumer side "not decided" |
| confined execution, egress, secrets | substrate 0.16.1, contract bundle 0.25.0 | shipped; exec needs a timeout, `network_ingress` reserved, no workload/endpoint families |
| microVM | substrate Firecracker driver | proposed; dev nodes have no KVM (`ROADMAP.md:31,48`) |
| VM worker hosting a substrate daemon | mantle (EC2, KubeVirt) | shipped 0.2.0, per-worker VM |
| "generic binary + declared spec + controller" | loom: `agent serve --spec`, `b10x-loom-operator` | shipped for agents on Kubernetes |
| bundle formats | `ess-release-bundle/1`, `ess-runtime/1`, `ess-environment/1` | shipped; target Helm |
| service registry | none; static endpoint maps in `ess-environment/1` | gap |
| durable timers, leases at service level | none (`workflow` lists them as planned) | gap |

## 3. Three layers of a specification

The case study shows what a running service depends on beyond the domain. Sorted by where each
fact belongs:

| layer | says | example from the case study | home |
|---|---|---|---|
| **domain** | what exists, which moves are legal, what each command decides | a call is `Queued → Connecting → Bridged → Ended`; ending an ended call is accepted and changes nothing | ESS, unchanged |
| **mechanism** | how a decision is computed when the domain leaves it open | call score = `rank·0.99 + fifo·0.01`; backoff = `1s·2^n`, cap 30 s, jitter < 500 ms; an unanswered offer is withdrawn after 45 s | overlay + pure modules |
| **run** | what the implementation must guarantee that no single command shows | one writer per account; an agent is in at most one pending offer cluster-wide; outbound connect is at-least-once and the receiver dedups by `seq`; FIFO is by the caller's `queued_at`, not arrival; state survives restart | overlay |

In the case study's specification, every mechanism and run fact above exists only as a YAML comment
citing a source line (verified: comments stripped, no duration, period or score formula remains).
That is the gap this design closes.

## 3a. Semantics in the specification, technicals in the runtime

Operator decision, 2026-11-04: from the application's side a specification states **semantics**;
the **technical** realisation comes from the runtime and is hidden from the application. A
specification never names SQLite, NATS, Redis, Firecracker or an HTTP library. It says what it
needs in its own terms, and the runtime supplies an implementation the environment has.

| the specification says (semantic) | a capability the runtime derives | implementations an environment may have |
|---|---|---|
| an entity outlives a restart | `store.durable` | eventlog over SQLite, PostgreSQL or file |
| an entity exists only while the process runs | `store.ephemeral` | in-memory |
| a guard reads `now` | `clock` | host clock, simulated clock |
| a binding is `periodic`, or a deadline | `timer` | timer wheel rebuilt from the log |
| a component is `reached_by: network` | `ingress.network` | HTTP listener, substrate endpoint |
| a binding crosses to another component | `channel` | in-process queue, TCP between VMs, NATS |
| an outcome is decided `external:` | `external.<cause>` | a named port: HTTP call, named service, a test double |
| a view is `eventual` | `projection` | eventlog projection, in-memory index |

**Capabilities are derived, never authored.** The runtime reads the compiled specification and
lists what it requires; a bundle's author does not write a requirement list, so it cannot drift from
the specification.

**Environment.** Where Spindle runs (OS, arch, substrate backend, a microVM or a laptop) is an
environment, and an environment declares which capabilities it provides and which implementation
backs each one. The same bundle can run on a laptop with `store.durable = sqlite` and
`channel = in-process`, and on three microVMs that each provide the environment `microvm`, with
`channel = tcp`.

**Admission.** Offering a bundle to an environment yields one of:

- admitted, with exactly one implementation bound to every required capability;
- refused, naming every capability the environment lacks.

Several implementations for one capability are chosen by a preference order in the environment,
never by the bundle. This is the domain Spindle specifies about itself: `ess/domains/deployment.yaml`.

What `spindle.deployment` declares, and what stays a runtime rule outside the model:

- **The decision is the admitter's answer, checked by the model.** `DecideAdmission` carries
  `requires`, `bindings` and `missing`, all three answered by admission
  (`spindle_capability::derive` and `admit`); the offer names no capability. A capability bound
  twice is refused first (`bound-twice`). A decision that binds a capability outside `requires`,
  names missing one outside `requires` or one it binds, or leaves a required capability neither
  bound nor missing is refused from the request alone (`not-decided`), whatever the deployment's
  state. A consistent decision on a deployment already decided answers `wrong-state`.
- **The environment provides each binding.** `OfferBundle` refuses an environment nobody declared
  (`unknown-environment`), and `DecideAdmission` reads the deployment's environment.
  `Environment.provides` holds each capability or `prefix.*` key with its implementations
  (`spindle.environment.Provision`), and `DeclareEnvironment` refuses a key listed twice
  (`key-twice`) or one with no implementation (`no-implementation`). A binding is `not-provided`
  when its capability's exact key does not list its implementation, or when it has no exact key
  and `provides` holds no `prefix.*` key at all
  (`crates/spindle-kernel/tests/spindle-kernel/deployment.rs::a_binding_the_environment_does_not_provide_is_not_admitted`).
  Once `provides` holds any `prefix.*` key, no binding whose capability has no exact key is
  guarded, whether or not a prefix key covers it: `laptop.toml` lists `external.*`, so the model
  admits `net.http` bound to `tcp`, which no key of it covers
  (`crates/spindle-kernel/tests/spindle-kernel/adversary_environment.rs::adversary_a_binding_no_key_covers_beside_a_prefix_key_is_left_to_the_runtime`).
  Whether a key covers a capability is a prefix match against a list element, and an ESS 0.90
  string operator compares only with a literal, a view parameter or one command input. The
  runtime decides it: the exact key, else the longest `prefix.*` key that covers the capability
  (`Environment::implementations`). The kernel's admission cases declare the environment expanded
  to the capabilities the bundle requires (`declare_for`), so every binding there is checked by
  its exact key.
- **A refusal names what is missing.** `refused` is eligible only for a consistent decision whose
  `missing` is not empty, and its external cause confirms it; `DeploymentRefused` carries that
  list. A consistent refusal the cause does not confirm is `unconfirmed`. Every invalid answer is
  `AdmissionDecisionInvalid` and changes nothing. The model reads `provides` for `missing` too: a
  refusal naming missing a capability the environment provides by its exact key is
  `missing-provided`
  (`crates/spindle-kernel/tests/spindle-kernel/deployment.rs::a_refusal_naming_a_provided_capability_missing_is_not_refused`),
  so where `provides` holds no `prefix.*` key, a refusal the model takes names exactly the
  required capabilities the environment lacks. A capability named missing that has no exact key
  is never `missing-provided`: once any `prefix.*` key is present, whether the environment lacks
  it is left to the runtime.
  ESS 0.90 synthesises neither the forced `refused` scenario beside a `when_related:` refusal
  over a stored reference (ESS-SYNTH-003, "such a reference is not arranged for an external
  branch") nor `missing-provided` (ESS-SYNTH-003), and an `external:` branch may not carry
  `when_related:` (ESS-COMMAND-004); the kernel tests above decide both.
- **The ranking is declared; taking the first is a runtime rule.** `provides` lists each key's
  implementations most preferred first, as the environment document does. The model holds the
  bindings admission chose, and `spindle_capability::admit` takes the first implementation of
  the key that provides each capability
  (`crates/spindle-kernel/tests/spindle-kernel/deployment.rs::preference_order_is_declared`).
- **`requires` is the admitter's answer, and its value is derived.** ESS cannot compute a list
  from a bundle digest, so `DecideAdmission` takes `requires` from the admitter, which passes
  exactly what `spindle_capability::derive` computes from the bundle's compiled specification;
  the bundle's author never writes it (`requires_is_tied_to_the_bundle`). ESS 0.90 has no actor
  `summary:`, so this is stated on the input and the outcomes. No runtime path issues
  `DecideAdmission` yet; the rule binds the one that will.
- **A stop ends an admitted or running deployment.** `StopDeployment` moves `Admitted` and
  `Running` to `Stopped`: an admitted deployment that never started can be stopped. On an
  `Offered`, `Refused` or `Stopped` deployment it is accepted and changes nothing; it does not
  withdraw an offer, which admission can still decide (`stop_from_admitted_and_offered_is_stated`).

**Overlay: open.** Whether a separate overlay document is needed is undecided (operator,
2026-11-04: "it might have an overlay or not"). The facts in § 3 that are run-level (partition key,
atomicity scope) have two possible homes: an optional overlay, or defaults the runtime applies
(one cell per entity instance; atomicity is one command on one instance). Spindle starts with the
defaults and adds an overlay only when an example cannot run correctly without one.

### Why an overlay and not more ESS

Per operator: an addition goes into ESS only if it helps without the VM use case.

| candidate fact | useful without a runtime? | goes to |
|---|---|---|
| set-level uniqueness ("a matched element cannot be matched again"); ESS refused `unique:` on a view | yes: conformance could check it | ESS (proposal) |
| per-entity deadline ("expires 45 s after it entered `Connecting`") | yes: conformance could drive time and check the move | ESS (proposal) |
| a store two components share | yes: today's boundary spec cannot state the second coupling | ESS (proposal) |
| partition key, ownership, atomicity scope | no | overlay |
| delivery and dedup keys on outbound calls | partly (bindings already carry `delivery:`) | overlay, refining the binding |
| scoring and backoff formulas | no (ESS records "synthesize arbitrary business algorithms" as a non-goal) | mechanism module |
| durability, snapshots, retention | no | overlay |
| latency and throughput budgets | no | overlay |
| key figures of spindle itself (its build, tests, CI, artefacts and fixed workloads), not budgets of an application | yes: types-only, its catalogues and baselines validate against it | `spindle.kpi`, spindle's own specification |
| placement (thread, VM, replica count) | no | deployment document, not the overlay |

The overlay references the domain spec by digest, as `ess-realization/1` and `ess-transport/1`
already do. ESS keeps its boundary rules (`AGENTS.md`: no `ess-ir/2` plan, no generic facet
registry), and the overlay is free to be runtime-specific.

## 4. The running app

```mermaid
flowchart TB
  subgraph app[app = one bundle]
    subgraph c1[component: router<br/>stateful, partition = account]
      p1[cell acct-1<br/>single-threaded loop]
      p2[cell acct-2]
      p3[cell ...]
    end
    subgraph c2[component: ingress<br/>stateless, replicas 2..n]
      h1[HTTP / NATS adapter]
    end
    subgraph c3[component: projections<br/>stateless readers]
      v1[view: queue position]
    end
  end
  h1 -- channel: commands, keyed --> p1
  p1 -- effect: request --> ext[(outbound port:<br/>telephony platform)]
  ext -- reply as message --> p1
  p1 -- log --> log[(event log)]
  log --> v1
```

| unit | meaning | concurrency | declared in |
|---|---|---|---|
| app | components + channels, one deploy | many VMs possible | bundle manifest |
| component | one kind of state machine with one partition key, or stateless | pool of workers | overlay |
| cell | all instances sharing one partition-key value | one deterministic loop; no locks inside | overlay (`partition`) |
| channel | typed queue between components: delivery, order scope, bound, overflow rule | in-process queue or network, same meaning | overlay |
| effect | outbound request, timer, publish | executed after the step commits (outbox) | kernel program |
| timer | durable wake-up addressed to a cell | stored in the cell's log | kernel program |

Concurrency comes from many cells; a cell itself is serial. This is the model of Erlang/OTP
processes, Orleans grains and Restate services, and a Rust runtime can carry it on a thread-per-core
or a work-stealing scheduler. The semantics never depend on placement: two cells on one thread and
two cells in two VMs exchange the same messages with the same guarantees, so placement and replica
counts are a deployment decision changed without touching the spec.

**Reads beside the writer.** One writer per cell does not make reads wait for it. A served `run`
runs every command, event binding delivery, tick and reset on the host's thread, one at a time in
arrival order, and answers each read on a thread of its own beside it: a view read, `GET /api/*`
and `GET /__spindle/*` (§ 11, 2026-11-11). A view is read through its store's reading handle
(`spindle_kernel::Store::reading`): SQLite reads the file on connections of its own under its
write-ahead log on a capped pool of connections, and answers from each entity's resting rows,
folded from one read of its log when it opens and from the events appended since, so a view read
costs the rows of its entity, not the log; the memory store hands out each entity's rows as
one value a write replaces, copying only an entity a read still holds. Either way a read sees the
store as the last write that landed left it, never part of one, and never waits for a command, a
slow external call included; the writer never copies more for a read than the entity it writes or
one chunk of the published events.

**Atomicity across entities.** The hard case in the case study is the match: one step must move a
call and reserve an agent. The overlay names the atomicity scope, and the lowering refuses a kernel
program whose step touches two cells. Two ways to satisfy it:

| option | how | cost |
|---|---|---|
| **A. co-locate** | partition = account, so the call and the agent are in one cell | one account's throughput is one core; simplest; matches how the case study already runs (one actor per account) |
| **B. reserve-then-commit** | the agent cell grants a lease, the call cell commits, the lease is confirmed or expires | scales past one core per account; needs a timeout and a compensation on every step |

Recommendation for a prototype: A. The case study runs A today and its throughput is dominated by
the outbound round trip (case study § 4).

## 5. The kernel program and its instruction set

Not bytecode: a typed, structured program per handler, a tree of the instructions below. A handler
is selected by message type; it runs to completion inside one step; it never blocks.

| group | instruction | meaning |
|---|---|---|
| read | `load(entity, id)` | read one instance from the cell |
| | `scan(index, filter, order, limit)` | ordered read over a cell-local index (views lowered to indexes) |
| decide | `guard(pred) else refuse(error)` | three-valued; `unknown` refuses |
| | `branch [(pred, block)…] otherwise block` | outcome selection, precedence from the ESS selection plan |
| write | `create`, `set`, `move(transition)`, `delete` | checked against the lifecycle and invariants before commit |
| | `emit(event, payload)` | appended to the cell log in the same commit |
| compute | `eval(expr)` | total expression language: ESS predicates plus integer/decimal/duration arithmetic, min/max, clamp |
| | `call_pure(module, fn, args)` | WASM function, no imports, fuel-limited, deterministic; for scoring and ranking |
| | `random(seed_scope)` | deterministic PRNG seeded from (cell, log position), for jitter |
| coordinate | `send(channel, key, msg)` | to another cell or component; delivered after commit |
| | `request(port, req, correlate)` | outbound call through a declared port; the reply, timeout or failure returns as a message |
| | `claim(index, filter, order)` | take the first matching element and mark it taken in the same step: the matching primitive |
| | `lease(target, ttl)` / `release` | option B above |
| time | `timer_set(name, at \| after)`, `timer_cancel(name)` | durable; fires as a message; a re-set replaces |
| | `every(period, handler)` | cell-scoped sweep, lowered to a self-re-arming timer |
| | `now` | the step's clock, fixed per step and recorded in the log |
| identity | `dedup(key, window)` | the second message with the key gets the first reply |

Step semantics:

1. A message arrives at a cell (command, reply, timer, delivered event).
2. The handler runs against the cell state; reads see only the cell.
3. The result is one record: events, state delta, outbox (sends, requests, timer changes),
   the step's `now` and PRNG position.
4. The record is appended durably; then the outbox is executed.
5. A crash between 4 and the outbox replays the outbox from the log; ports are at-least-once and
   the receiver dedups (the overlay names the key).

The instruction set is small enough to implement twice (Rust runtime, and the oracle inside
`ess-conformance`), which is what keeps the simulator and production on one semantics.

### Lowering examples from the case study

| behaviour | lowered to |
|---|---|
| submit a call | `guard(not exists) else refuse(AlreadyQueued)`; `create`; `emit(CallQueued)`; `send(trigger-eval)` |
| match | on `every(1s)` and on availability messages: `claim(available_agents, selection ∈ call.selections, order by score)`; `set(call.agent)`; `move(dispatch)`; `request(platform.connect, {seq, call, agent})`; `timer_set(offer-timeout, after 45s)` |
| offer not answered | `timer(offer-timeout)` → `move(requeue)`; `release(agent)` |
| connect failed, transient | `eval(backoff = min(1s·2^n, 30s) + random(0..500ms))`; `timer_set(retry, after backoff)` |
| backend reports bridged | `dedup(call, seq)`; `move(bridge)`; `timer_cancel(offer-timeout)` |
| hang-up | `move(end)`; `emit(CallEnded)`; idempotent: `guard(state != Ended) else accept` |
| agent available again | inbound status message → `set(agent.line_status)`; availability recomputed by `eval`; no timer (the platform owns wrap-up) |

Things the case study does that this set cannot express without a new instruction: a 60 s pass
that reads another system's database and repairs state from it. That is the "shared store" item in
§ 3; in the runtime it becomes a `request(port: platform-db, query)` on `every(60s)` and the diff is
applied by `eval` + `set`. It is expressible, but only as an explicit port, which is the point.

## 6. Runtime architecture

```mermaid
flowchart LR
  subgraph vm[microVM or confined workload]
    I[ingress adapters<br/>ess-http/1, ess-transport] --> Rt[router:<br/>partition key → cell owner]
    Rt --> X[cell executors<br/>thread per core]
    X --> J[(cell log + snapshots<br/>eventlog)]
    X --> T[timer wheel<br/>rebuilt from log]
    X --> OB[outbox executor]
    OB --> P[ports: HTTP, NATS, DB<br/>via substrate egress]
    J --> PR[projections → views]
  end
  CP[control plane:<br/>deploy, ownership, drain, migrate] --> Rt
  REG[(registry:<br/>component → endpoints, digests)] --- CP
```

- **Ownership.** A cell has exactly one live owner. Ownership is a lease in the control plane,
  fenced by log position: the new owner replays to the fence before taking traffic. The case study
  shows what happens without fencing (every replica owns every shard; double connects possible).
  The first piece is built for a component's PostgreSQL tables: one lease per component with a
  fencing token checked inside each write's transaction, one leader and standbys (§ 11,
  `story:several-writers-one-postgres`); cells and a control-plane lease are still to come.
- **Durability.** One log per cell (or per component with cell id in the record); snapshot every N
  records; snapshots are caches and can be dropped.
- **Timers** live in the log as records; the in-memory wheel is rebuilt on replay.
- **Ports** are the only I/O. Each is declared in the overlay with protocol, delivery, dedup key,
  timeout, and the substrate egress aperture it needs. A bundle that uses an undeclared port does
  not load.
- **Views** are projections over the log, with the consistency the ESS view declares
  (`read_your_writes` reads through the owning cell; `eventual` reads the projection).

## 7. Deploy

| step | what happens | refuses when |
|---|---|---|
| 1. bundle | `tar.gz`: ESS sources, overlay, mechanism `.wasm`, compiled kernel program, manifest (digests, ESS version, kernel-program format version, runtime ABI, ports, egress, stores) | a digest does not match the sources |
| 2. upload | deploy service stores it by digest | a format version the runtime does not read |
| 3. verify | recompile and compare digests; run the ESS conformance suite against the kernel program in the simulator; run the overlay's run-level checks (uniqueness, ownership) under simulated faults | a scenario fails, a run-level check fails |
| 4. diff | `ess verify diff` against the running revision; classify each change as compatible, needs state migration, or breaking | breaking without a migration in the bundle |
| 5. place | provision VM or confined workload through substrate; register endpoints | a capability is missing (ingress, KVM) |
| 6. cut over | per cell: drain, fence, new revision replays (with migration), takes traffic | replay fails; then the old revision keeps the cell |
| 7. rollback | re-fence to the old revision while the new log suffix is compatible | the new revision wrote events the old one cannot read |

State migration is the part with no existing design (`ess-capabilities.md` § 6: `DataMigration`
is historical and unimplemented). A live call router cannot be redeployed by "stop, start".

## 8. Can a Rust VM carry an async, high-throughput service?

Yes, with these conditions (design reasoning, not measured):

- **Interpretation cost.** A step is a few dozen instructions over in-memory state. In the case
  study, the reimplementation's own README reports a matcher hot path at p50 ≈ 180 µs and an
  end-to-end connect of about 150 ms dominated by the platform round trip (claims from that README,
  not measured here). An interpreter adding microseconds per step is not the bottleneck there.
- **Hot computation** (scoring over many candidates) runs in `call_pure` WASM or, later, as a
  native built-in named in the overlay, not as interpreted expressions.
- **Back-pressure** is a channel property in the overlay (bound, overflow: block, shed, or refuse
  the command), so overload behaviour is part of the spec and testable in the simulator.
- **Determinism and async coexist** because every await is outside the step: a request is an
  effect, its reply is the next message.

## 9. Q1 in brief: replicate from specs alone

The full analysis is kept outside this repository. What it shows:

| class of fact | in the spec today | clean-room result |
|---|---|---|
| lifecycles, commands, outcomes, idempotent edge cases | typed | reproduced; conformance holds them |
| timers, backoff, scoring formula | YAML comments only | lost if comments count as docs; guessed otherwise |
| second coupling (direct reads/writes of another system's DB) | stated as unmodellable | service cannot cold-start |
| cluster ownership, dedup, durability, wire formats of the log | absent | invented; behaviour under failover unknown |

The domain spec is enough to reproduce the contract and the edge cases written as outcomes. It is
not enough to reproduce a service that behaves the same: every fact that decides *which* agent,
*when*, and *what happens on failure* is mechanism or run level.

## 10. Q2 in brief: does the logic lower to a generic instruction set?

Yes for every step of the traced slice (§ 5 table), with two conditions:

1. `claim` (atomic take from an ordered index) and durable timers are first-class instructions.
   Without them the matcher and the offer timeout are not expressible.
2. Scoring is a pure module. The case study's scoring formula and tie-breaker have already diverged
   once between two implementations written from the same code; a pure module is one copy for all.

No step needed a general-purpose loop over unbounded data inside a handler; the sweeps are timers
plus bounded `scan`.

## 11. Decisions and open questions

Decided by the operator, 2026-11-04:

| decision | consequence |
|---|---|
| its own repository, `beyond10x/spindle`; binary `b10x-spindle` | ESS gets at most the three proposals in § 3 |
| guards are ESS's: `ess_primitives::predicate::Predicate`, compiled by `ess-compiler` | no second guard dialect; Spindle depends on ESS crates at a released tag |
| application specs carry semantics only; technicals come from the runtime (§ 3a) | capabilities are derived from the spec; environments bind implementations |
| service-sdk is out of scope | not read, not depended on |
| an overlay may or may not exist | defaults first (§ 3a) |
| Spindle itself is specified in ESS and planned in AEP | `ess/`, `.engineering/planning/` |
| showcase: a two-player paddle-and-ball game, three components, each in its own microVM, talking over channels | `examples/rally` (§ 13) |
| HTTP ingress (2026-11-05): ESS's published contract, everywhere: routes where `ess generate --kind openapi` publishes them, ESS's derived routes or, with an `ess-http/1` binding compiled by ESS, its method, path, path variables and status per outcome, derived routes for what it does not name; no route of Spindle's own | `crates/spindle-ingress`; a command answers ESS's envelope `{outcome, published, error?, payload?}`, a view the `{rows}` ESS projects; request refusals as ESS's server makes them (400, 404, 405, 411, 413); `http-loopback` only |
| unmet binding input (2026-11-05): an event binding whose input the event does not fill (a required field absent, or a value carried across a declared conversion that is no value of the input's type, or a payload condition that decides Unknown, row below) invokes nothing; the event's other bindings still run, and the binding is reported as a command that did not execute | ESS 0.86.0's interpreter calls this an unmet input obligation only for an `on_refusal` binding and answers every other one unsupported (`interpret/bindings.rs`), so ESS defines no result; Spindle has already committed the command that published the event, so it neither undoes that nor stops its siblings. `spindle_channel::Unmet`, `Report::failed` with `Cause::Delivered` |
| a binding's payload condition (2026-11-10): `when.where` is decided on the event's payload before the input is mapped, by ESS's own evaluator (`ConditionPlan::evaluate`). True invokes; False skips that binding and reports nothing; Unknown (a comparison that reads an absent or `null` Optional field) invokes nothing and is reported as unmet binding input, as above | ESS 0.90.0's interpreter skips on False and calls Unknown an unmet obligation that invokes nothing, then answers the publishing command unsupported once its siblings have run (`interpret/bindings.rs`, `holds`); Spindle has already committed that command, so it reports the binding instead. `spindle_channel::Route::holds`, `MappingError::Undecided` |
| an awaited system step (2026-11-28, D1 A, D2 A, D3 A, `story:conform-awaits-system-steps`): `HostTarget` answers `await_outcome` by issuing the command, every grant of which is a `system: true` actor, into the scenario's host as the first such actor by name, the inputs its system decides chosen in ESS's interpreter's order (the instance; a stated value alone; else absent first for an `Optional`, then the held rows a `when_related:` guard reads through the input, or one minted value), and commits the first combination that takes an accepting branch or the external one the scenario forced; a refused combination commits nothing | where combinations take different accepting branches, ESS 0.99.2's interpreter answers unsupported (`interpret/await_outcome.rs`, `chosen`), having tried each on a copy of its store; Spindle commits the first in that order, as trying each would need a copy of the host's stores that it does not keep. Nothing reached answers nothing issued at once, held for the whole declared bound as the interpreter's logical clock holds it, since nothing in the host issues such a command unasked; a model with a periodic binding answers unsupported there, as the interpreter does. A minted input is drawn from a counter of the target's that an await reaching nothing leaves unchanged, so asking again answers the same; the interpreter's counter also counts each value the scenario's commands generated, which the host mints from its own seed, so a minted input can differ from the interpreter's; parked as `story:await-mints-count-generated-values`. `conform`, `run --scenario`, `spindle_conformance::HostTarget` |
| refused bound command (2026-11-26): a command an event binding invoked that was refused on its last attempt, by an outcome that declares an error or by the kernel, is listed in the record of the request that led to it (`refused_bound`, `spindle.observe.RefusedBound`: binding, component, command, `caused_by`, the outcome and its error or the kernel's error kind, attempts, and `"committed": "unknown"` where the kernel's `store` rejection is a commit whose outcome its store could not say, so the command may have been written (`Failed::unknown`; 2026-11-29, `story:refused-bound-marks-an-unknown-commit`); no error field value) and counted as `spindle_bound_refusals_total{binding, command, refusal}`; the event log stays the events ESS commits, and the request log stays `spindle-requests/1` | ESS defines no observable result for a refused bound command; a consumer counts refused reactions per request. `caused_by` is the command whose publish staged the envelope in this host (`spindle_channel::Sender::next_delivery`, `Failed::caused_by`, `RefusedCommand::caused_by`); an envelope from another process of a split run has none. Not recorded: a refusal in another process of a split run, a timer-fired command's, and an outcome's refusal before a runaway (`HostError::Runaway` carries only `failed`, so the kernel's rejections before it are listed) |
| dead letters (2026-11-27, `story:dead-letters-kept-and-replayed`, option A of `story:event-egress-and-dead-letters`): a command an event binding or a periodic binding invoked whose last attempt was refused or did not execute, and that its binding did not escalate (with `--drop-retries` too; a binding whose input was unmet ran no attempt and keeps none), is kept by the store of the component that accepts it, with its binding, event, command, input, outcome, error and attempts, and marked unknown where its last attempt's commit outcome is unknown (`DeadLetter::unknown`, listed as `"committed": "unknown"`; `story:unknown-commit-in-seed-and-retries`), in a reserved stream of that store's log (`spindle:log` `dead-letters`), on SQLite and PostgreSQL alike; the memory store keeps it in memory. `GET /api/dead-letters` lists each without a value of its input (`spindle.observe.DeadLetters`), and `POST /api/dead-letters/replay` (`spindle.console.Replay`) runs it once, both console routes answered on the host's thread | The reserved stream is no event: `GET /api/events`, `Store::events_after` and every reader of the feed skip it, as they skip the reset and mark streams. A replay appends a replay mark before it runs the command, so a letter is replayed at most once, after a restart too; it runs without the retries or the escalation of its binding, attributed to its binding as the first run was, and a refused or failed replay is kept as a new dead letter, one whose commit outcome is unknown marked so and answered `"result": "unknown"`. A reset forgets the dead letters with the events (`Store::forget_events`), and the empty store that replaces a store in memory or SQLite continues its ids (`Store::continue_dead_letter_ids`, a `spindle.dead-letter-ids-continued` event in the stream), so a replay naming a forgotten id answers 404; a store the host was given keeps its stream and its ids. `state move` copies the stream with the rest of the file, and tables holding only it are not empty to the move. Kept where the host runs the command (`Host::attempt`): a served run, and a component of a run split over processes in its own store; `run` on stdin fires its bindings without the host and keeps none, and a store that keeps no dead letter (the browser's) refuses to keep one, which a served run logs as dropped with the store's reason (`Failed::not_kept`). The replay answers its own run, taken before anything else settles (`Host::replayed`), never an envelope a peer process sent meanwhile |
| fixed caller (2026-11-06): a test-backend switch, not authentication. `run` serving HTTP takes `--fixed-actor <actor>` with `--fixed-caller <JSON object>`, opt-in only, no default; every command a request names is then sent as that actor and caller, so a command that reads its caller is served | the request proves nothing about who sends it; the switch exists so a browser suite can drive a specification in memory. The actor and caller are bound against the model before listening (an undeclared actor, an undeclared attribute or a required one left out exits 1, naming it) and printed on stderr before the first request, the actor and the names of its attributes, never their values. The grant check still runs on every command: one the fixed actor's `may:` does not name answers ESS's standard `403 {"refused": "not granted", "actor"}`, and nothing is written; so does a read-granted view (`x-ess-may-read`) the fixed actor may not read, before reading. Without the switch a command that reads its caller stays `501`. `--fixed-actor` may be given more than once, the n-th `--fixed-caller` the n-th actor's (one actor alone may leave it out; an actor given twice exits 1), so one run can back screens spanning several actors' domains: each command is sent as the first fixed actor whose `may:` names it, a read-granted view read as the first that may read it, and an operation none may run answers the standard 403 naming the first given; each actor is printed on stderr in order. `spindle_ingress::Caller`, `Surface::fixing_caller`, `Surface::fixing_callers` |
| external cause bound to an HTTP call (2026-11-10), where the environment declares it: `spindle-environment/1` is extended in place with optional `[http.<name>]` tables (`method`, `url`, `timeout_ms`, `secret_env`), and an `external.<command>.<outcome>` key of `provides` whose admitted implementation is `<name>` is answered by that call | a document without `[http]` parses and serialises as before, so no `Environment::parse` caller changes; a table no `external.` key lists, one a non-`external.` key lists, a `timeout_ms` outside 1 to 30000, a `url` carrying userinfo (`user:password@`, refused naming the table, the URL never printed) or a `secret_env` that is not a variable name is refused at parse. An implementation that names no table keeps today's answers (request line, `--decisions`, `--answer-default`, a world's table). `spindle_capability::Environment::http` |
| the request payload of such a call (2026-11-10): ESS 0.90 declares no construct for it (`external:` carries one cause phrase, `ess-http/1` binds inbound routes, `ess-transport` events), so Spindle sends its own `spindle-external/1` JSON body: `format`, `capability`, `command`, `outcome`, `cause` and the command's `input` as the kernel asks the cause (`spindle_kernel::External`) | one request per cause the kernel asks, at most once per command run (the kernel keeps each answer for the run); a `2xx` reply `{"holds": true \| false}` answers it and the outcome it selects is committed; a reply body is read up to 64 KiB (`calls::REPLY_LIMIT`); a timeout, a transport failure, another status, a longer or another body answers nothing and the command fails `undecided`, changing nothing (`501` when served). Revisit if ESS adds an outbound payload construct |
| where the HTTP call is made (2026-11-10): in `spindle-cli` (`calls.rs`, hyper's client on a current-thread tokio runtime, already in the lock), as one more `Decider` laid over `run`'s | `spindle-host` and `spindle-capability` compile into the browser worker (`spindle-wasm`) and get no HTTP client; the kernel is unchanged. `run` asks the call in both modes: a stdin line's cause before its own `external` object, a served request's before the world's table and `--decisions`; a served run whose every external cause is bound to a call needs neither `--decisions` nor `--answer-default`. `http://` only; `Host` is the URL's `host[:port]`. A call blocks the caller's thread until its reply or its timeout: served, that is the one thread that runs every command, so every other request waits behind it, at most `timeout_ms`, which the document bounds at 30 s. Under `--observe` the observed decider answers through the calls too: a cause a call answers is listed in the request's `externals` and counted in `spindle_external_causes_total` with the source `call` (`spindle.observe.AnswerSource`), and one whose call failed as `unanswered`, as any cause a `501` leaves. `--scenario`, `conform`, `play` and the Service Worker do not call |
| a secret by reference (2026-11-10): `secret_env` names an environment variable, read once when `run` starts and sent as `Authorization: Bearer <value>` | no document holds the secret, and no message prints it; an unset variable exits 1 before the first request, naming the variable and the call |
| published events posted to a webhook (2026-11-27, `story:event-egress-webhook`, option A of `story:event-egress-and-dead-letters`): an `[egress]` table of `spindle-environment/1` maps a qualified event to an `[http.<name>]` call of the same document, method `POST`, reusing its URL, timeout, secret and `ca_file` rules; a served `run` posts each such event as one `spindle-egress/2` JSON body (`format`, `event`, `component`, `log`, `position`, `fields`; `log` is the store's event log id, `Reading::events_id`, which changes when a reset creates a SQLite file again and its positions start over, so `component`, `log` and `position` name one event), over the TLS client `calls.rs` already holds, no broker client and no new dependency | at least once, in commit order per component store: one lane per component and call, on a thread of its own, reads the component's committed events through a reading handle (`Store::reading`, `Reading::events_placed_after`, each event posted at its own store position) and retries a non-`2xx` or failed post with a pause that doubles up to 5 s, without end, holding back that store's later events. The cursor, the position of the last write whose bound events were answered `2xx`, is a reserved `spindle:log` stream `egress:<call>` of the component's own log (`Store::egress_position`, `Store::egress_posted`), one code path for SQLite and PostgreSQL, no change to `migrate`, written only on the run's thread between two exchanges and as the run ends; `groups_after` skips it, so it is no published event. A restart posts the events after it; one answered just before a SIGKILL is posted again. An egress from a component kept in `memory`, or naming an event no component publishes, exits 3 at start. A broker can sit behind a webhook relay. The run opens a second handle on each egress component's store for the lanes and the cursor (on PostgreSQL a pool of its own of `database_pool` connections, not counted in `database_connections`). Not decided: whether `play --component` and `deploy` post too, whether `state move` should drop the cursor streams it copies, and whether a reset should move a cursor; a reset stops the lanes and starts them on the emptied stores |
| how an HTTP caller proves its actor and attributes (2026-11-10, `architecture-decision-record:http-caller-proof`, option A): through one request header that a proxy in front of the ingress sets once it has authenticated the request. `run` serving HTTP reads it only with `--trusted-caller-header <name>`, opt-in, no default name; its value is one JSON object, `{"actor": "<qualified actor>", "caller": {"<attribute>": <value>}}`, `caller` left out for an actor with no attribute, bound against the model per request as `--fixed-caller` is bound at start; a value that names any member twice, at any depth and under any spelling of its name, proves no caller. The proxy is trusted explicitly by a shared secret: `--trusted-caller-secret <file>` is required with the header option, read once at start (one trailing newline dropped; a file that cannot be read, is empty, or holds anything but visible ASCII exits 1), and the proxy presents it on every request in the fixed header `Spindle-Proxy-Secret`, compared in time that depends only on the lengths; a request whose secret is missing, wrong or given more than once is refused as one without a caller, whatever its caller header holds. Trust by source address waits for `story:ingress-bind-address`, since the listener binds 127.0.0.1 alone | the proxy authenticates, not Spindle: the caller header is trusted only beside the secret, so the ingress must be reachable only through that proxy, and the proxy must remove both headers from every client request before it sets its own; the startup line names the secret's file, never its value. A command that reads its caller runs for the caller the request proves, and a read-granted view (`x-ess-may-read`) is read as it, the grant check unchanged. Fail closed: a request for a command or view without the header, with it more than once, or with a value that is not such an object, names an actor the model does not declare or a caller that is not one of that actor's, answers ESS's standard refusal for a request authenticated as no caller, `403 {"refused": "not granted", "actor": null}`, before the request is run, and nothing is written; no default caller is taken. The console routes (`/api/*`) and `/__spindle/*` serve operator tooling behind the proxy: on such a run each requires the proxy's secret, checked the same way, and not the caller header; without it, or with another, it answers the same `403`, doing nothing (a reset loads no world and empties nothing). Neither header's value is printed. With `--fixed-actor` the run exits 1; without the option a command that reads its caller stays `501`, the header ignored. B (OIDC tokens checked in Spindle) and C (client certificates) stay possible as other sources of the same caller. `Surface::proving_callers`, `Surface::SECRET_HEADER`, `Caller::proven`, `Route::proves` |
| a caller proven by a signed token Spindle verifies itself (2026-11-27, `architecture-decision-record:http-caller-proof` option B taken beside A, `story:verified-caller-token`): `run --caller-token <file>` names a TOML mapping (`issuer`, `audience`, `jwks`, optional `ca_file`, `algorithms`, `leeway_seconds`, `refresh_seconds`, `[actor] claim` with `[actor.values]`, `[attributes."<actor>"]`); each request's `Authorization: Bearer <JWT>` is verified against the issuer's key set, its `kid` naming a key of the algorithm's family, and its `iss`, `aud` and `exp`, then its claims are mapped to an actor and attributes and bound against the model as a proxy's header is. One caller source per run: with `--trusted-caller-header` or `--fixed-actor` it exits 1 (D2 A). Off loopback the token takes the place of the proxy's header and secret and is served only over the listener's TLS; without `--tls-cert` and `--tls-key` it exits 2 (D3 B). The console routes are off and `--console on` exits 2; under `/__spindle/` only `live`, `ready` and `seed` answer without a token (D4 B), and the others need a token whose claims map to a caller the model binds, `403` otherwise and unrecorded (corrections F2, G1). A mapping naming an actor or an attribute the specification does not declare (F3), or leaving a required attribute of a mapped actor unmapped (G3), exits 1 before listening. The key set is fetched before listening (exit 1 when it cannot be) and every `refresh_seconds`, 300 by default; a failed refresh keeps the last set and writes one warning (D5 A), while a refresh answered with a JWKS replaces the set, one that lists no usable key too, so an issuer that removes its last key revokes it (F1). `jsonwebtoken` 9.3.1 without default features, on the `ring` and `base64` already in the lock (D1 A) | the verification lives in `spindle-cli` (`token.rs`), never in `spindle-ingress`, which holds a dependency-free `CallerToken` trait (`Surface::verifying_tokens`), so the browser and Node builds compile no token library. A request without a token, or with one that does not verify (expired, another issuer or audience, an unknown key, a signature that does not verify, `alg: none`, a symmetric algorithm), answers `401` with `WWW-Authenticate: Bearer` before anything of it is read, and is neither recorded nor counted (D7 A); a verified token whose claims map to no caller of the model answers `403` "not granted" naming no actor. The key set fetch is an outbound connection the run makes on its own, `https://` verified against the platform's roots or `ca_file`, `http://` only to loopback. No token or claim is printed |
| one front ingress for a split run (2026-11-30, the owner's acceptance of `story:front-ingress`, D2 A recorded in `architecture-decision-record:http-caller-proof`): `run --front` runs no component and serves every command and view route of the components reached over the network, each forwarded to the process whose surface carries it at `SPINDLE_INGRESS_OF_<COMPONENT>` with the token of the setting `ingress_token` (D1 A); the front is a caller source: it proves the caller with a served run's own sources and checks it and the grant before it forwards (D3 A), and sends the caller in `Spindle-Caller` beside the secret of `--front-secret` in `Spindle-Proxy-Secret`, which a component started with `--trusted-caller-header Spindle-Caller --trusted-caller-secret <FILE>` trusts only together (D2 A); the answer is the component's status and body bytes, `503` `committed: false` where no connection is made and `502` `committed: "unknown"` where the request was written and no answer came (D5 A), and `502` naming the front's limit of 16 MiB where the answer's body is over it, `committed: false` for a view; `run --component` refuses `--trusted-caller-secret-header` (exit 2), since the front sends its secret in `Spindle-Proxy-Secret` only; `GET /api/model` and `GET /api/served` are answered by the front and every other console route `501` (D4 A); every flag that needs a host in the process exits 2 with `--front` (D8 A) | the forwarder is in `spindle-cli` (`front.rs`, hyper's client already in the lock), so `spindle-ingress`, which the browser and Node builds compile, keeps a server-only hyper (D7 A); each forward runs on a thread of its own, bounded by the listener's connection cap, so a slow component holds no other's request (D6 A). Both mismatches fail closed: a proving component behind a front that sends no caller answers `403`, and a plain component behind a proving front answers a command that reads its caller `501`, the grant already checked. Gathering `/api/events` and resetting through the front, `--http` at the front and `deploy` launching one are not part of this decision |
| reads beside the writer (2026-11-11, `story:concurrent-reads`): a served `run` answers every read on a thread of its own beside the host's thread: a view whose owning store gives a reading handle (`Store::reading`, `spindle_host::Reader`), `GET /api/model`, `GET /api/events`, `GET /__spindle/metrics` and `GET /__spindle/topology`; `GET /__spindle/requests` and `GET /__spindle/ui` were already answered by the listener itself. Every command, `POST /api/reset`, binding delivery and tick stays on the host's thread, one at a time in arrival order. A view reads its store as the last write that landed left it: the memory store keeps its rows as one value a write replaces (copied only while a read still holds it), SQLite reads the file on connections of its own under its write-ahead log, and a reset hands readers the emptied stores only once every store is emptied and its world loaded | a read never waits for a command, a slow external call included, nor for another read, and the writer never waits for a read; the caller is proven and the grants checked on the read path exactly as on the host's thread. A store without a reading handle (the browser's IndexedDB store) is still read on the host's thread; a PostgreSQL store reads beside it by giving one. Measured on a served `run` whose command held the writer for 2 s: a view read and `GET /api/model` 2.0 s at the median before, 2.7 ms to 5.4 ms after |
| a read of another component's entity (2026-11-26, D1 A, `story:cross-component-related-reads`): the kernel's admission checks take the set of components the store a command runs on reaches (`spindle_kernel::takes_reaching`, `runs_reaching`, `execute_reaching`; `takes`, `runs`, `execute_refusing` and `execute_as` reach the running component's store alone), and `Host::execute` hands the kernel a store that reads each entity another component of the host owns from that component's store and writes only the running component's | a value, a `when_related:` guard and a row set over such an entity answer what ESS's interpreter answers where both components run in one process: `run` reading stdin (one store holds every component's rows) and a served `run` reach every component, `admit` every component or the one `--component`, `play --component` and `Host::component` one, so a split run keeps the refusal by name. A write decided on a scan of another component's entity is checked against that entity's version in its owner's store just before the running component's store commits: two steps that no other write comes between while this host is the only writer of the owner's store: a memory store, a SQLite state directory, which `run` locks, and PostgreSQL tables, which a served `run` given `database_lease` writes only under their lease (next row). A served `run` on PostgreSQL without `database_lease` takes no lease, so two such processes writing one PostgreSQL owner store can keep a stale cross-component decision: a write of the owner's entity landing between the check and the running component's commit is not seen. A write of another component's entity, an `affects:` entry, a subject (`creates:`, `updates:`, `moves:`, `deletes:`, `preserves:`) or the rows an outcome changes (`instances:`), is refused by name in every run (D2 A): the kernel writes only the running component's store, where no read of that entity looks |
| a view that reads another process's store (2026-12-01, D1 A, D2 A, D3 B, `story:cross-component-view-refused`): a view whose source, or an entity a reference names (a related field, a filter path), is owned by a component the host does not run is refused by name in the host, before any row is read: `unsupported: view <view> reads <entity>, owned by component <component>, which runs in another process` (`Host::list_with`, `Host::view`, `Reader::list_with`); `spindle_host::reads_reaching` makes the same check for a surface made `Surface::reaching`, the route's own component counted as reached | the answer no longer depends on the rows: an empty store, a grant on no resource and one naming a resource no store here holds all answer the `501`. `run --component` (its surface reaching the component alone) prints one `not served` line per such view before it listens and serves its other routes; `admit --component` prints the same; `run --front` builds its surface reaching each route's own component alone, so it prints the lines, lists the view `"served": false` in `GET /api/served`, and still forwards the read and relays the component's `501`, so the text is built in one place. One process (`run` reading stdin, a served `run`, `Host::new`, the embedded and browser hosts, `spindle-control`, which keeps `Surface::new`) reads every view as before. A view read across processes, a join, is not provided |
| several `run` processes on one PostgreSQL store (2026-11-27, `story:several-writers-one-postgres`, option A): one leads and the others stand by. Each component's tables hold a lease row (`<prefix>_p_lease`, an eventlog read model driven inline, created by `store migrate`) with a token, the holder's database session and an end judged by the database's clock; a process takes every component's lease in name order through one connection of its own and leads once it holds them all, renewing them every fifth of `database_lease`. Leases apply only where `database_lease` is set (2026-11-27, D9 C): without it a run takes no lease and opens no connection for one, and two processes on one store both write, so replicas must set it. The lease connection is one of the serving role's beyond components x `database_pool`, so the role's `CONNECTION LIMIT` must leave room for it, where eventlog admits at most components x `database_pool` | the store has one writer, as before: a process standing by binds its listener, answers `GET /__spindle/live` `200`, `GET /__spindle/ready` `503` with `standby: true` and every other request `503`, and opens no store; once it takes the leases it opens the stores, builds the host and serves. The seed is decided from a record of its progress in the store (2026-11-28, `story:seed-under-a-lease`, replacing D5 A, which ran it only under each lease's first token): the row `seed` of the first component's lease table, `{"digest", "done", "rejected"}` as `seed.json` holds it, written by the lease thread on the lease connection only while the lease row names that process's token and session (D3 A, D4 A). Every leading process decides from it whatever token it took, as a `--state` run decides from `seed.json`; a store with rows and no record is taken as seeded and gets a complete record (D5 B); another file exits 1 before the run serves a request, also after a takeover (D7 A); resets write and remove it as they do `seed.json` (D6 A). Where no current component's lease table holds a record, the start lists the schema's lease tables of no current component by table name with one `pg_tables` query and reads those holding a `lease` row, so the record of a component a later release removed is found; the next write moves it under the first component's lease and the old table's own, which the mover takes and releases, and leaves it while another process holds that lease; one schema holds one leased deployment (2026-11-28, `story:seed-record-after-a-component-is-removed`, D1 A, D2 A, D3 A). Without `database_lease` nothing is recorded and every start sends the whole seed (D1 A). A standby's ask that waits out its lock or statement timeout, behind a leader's write holding the lease row, reads the lease as held. `database_lease` is from 1 to 86400 s. A lease is free once its end passed or the session that holds it ended (a killed process's), and taking it moves the token on. Every store a process opens under its lease runs a guard inside each write's own append transaction (eventlog's `append_group_guarded`, reading the lease row locked through `get_for_update`), so a write lands only while the row still names this process's token: a leader paused past its lease lands nothing once it resumes, and a leader whose last renewal began two thirds of a lease ago or longer confirms its leases before it runs a request; one that finds its lease taken answers the request it took and those queued `503` and exits 1 for its supervisor to restart it. A clean exit releases the leases. Not covered: every replica writing (option B), a lease over a connection pooler that moves sessions between clients (a holder's session then reads ended, so a standby takes over and the leader is fenced and exits), and SQLite, whose state directory stays locked to one process |

Runtime defaults, 2026-11-05:

| default | consequence |
|---|---|
| `on_failure: retry` (no `retry:` bound) makes at most 5 attempts per envelope: the first and four retries, each run at once on the host's thread, with no backoff (`spindle_host::RETRY_ATTEMPTS`) | ESS bounds no unbounded retry; a refused attempt and one the kernel does not execute are both retried, except an attempt whose store could not say whether its commit landed (`StoreError::Unknown`, a PostgreSQL commit whose deadline fired after COMMIT was sent): it may have been written, so it is not retried, counts as no exhausted retry, and is kept as a dead letter marked `"committed": "unknown"` (2026-11-28, `story:unknown-commit-in-seed-and-retries`, D1 A); an escalating policy still escalates it (D4 A). The next envelope runs only once the retry has settled, so a retry never reorders later events. The last failure is reported once, with its attempt count, and never run again. `binding.<binding>.attempted` counts every attempt and `binding.<binding>.exhausted` every invocation given up, on the component that invokes. `--drop-retries` stays as an explicit opt-out that runs such a binding as `drop`; A policy chosen per refusal (`on_failure: {drop: [...], retry: {except: [...]}}`, compiled to `on_refusal`) is answered after every attempt by that attempt's refusal, or its fallback for a failure with no declared outcome, through ESS's `ResolvedRefusalPolicy::select` (`spindle_channel::Route::answer`): `drop` ends the occurrence at once, `retry` goes on within the same 5 attempts in all, whichever refusals answered them, and `escalate` ends it as the next row says. A bounded `retry:`, universal or in `on_refusal`, stays refused by name. A peer's frame does not set the policy: the receiving host retries what its own routes say. The runtime keeps giving up after 5; only the conformance target (`HostTarget`, `run --scenario`, `conform`) answers a step whose retry gave up as unsupported, as ESS's interpreter does ("unbounded retry exceeded the finite execution budget") |
| `on_failure: escalate`, universal (`on_failure: {escalate: {emits: <event>}}`) or chosen per refusal (`escalate: {emits: <event>, outcomes: [...]}` beside `drop:` and `retry:`) (2026-11-27, `story:binding-failure-escalates`) | An attempt the policy answers with `escalate` ends the occurrence: the command is not invoked again, and the component that ran it publishes the escalation event once through its sender (`spindle_channel::Route::escalate`, `spindle_host::Escalated`). Its payload is each field of the event the command's input holds; an optional field the input lacks is left out, and a required one it lacks publishes nothing and reports the escalation `unmet` (ESS's interpreter fills a placeholder there; a runtime does not). The event is dispatched to the bindings that listen for it like any event the component publishes. A binding whose command's component does not publish its escalation event is refused at start, naming the binding, the event and the component. An escalation event goes to the outbox, is not in the event history, and is lost if the process stops before it is delivered: it is not written to the component's store, which would change the stored format. `--drop-retries` turns retry entries into drop and keeps every escalation |

Open:

| question | default |
|---|---|
| does the kernel program extend `entity-core` or stand alone | stand alone at first, with ESS `Predicate` for guards; revisit once the instruction set settles |
| arithmetic beyond `increment:` | `{expr: …}` in `sets:` and an event's `payload:` (ess/27) is computed by ESS's own evaluator over `input.` and `subject.`, as ESS's interpreter computes it (`story:kernel-value-expressions`); one in an error's fields stays refused, as the interpreter computes none there. Guards keep `Predicate`, with no arithmetic; the `rally` example is written on an integer grid with `increment: 1` / `-1` |
| AppSpec above ESS | deferred: the measured gaps are below ESS, not above |
| whether a Service Worker serves the console routes (`ingress.network` bound to `service-worker`, `spindle-wasm`) | served, as on `http-loopback`: a Service Worker is reached only by the pages of its own origin, the reach the loopback address gives the listener; a reset that carries a world is refused there, and a reset removes every instance of each IndexedDB store rather than replacing it |
| substrate gaps (ingress, workload/endpoint, Firecracker) | M0–M2 run as host processes; microVMs once substrate's Firecracker driver exists or with a local Firecracker launcher |

## 12. Milestones (simplest path first)

| # | deliverable | proves |
|---|---|---|
| M0 | load and compile an ESS spec; derive its capabilities; admit it against an environment; run commands on one thread with in-memory and SQLite eventlog stores; `b10x-spindle check`, `admit`, `run` | spec → load → admit → serve, no codegen |
| M1 | bindings between components over channels (in-process, then TCP); periodic bindings on a durable timer; `external:` through named ports | timers and effects in one semantics |
| M2 | `examples/rally` as three processes on one host | the showcase, before VMs |
| M3 | each component of `rally` in its own microVM, channels over the VM network | "three things deployed, each in one Firecracker" |
| M4 | bundle (`tar.gz` + manifest), deploy service, registry | "upload = deploy" |
| M5 | cells across threads; ownership leases with fencing (a component's PostgreSQL tables: built, § 11); snapshots | concurrency and HA semantics |

## 13. Showcase: `rally`

An original two-player paddle-and-ball game, written as an ESS system of three components. It is
our own design (rules, names, look); it borrows only the genre.

| component | owns | does |
|---|---|---|
| `rally-table` | the match: ball position and direction on a grid, both paddles, score, serve, winner | on each `Tick` (periodic binding) moves the ball one cell diagonally, serves it or turns it; bounces off walls and paddles; a ball past a paddle is a point; first to a target score wins |
| `rally-player-west` | one player: a copy of its paddle row and of the ball | on `BallMoved` decides by rule whether to move its paddle up, down or hold, and asks the table to move it |
| `rally-player-east` | the same rules for the other side | the same |

Communication is bindings only: the table publishes `BallMoved`, `PointScored`, `MatchWon` and
`PaddleMoved`; each player's binding turns `BallMoved` into its own `ObserveBall` command, and the
player's `PaddleMoveRequested` event binds to the table's `MovePaddle`. `PaddleMoved` is published
for observers, as `PointScored` and `MatchWon` are: no binding consumes them.

The rules, each declared in `examples/rally/ess/` and checked by
`crates/spindle-kernel/tests/spindle-kernel/rally.rs`:

- **A tick moves the ball, serves it, turns it, scores or ends the match.** `Tick` answers with
  the first declared branch whose guard holds. A plain move shifts the ball one cell across and
  one cell up or down. A serve changes only the state, from `Serving` to `InPlay`; a paddle return
  or a wall bounce changes only the heading; both leave the ball where it is, so the next tick
  moves it. A point puts the ball back in the middle and the match back to `Serving`, and a
  winning tick ends the match in `Won`.
- **The grid is an invariant.** The ball stays in columns 1 to 14 and rows 0 to 8, each paddle in
  rows 0 to 8; `rally.table.Match`, `rally.west.Player` and `rally.east.Player` declare these
  bounds as invariants, which the terminal frame relies on (`crates/spindle-host/src/rally.rs`).
  The kernel refuses a step that would break one, and the kernel tests
  (`crates/spindle-kernel/tests/spindle-kernel/rally.rs`) put a row one cell past each bound. ESS's synthesized
  suite checks the invariants only after the branches it reaches (3 of the 13 state-changing
  `Tick` branches), and no synthesized scenario offers a value outside the grid and expects it
  refused.
- **A winner means a won match.** An invariant ties a non-empty `winner` to state `Won` and `Won` to
  a winner, whose side needs no more points; a caller that ends play on a winner reads a match that
  is over.
- **A match to fewer than one point is refused.** `OpenMatch` with `target_score` below 1 answers
  `target-too-low` with `TargetScoreTooLow` and opens nothing, because such a match could never be
  won; `target_score >= 1` is also an invariant.
- **Values change by increments, with two exceptions.** Every move of the ball and of a paddle is
  a guard plus `increment:` on an integer field, so the game needs no arithmetic the language
  lacks. A point puts the ball back in the middle with literals (`ball_x: 8`, `ball_y: 4`), and a
  player copies the values its `ObserveBall` input carries into its own fields.
- **The table owns both paddles.** Only `MovePaddle` moves one. Each player holds a copy of its
  paddle row and of the ball, refreshed from every `BallMoved`; asking to move changes neither the
  paddle nor the copy, which waits for the next ball.
- **First sight seats the player.** A player's first `ObserveBall` of a match answers
  `first-sight`: it records the ball and its paddle and emits `BallSeen`, asking for nothing
  wherever the ball is. From the next ball on it asks up or down, or holds.
- **Bindings deliver at most once and drop.** Every rally binding declares
  `delivery: at_most_once` with `on_failure: drop`, because a step of the game is worth nothing
  late: a lost tick is replaced by the next tick and a lost `BallMoved` or `PaddleMoveRequested` by
  the next ball, so nothing is retried or reported. ESS therefore synthesizes no redelivery
  scenario for the four event bindings and refuses each one as `ESS-SYNTH-010`
  (`<binding>/binding/delivery`).

Deployed on microVMs, it is one deployment: the bundle offered once to the environment `microvm`
(`channel = tcp`), whose `requires` is what the whole bundle requires. Its three components are
three placement instances of that deployment, each on its own microVM target, and every target
provides the same environment. A deployment has one environment, so a component's bindings are the
deployment's bindings for the capabilities that component uses
(`crates/spindle-kernel/tests/spindle-kernel/deployment.rs::one_bundle_in_three_environments_is_decided`). On a
laptop the same bundle runs with `channel = in-process`, and admission is the only thing that
differs.

