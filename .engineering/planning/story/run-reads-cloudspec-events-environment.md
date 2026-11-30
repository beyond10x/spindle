---
format: aep.planning-md/3
id: story:run-reads-cloudspec-events-environment
kind: story
status: draft
title: run reads the event delivery a generated Kubernetes deployment sets
relations:
- serves: vision:spindle
- informed_by: story:run-reads-cloudspec-environment
revision: 1
---
# run reads the event delivery a generated Kubernetes deployment sets

## Outcome

A served `run` started by a cloudspec-generated Kubernetes deployment posts the events the deployment names to the consumer it names, read from three environment variables, as an `[egress]` table and one `[http.<name>]` call of the environment document would:

- `CLOUDSPEC_ESS_EVENTS_URL`: one `http://` loopback URL (or `https://`), method `POST`, no secret.
- `CLOUDSPEC_ESS_EVENTS`: a comma list of qualified event names, or `*` for every event a component of the run publishes.
- `CLOUDSPEC_ESS_EVENTS_TIMEOUT_MS`: optional, 1 to 30000, default 2000.

Delivery is the existing egress: one event per request in `spindle-egress/2`, success on any `2xx`, retried in commit order per component and call, writes not blocked, at least once, de-duplicated on `component`, `log` and `position`, durable state required.

Requested by the cloudspec deployment generator (its contract at cloudspec 491d177fb: a volume claim mounted at `/var/lib/cloudspec/state`, one replica, the Recreate strategy; `events` refused without `state`), which states event delivery in its `ess_runtime` contract and writes these variables in the Deployment, as it does for the trusted caller (story:run-reads-cloudspec-environment).

A fourth variable, `CLOUDSPEC_ESS_STATE_DIR`, is read as `--state` (a flag given wins; refused with `--stdin`, `--scenario` and `--component` as the flag is), so a deployment on a mounted volume keeps SQLite state there for every component bound to `sqlite`; a memory binding stays memory.

Several consumers (cloudspec story ess-events-several-consumers): `CLOUDSPEC_ESS_EVENTS_CONSUMERS` holds a comma list of consumer names, and each consumer `<NAME>` (the name upper-cased, `-` written `_`) has `CLOUDSPEC_ESS_EVENTS_<NAME>_URL`, `CLOUDSPEC_ESS_EVENTS_<NAME>_EVENTS` and an optional `CLOUDSPEC_ESS_EVENTS_<NAME>_TIMEOUT_MS`, with the rules of the single form. Each consumer is one `[http.<name>]` call, so it has its own egress lane per component: its own order, retry and saved cursor. A failing consumer holds back only its own lanes.

## Acceptance

- With the three variables set and a loopback consumer, each named event is posted once in commit order; `*` posts every published event.
- One of `CLOUDSPEC_ESS_EVENTS_URL` and `CLOUDSPEC_ESS_EVENTS` without the other exits 2 naming the missing one.
- An `http://` URL off loopback exits 1; a timeout outside 1 to 30000 exits 2.
- A name no component publishes, or an event of a component kept in `memory` (`*` included), exits 3 before listening.
- An event named both by the variable and by the environment document's `[egress]` exits 2.
- `run --stdin`, `--scenario` and `--component` refuse the variables as they refuse `[egress]`.
- `run --help` lists the variables of both forms and `CLOUDSPEC_ESS_STATE_DIR`.
- With `CLOUDSPEC_ESS_STATE_DIR` set and `store.durable` bound to `sqlite`, a restart on the same directory resumes the egress after the last acknowledged position.
- With `CLOUDSPEC_ESS_EVENTS_CONSUMERS=a,b`, consumer `a` answering 500 does not delay delivery to `b`, and after a restart each resumes after its own last acknowledged position.
- The single form and `CLOUDSPEC_ESS_EVENTS_CONSUMERS` set together exit 2; a listed consumer missing its `_URL` or `_EVENTS` exits 2 naming the variable.
