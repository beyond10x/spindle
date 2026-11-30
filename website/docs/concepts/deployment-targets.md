---
title: Deployment targets
sidebar_position: 5
description: Where an instance of a component runs - a host process, a QEMU microvm or a Firecracker microVM - and the launcher contract they share.
lede: Every target kind implements one launcher contract, so the rest of Spindle never knows whether an instance is a process or a virtual machine.
source: ess/domains/placement.yaml, crates/spindle-target/src/lib.rs, crates/spindle-target/src/placement.rs, crates/spindle-target/tests/spindle-target/target.rs, crates/spindle-qemu/src/lib.rs, crates/spindle-firecracker/src/lib.rs, AGENTS.md (Gate), docs/design/spindle.md §12, docs/design/observe.md, crates/spindle-cli/src/cloudspec.rs
---

Spindle's own specification has a domain for this decision, `spindle.placement`
(`ess/domains/placement.yaml`). A **target** is a place an instance can be launched, with the
environment it provides and the most resources one instance may take there. An **instance** is
one component placed on one target.

## Placement

Placement refuses an instance when its target is retired, when the component's admission was
decided for another environment than the target's, when the target's environment does not admit
the component, or when the instance asks for more than the target's ceiling. The refusal
lists every reason that applies.

## The launcher contract

A placed instance is handed to a **launcher** as a launch plan: its identity, its component, its
settings, the artifact to run, the resources it asked for, where it listens and where its peers
listen. The launcher starts it, stops it and reports its exit. A launcher refuses, before anything
starts, a request for a resource it cannot enforce.

## Target kinds

| Target | Crate | State |
|---|---|---|
| Process | `spindle-target` | a child process on the host; the reference launcher. It enforces no resource, so it refuses a plan that asks for one. |
| QEMU microvm | `spindle-qemu` | one `qemu-system-x86_64 -M microvm` per instance with KVM, without root. The guest is the host's kernel and an initramfs with a static `b10x-spindle` and a Rust `/init`. vCPUs and memory are enforced, disk is not. All VMs of one launcher share a socket network inside a user and network namespace the launcher owns. |
| Firecracker | `spindle-firecracker` | the Firecracker release binary inside a user and network namespace, one tap per instance on a bridge, without root. vCPUs and memory are set through the API socket; disk is not enforced. |

The specification also lists Docker, Compose, Kubernetes and browser targets. No launcher exists
for them.

The QEMU and Firecracker launchers are libraries: no `b10x-spindle` command starts a VM yet. Their
tests need `/dev/kvm` and are ignored in CI. `task check:vm` runs them on a host that has it.
Firecracker also needs the Firecracker binary and a guest kernel.

Each launcher also samples, from `/proc`, the CPU seconds and resident memory an instance costs
the host and its share of the request ([observe](/docs/concepts/observe)).

## Running in a Kubernetes pod

cloudspec (at 812f2e81) generates one Kubernetes Deployment of the runtime image per ESS system
and passes its settings in `CLOUDSPEC_ESS_*` environment variables. `b10x-spindle run` reads them
as defaults of its flags; a flag given on the command line wins. A set variable counts as its
flag, conflicts included: with `CLOUDSPEC_ESS_PORT` set, `run --stdin`, `--scenario` and
`--component` exit 2 naming `--port`.

| Variable | What `run` does with it |
|---|---|
| `CLOUDSPEC_ESS_SYSTEM_DIR` | the specification directory, `<SPEC>` |
| `CLOUDSPEC_ESS_PORT` | `--port` |
| `CLOUDSPEC_ESS_CALLER_HEADER` | `--trusted-caller-header`: the header carrying the caller's JSON |
| `CLOUDSPEC_ESS_SECRET_HEADER` | `--trusted-caller-secret-header`: the header carrying the proxy's secret, `Spindle-Proxy-Secret` when unset |
| `CLOUDSPEC_ESS_TRUSTED_CALLER_TOKEN` | the proxy's secret itself, in place of `--trusted-caller-secret <FILE>`, checked as the file is; the file given wins |
| `CLOUDSPEC_ESS_STATE_DIR` | `--state` of a served run where `store.durable` is bound to `sqlite`: the lock and one `<component>.sqlite` per component are kept there; `--state` given wins; on `memory` or `postgres` named on stderr and ignored; an empty value exits 2, as `--state ""` is refused |
| `CLOUDSPEC_ESS_EVENTS_URL` | the URL the single consumer's events are posted to, `POST`, no secret: the call `cloudspec-events` |
| `CLOUDSPEC_ESS_EVENTS` | the single consumer's events: a comma list of qualified event names, or `*` for every event a component publishes; a name given beside `*` is still checked, and one no component publishes exits 3 |
| `CLOUDSPEC_ESS_EVENTS_TIMEOUT_MS` | the single consumer's `timeout_ms`, 1 to 30000; 2000 when unset |
| `CLOUDSPEC_ESS_EVENTS_CONSUMERS` | several consumers, in place of the three above: a comma list of names, each `[a-z0-9]([a-z0-9-]*[a-z0-9])?`, at most 63 characters, none twice |
| `CLOUDSPEC_ESS_EVENTS_<NAME>_URL`, `_EVENTS`, `_TIMEOUT_MS` | as the three single-form variables, for the listed consumer whose name, upper-cased with each `-` written `_`, is `<NAME>`: the call `cloudspec-events-<name>` |
| `CLOUDSPEC_ESS_SYSTEM` | not acted on; named on stderr |
| `CLOUDSPEC_ESS_DOMAIN` | not acted on; named on stderr |
| `CLOUDSPEC_ESS_TRUSTED_CALLER_HEADER` | not read; set without a caller header, `run` exits 1 |
| any other `CLOUDSPEC_ESS_*` | named on stderr, then ignored |

Every variable named on stderr is named in one line before listening, never with its value.

Each consumer the `CLOUDSPEC_ESS_EVENTS*` variables name is posted as an
[`[egress]`](/docs/concepts/environment-and-admission#published-events-posted-to-a-webhook) entry
of the environment document is, as one call of its own: `cloudspec-events` for the single form,
`cloudspec-events-<name>` for each listed consumer. Each call has its own order, retry and saved
position, so a consumer that fails holds back only itself, and a restart on the same state
directory resumes each call after its own position. The variables are read only by a run serving
the whole specification over HTTP. Before anything opens or listens, `run` exits 2 when both forms
are set, when a consumer's `_URL` or `_EVENTS` is set without the other, when the list or a name is
refused, when a timeout is no whole number from 1 to 30000, when a variable is given with
`--stdin`, `--scenario` or `--component`, and when the document declares an `[http.<name>]` call of
the same name; it exits 1 for a URL an `[http.<name>]` call would refuse (`http://` off loopback),
naming the variable; and it exits 3 for an event no component publishes, or one whose component
keeps its state in `memory`.

The trusted proxy sends two headers on every request: the caller's JSON (`{"actor": …,
"caller": {…}}`) in the caller header, and the shared secret in the secret header. A request
without both is refused `403`. Either header is refused when it is no HTTP field name or a header
no proxy forwards as it came or the listener reads itself (`Connection`, `Transfer-Encoding`,
`Content-Length`, `Host` and the like), and both are refused when they name one header; a caller
header spelled `Spindle-Proxy-Secret` stays refused whatever the secret header is.

No variable names an address, and no variable moves the listener off loopback. The image's
entrypoint is `b10x-spindle`, so the container's arguments carry the subcommand, the environment
document and the address:

```yaml
args: ["run", "--environment", "/etc/cloudspec/environment.toml", "--address", "0.0.0.0"]
```

The pod's `httpGet` probes read `/livez` and `/readyz`, which every served run answers without a
caller or secret.

:::caution[Planned]
A bundle that is uploaded to deploy, and cells with ownership leases, are planned. The design is in
[`docs/design/spindle.md`](https://github.com/beyond10x/spindle/blob/main/docs/design/spindle.md)
§12. See [status](/docs/status).
:::
