---
format: aep.planning-md/3
id: architecture-decision-record:http-caller-proof
kind: architecture-decision-record
status: accepted
title: An HTTP caller proves its actor through a header a trusted proxy sets
relations:
- decides: story:http-caller-proves-actor
- decides: story:front-ingress
revision: 3
transitions:
- {from: "proposed", to: "accepted", at: "2026-11-10T09:45:52Z", actor: "human:timo", revision: 2}
---
# An HTTP caller proves its actor through a header a trusted proxy sets

## Context

`docs/design/spindle.md` § 11 lists "how an HTTP caller proves its actor and attributes
(authentication)" as undecided. `ess/components.yaml:37-43` holds it as `UNMAPPED:`. Today a command
that reads its caller answers `501` unless `run` fixes one caller for the whole run with
`--fixed-actor` and `--fixed-caller`, which is a test switch. `story:http-caller-proves-actor` cannot
start without the decision.

## Options

- **A. A trusted proxy header.** A reverse proxy in front of Spindle authenticates the user and sets
  a header that carries the actor and the caller attributes. Spindle reads it only when the
  operator enables it with a flag. Smallest change. Fits a deployment that already runs a proxy in
  the same pod.
- **B. OIDC tokens checked in Spindle.** Spindle verifies a JWT against the provider's keys (JWKS)
  and maps its claims to the actor and the caller. It needs a key fetch and a configuration, about
  three times the work of A.
- **C. Client certificates (mTLS).** Every client needs a certificate.

## Decision

A. Spindle trusts a caller header only when the operator enables it, and only from a listener the
operator chose. Without the flag, a command that reads its caller keeps answering `501`. B and C
stay possible later as other sources of the same caller.

## Consequences

- `story:http-caller-proves-actor` implements A. The header name, its encoding, the flag and the
  answer to a request that lacks the header are decided in that story and written to § 11.
- The proxy, not Spindle, authenticates. A Spindle listener reachable without the proxy accepts any
  header, so the flag is documented together with `story:ingress-bind-address`.

## Who decided

The operator, 2026-11-10: "i accept all ADRs", in answer to a report listing A, B and C with A
recommended.

## Amendment 2026-11-30: the front of a split run

The front of a split run is a caller source (`story:front-ingress`, D2 A).

- `run --front` proves each request's caller with its own caller source, one of those a served run
  has: `--fixed-actor` with `--fixed-caller`, `--trusted-caller-header` with
  `--trusted-caller-secret` (option A), or `--caller-token` (option B). It checks the caller and
  the grant as a served run does, and refuses an unproven or ungranted request itself; nothing is
  forwarded for it.
- The front acts as the trusted proxy of option A towards each component. It sends the caller it
  proved as `Spindle-Caller: {"actor", "caller"}` and the secret read from `--front-secret <FILE>`
  in `Spindle-Proxy-Secret`. A component started with
  `run --component --trusted-caller-header Spindle-Caller --trusted-caller-secret <FILE>` trusts
  that header only beside that secret; without the secret, or with another, a request is refused
  `403` naming no actor, and without the ingress token `401` before that.
- The `ingress_token` is not the secret: the control process holds that token for its view reads
  and could otherwise assert any caller (option C of D2, not taken). Each component does not run
  the front's caller source itself (option B of D2, not taken), so no component fetches a key set
  or trusts the outside proxy's secret.
- Both mismatches fail closed. A proving component behind a front that sends no caller answers
  `403`; a plain component behind a proving front answers a command that reads its caller `501`,
  the grant already checked at the front.
- The Decision above stays as written: B and C stay possible later as other sources of the same
  caller. The front is one more place a caller source runs, not a new kind of proof.

The owner accepted `story:front-ingress` on 2026-11-30 with D2 A: a process in front of the
components changes how a split run is reached, and the front becomes a caller source recorded here.
