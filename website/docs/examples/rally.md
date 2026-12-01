---
title: Rally
sidebar_position: 1
description: The rally example, a two-player paddle-and-ball game written as an ESS system of three components that talk only through bindings.
lede: Three components, one periodic binding and four event bindings play a match to a winner, with no game code outside the specification.
source: examples/rally/ess, crates/spindle-cli/tests/spindle-cli/rally_page.rs, crates/spindle-host/tests/spindle-host/rally.rs, crates/spindle-host/src/rally.rs, crates/spindle-cli/tests/spindle-cli/play.rs, crates/spindle-cli/tests/spindle-cli/processes.rs, crates/spindle-cli/tests/spindle-cli/adversary_processes.rs, crates/spindle-host/src/host/component.rs, crates/spindle-qemu/tests/spindle-qemu/rally.rs, crates/spindle-firecracker/tests/spindle-firecracker/rally.rs, examples/rally/placement.toml, docs/design/spindle.md §13
---

Rally is an original two-player paddle-and-ball game, written as an ESS system in
`examples/rally/ess`. The grid is 16 columns wide and 9 rows high. The west paddle stands in column
0, the east paddle in column 15, and the ball moves one cell across and one cell up or down per
tick. Every value change is a guard plus an increment on an integer field, so the game needs no
arithmetic beyond what ESS has.

## Three components

| Component | Owns | Accepts | Publishes |
|---|---|---|---|
| `rally-table` | `rally.table`: the match, ball, paddles, score, winner | `OpenMatch`, `Tick`, `MovePaddle` | `BallMoved`, `PointScored`, `MatchWon`, `PaddleMoved` |
| `rally-player-west` | `rally.west`: one player and its view of the ball | `ObserveBall` | `PaddleMoveRequested`, `BallSeen` |
| `rally-player-east` | `rally.east`: the same for the other side | `ObserveBall` | `PaddleMoveRequested`, `BallSeen` |

On each `ObserveBall` a player asks to move its paddle up if the ball is above it, down if below,
and holds when level.

## Five bindings

| Binding | Cause | Invokes |
|---|---|---|
| `tick` | periodic, every second (`PT1S`), hosted by `rally-table` | `rally.table.Tick` |
| `west-watches` | `rally.table.BallMoved` | `rally.west.ObserveBall` |
| `east-watches` | `rally.table.BallMoved` | `rally.east.ObserveBall` |
| `west-moves` | `rally.west.PaddleMoveRequested` | `rally.table.MovePaddle` |
| `east-moves` | `rally.east.PaddleMoveRequested` | `rally.table.MovePaddle` |

All are `at_most_once` with `on_failure: drop`. From these declarations Spindle derives what the
system needs: `store.durable` for the three entities, `timer` and `clock` for `tick`, `channel` for
the four event bindings between components, and `ingress.network` because the table is
`reached_by: network` ([getting started](/docs/getting-started) shows the output).

## Play a match

```console
$ b10x-spindle play examples/rally/ess --environment examples/environments/laptop.toml
```

`play` admits each component on its own against the environment, opens a match, starts the `tick`
binding and redraws the grid from the table's `MatchState` view after every tick. The match takes
`--target-score`, default 3, and `--match-id`, default `rally`. `]` and `[` are the paddles and
`o` is the ball.

It exits 0 once a side has won, 3 when admission refuses a component, and 130 or
143 on SIGINT or SIGTERM. [Getting started](/docs/getting-started#play-it) has the first and last
frames of a real run.

## Drive it by hand

`run --stdin` admits the whole system and executes commands read as JSON lines on stdin, one JSON
result per line. The table is `reached_by: network`, so without `--stdin` `run` serves it over HTTP
instead. Every component runs in the one process on one store. After a command's line come the
commands its events invoke through the four event bindings, each on a line of its own with
`"caused_by": {"line": <n>, "binding": "<id>"}`. No timer runs, so `tick` does not fire.

`requests.jsonl` opens a match, ticks once, and opens the same match again:

```json
{"command": "rally.table.OpenMatch", "input": {"match_id": "m1", "target_score": 2}}
{"command": "rally.table.Tick", "input": {"match_id": "m1"}}
{"command": "rally.table.OpenMatch", "input": {"match_id": "m1", "target_score": 2}}
```

```console
$ b10x-spindle run examples/rally/ess --environment examples/environments/laptop.toml --stdin --state rally.sqlite < requests.jsonl
{"command":"rally.table.OpenMatch","events":[{"event":"rally.table.BallMoved","payload":{"ball_x":8,"ball_y":4,"east_paddle_y":4,"heading_x":"West","heading_y":"Up","match_id":"m1","west_paddle_y":4}}],"outcome":"opened"}
{"attempts":1,"caused_by":{"binding":"east-watches","line":1},"command":"rally.east.ObserveBall","events":[{"event":"rally.east.BallSeen","payload":{"ball_x":8,"ball_y":4,"match_id":"m1","paddle_y":4}}],"outcome":"first-sight"}
{"attempts":1,"caused_by":{"binding":"west-watches","line":1},"command":"rally.west.ObserveBall","events":[{"event":"rally.west.BallSeen","payload":{"ball_x":8,"ball_y":4,"match_id":"m1","paddle_y":4}}],"outcome":"first-sight"}
{"command":"rally.table.Tick","events":[{"event":"rally.table.BallMoved","payload":{"ball_x":8,"ball_y":4,"east_paddle_y":4,"heading_x":"West","heading_y":"Up","match_id":"m1","west_paddle_y":4}}],"outcome":"served"}
{"attempts":1,"caused_by":{"binding":"east-watches","line":2},"command":"rally.east.ObserveBall","events":[{"event":"rally.east.BallSeen","payload":{"ball_x":8,"ball_y":4,"match_id":"m1","paddle_y":4}}],"outcome":"hold"}
{"attempts":1,"caused_by":{"binding":"west-watches","line":2},"command":"rally.west.ObserveBall","events":[{"event":"rally.west.BallSeen","payload":{"ball_x":8,"ball_y":4,"match_id":"m1","paddle_y":4}}],"outcome":"hold"}
{"command":"rally.table.OpenMatch","failure":{"kind":"undeclared","message":"rally.table.OpenMatch: a `rally.table.Match` already has the identity \"m1\", and `creates:` never replaces an instance"}}
```

Each `BallMoved` invokes `ObserveBall` on both players, east first. The ball is level with both
paddles, so neither asks to move, and `west-moves` and `east-moves` do not fire.

The third line is a failure, not a declared outcome. `OpenMatch` declares no outcome for a match
that already exists, and `creates:` never replaces an instance. After the last line `run` names
line 3 on stderr as rejected and exits 1.

`store.durable` is bound to `sqlite` on the laptop environment, so `run` needs `--state`.

## Three processes

`play --component <name>` plays one component in its own process, admitted on its own, its
bindings carried over TCP. `examples/environments/laptop-processes.toml` is `laptop.toml` with
`channel = ["tcp"]` and nothing else changed. The process launcher starts each instance with
`SPINDLE_COMPONENT`, `SPINDLE_LISTEN` and one `SPINDLE_PEER_<COMPONENT>` per other instance, and
`play` reads those, so the same command line serves all three:

```console
$ SPINDLE_COMPONENT=rally-player-west SPINDLE_LISTEN=127.0.0.1:7101 SPINDLE_PEER_RALLY_TABLE=127.0.0.1:7100 \
    b10x-spindle play examples/rally/ess --environment examples/environments/laptop-processes.toml
```

Each process listens, connects to every component its events lead to and waits for a link from
every component whose events lead to it, up to 30 s in all; `--link-within <SECONDS>` or the setting
`link_within` (`SPINDLE_SETTING_LINK_WITHIN`) sets that bound. A link counts only once its first
message names both ends, so a stray connection changes nothing. A component whose events lead to
a peer with no `SPINDLE_PEER_<COMPONENT>` exits 1 before it runs anything, and its message lists
each such peer and variable.

Everything a tick leads to runs on every process before the next tick, so three processes play the
match one process plays.

The table opens the match, runs the tick and prints `{"view": …}`, the `MatchState` row, after
each. Once a side has won, the table tells both players the match is over, and all three exit 0.
Only the table may say so. A link that closes before that, or a peer that breaks the link
protocol, exits 1 with the peer in its message.

The processes print one JSON line per command they run. SIGINT or SIGTERM exits 130 or 143. With
`SPINDLE_TELEMETRY` set, each process sends its own counters as `spindle-telemetry/1` frames.
`--speed` runs the match clock that many times faster than real time.

`run --component <name>` (or `SPINDLE_COMPONENT`) starts a component the same way, with the same
variables, for any specification, not only rally. It opens no match: the match is driven through
the table's ingress, which a component reached over the network serves at the setting `ingress`
(`SPINDLE_SETTING_INGRESS`) with the token in `ingress_token`, and without which it exits 1. Send
`OpenMatch` and then `Tick` commands there, and read the `MatchState` view. The table fires its
periodic binding `tick` once every link is up when its host context field is given: set
`SPINDLE_SETTING_HOST_CONTEXT_MATCH_ID` (the setting `host_context_match_id`) to the match it
ticks, and each tick that ran prints a line with `"cause":"tick"`. Without it the table writes one
line on stderr naming `tick`, `match_id` and that variable, and ticks only when sent `Tick`; its
`MatchState` then answers what a served `run` of the whole specification without the setting
answers after the same commands. A served `run` reads the same setting. With it, each run fires
`tick` on its own wall clock, so the two states differ by the ticks each has fired. A request
waits until every link is up, and each command is answered once everything it led to has run on
every process. `--scenario`, `--stdin` and the flags only a served run reads, but
`--trusted-caller-header`, `--trusted-caller-secret` and the observe flags, are refused with
`--component` (exit 2). With `--observe`, each process answers `/__spindle/metrics`,
`/__spindle/metrics/families`, `/__spindle/requests` and `/__spindle/topology` for its own
component: the table on its ingress, each player, reached in process only, on
`--observe-listen <ADDR>`, a loopback address guarded by the same `ingress_token`.

`run --front` puts one process in front of the three. It runs no component: it serves the routes
of every component reached over the network, here the table's, and forwards each request to the
process that accepts it. Give it each component's ingress as `SPINDLE_INGRESS_OF_<COMPONENT>`
(`SPINDLE_INGRESS_OF_RALLY_TABLE`) and the token as `SPINDLE_SETTING_INGRESS_TOKEN`; without them
it exits 1 naming each. Sent the same `OpenMatch` and `Tick` commands as a served `run` of the
whole specification, the split run behind the front answers the same statuses and the same
`MatchState`. The answer is the component's own status and body, up to 16 MiB. A component that
cannot be reached answers `503` naming it, and one that took the request and gave no answer `502`
with `"committed": "unknown"`. An answer over 16 MiB is not relayed: the front answers `502`
naming that limit, with `"committed": "unknown"` for a command and `false` for a view. The front proves the caller with a served run's caller flags, refuses an
unproven or ungranted request itself, and sends the caller to the component in `Spindle-Caller`
beside the secret of `--front-secret`. A component started with
`--trusted-caller-header Spindle-Caller --trusted-caller-secret <FILE>` trusts that header only
beside that secret. `GET /api/model` and `GET /api/served` are answered by the front; every other
console route answers `501`.

## Three microVMs

Each component also runs in its own microVM, one `b10x-spindle play` per VM in its per-component
mode. The three are joined by TCP channels across the VM network and play a match to a winner. One
placement, `examples/rally/placement.toml`, runs on QEMU and on Firecracker. Its tests run with
`task check:vm` on a host with `/dev/kvm`, and in CI's `Firecracker VM` job, which runs
`task check:vm` and is not a required check. See [status](/docs/status).
