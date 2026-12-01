---
title: Components and bindings
sidebar_position: 4
description: How the components of one ESS system run together, and how periodic and event bindings drive their commands.
lede: Components own domains and accept commands; bindings are the only way one drives another.
source: crates/spindle-host/src/lib.rs, crates/spindle-timer/src/lib.rs, crates/spindle-timer/tests/spindle-timer/periodic.rs, crates/spindle-channel/src/lib.rs, crates/spindle-channel/tests/spindle-channel/channel.rs, examples/rally/ess/components.yaml, Cargo.toml, ess/domains/observe.yaml
---

## Components

An ESS system declares **components**. Each owns one or more domains, accepts commands, publishes
events and says how it is reached (`reached_by: network`, `command_line` or `in_process`). A
component is the unit Spindle admits and places: `--component` derives and admits for one of them.
The one-process host admits each component on its own and gives each its own store.

## Bindings

A **binding** invokes a command. Its cause is either periodic or an event, and it maps fields into
the command's input. Spindle runs both kinds from the compiled IR. They are not configured outside
the specification.

### Periodic bindings

`spindle-timer` reads every periodic binding and answers, for an instant from a clock, which are
due. The clock is a port, so tests run a system on a manual clock without sleeping. ESS 0.90.0
admits one periodic profile, and the timer honours each word of it:

| Word | Value | Meaning |
|---|---|---|
| `anchor` | `host_activation` | the grid starts when the binding's lifetime is activated |
| `first` | `after_period` | nothing is due at activation; the first tick is one period later |
| `cadence` | `fixed_rate` | tick *n* is due at activation + *n* × period |
| `overlap` | `serial_per_instance` | no second tick while one is still open |
| `missed` | `one_pending_drop_excess` | missed deadlines keep one pending tick; the rest are dropped and counted |
| `lifetime` | `host_instance` | a new host instance is a new activation: a restart starts the grid anew and keeps no pending tick |

### Event bindings

`spindle-channel` carries an event published by one component to the command it binds to in
another:

- A sender maps each event into one envelope per binding and holds it in an **outbox** until the
  state that produced the event is durable. Only then is it sent.
- `at_most_once` envelopes are sent once. `at_least_once` envelopes are acknowledged by the
  receiver. An envelope whose acknowledgement is overdue is not resent.
- Two channels implement the port: `in-process`, a pair of queues, and `tcp`, length-prefixed JSON
  frames over a TCP stream.

A binding inside one component needs no channel: the runtime dispatches it in process.

A component run on its own (`run --component`) that keeps its state, with `--state` on `sqlite`
or in its PostgreSQL tables, survives a crash of its process. Its store keeps a **delivery
cursor**: the position up to which every `at_least_once` envelope it sent was acknowledged, saved
once a call has settled with nothing left staged or unacknowledged. On a restart, once every link
is up and before its ingress reads ready, it stages each event its store committed after the
cursor again for its `at_least_once` bindings only, sends them and waits until they settle. A
store that holds no cursor yet, as one a served run wrote, saves its head and replays nothing. A
served run on a store that holds a cursor keeps it as well, so a split run after it replays
nothing the served run delivered. `state move` leaves the cursor behind: the PostgreSQL tables
number their events anew, so the moved store holds no cursor and replays nothing at its first
start. Delivery stays at least once: a bound command can run twice where a crash falls between
its acknowledgement and the cursor's save, and the receiver recognises a duplicate by the
command's own identity. An `at_most_once` envelope committed and not yet sent before a crash is
lost. The replay waits for the whole backlog under one settle bound (`settle_within`) and saves
the cursor only after it: a backlog the peers do not run within the bound fails each start, and
each start sends it again, until the bound is raised.

### Dead letters

A command a binding invokes may be refused by its model or rejected by the kernel. The binding's
`on_failure` decides what happens next: `retry` runs it again, at most five times in all, and
`escalate` publishes the binding's escalation event. A command whose last attempt still did not
take effect, and that the binding did not escalate, is kept as a **dead letter** in the store of
the component that accepts it, with its binding, event, command, input, error and attempts. A
command a periodic binding invoked is kept the same way, without an event. A command whose outcome
the store reports as unknown, as when a PostgreSQL commit's deadline fires after the commit was
sent, may have been written: it is not retried or sent again, whatever `on_failure` says, and is
kept as a dead letter marked unknown, which the listing shows as `"committed": "unknown"`, so you
can check before replaying it. A binding that escalates still escalates it.

A served run lists them at `GET /api/dead-letters`, a console route, by component and id, and
never shows a value of the command's input. A dead letter survives a restart on the same
`--state`, and it is no event: `GET /api/events` never lists it. `POST /api/dead-letters/replay`
with `{"component": "shipping", "id": 7}` runs the command once more with the input it was kept
with, without the binding's retries, and answers what it did. A letter is replayed at most once;
a replay that is refused or fails again is kept as a new dead letter, and one whose outcome is
unknown answers `"result": "unknown"` with the id of its new dead letter, marked unknown. A reset forgets every dead
letter with the events, and its ids are not given again: a replay naming a forgotten one answers
`404`. Where a store cannot keep a dead letter, the served run prints the command `dropped`, with
the store's reason.

## One process

`spindle-host` runs every component of a system in one process: per-component admission and store,
the timer on an injected clock, and in-process channels between every pair of components a binding
joins. A command's events are carried to the commands they bind to, and those run on their own
components, until nothing is left in flight. A view is answered from the store of the component
that owns its source. `b10x-spindle play` is this host driving the
[rally example](/docs/examples/rally).

Components also run in separate processes or microVMs joined by the `tcp` channel: the rally
example plays a match as three processes and as three microVMs
([rally](/docs/examples/rally#three-processes), [status](/docs/status)).
