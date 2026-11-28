---
format: aep.planning-md/3
id: approval-record:wave37-approval
kind: approval-record
status: accepted
title: 'Wave 37 runs one story: the plain-request-on-TLS test steady'
relations:
- decides: story:tls-plain-request-test-steady
revision: 2
transitions:
- {from: "draft", to: "accepted", at: "2026-11-28T23:53:28Z", actor: "human:operator", revision: 2}
---
## Words

The coordinator chose the scope of wave 37 on 2026-11-29 under the host operator's standing rule,
given with D-W35 on 2026-11-28: "wave scope from accepted epics with budget fixes first is yours to
decide; report it as decided."

- `story:tls-plain-request-test-steady` is a test-budget fix, taken by the coordinator under that
  rule: a pre-existing `spindle-ingress` test failed one local gate run of wave 36 with
  `BrokenPipe`, as it did during wave 35.

## Critics

- Round 1, on `wave/37` at af30c3db plus the wave's planning text: `review-result:wave37-des-r1`,
  `wave37-par-r1` and `wave37-sco-r1` approve; `wave37-acc-r1` needs-revision.
- Rounds 2 and 3 (acceptance only; no edge, owner or surface changed): `wave37-acc-r2` and
  `wave37-acc-r3` needs-revision. Round 3's one finding (the mutant must read the request before
  answering) is fixed in the commit that carries this record, without a fourth round; the
  coordinator took it as resolved under the cap of three rounds.

## The wave

Page: `.engineering/waves/wave-37.md`. Integration branch `wave/37`, forked from `main` at af30c3db
(wave 36, PR 116).

- U1 `story:tls-plain-request-test-steady`

## Commits it covers

The unit commit, its merge into `wave/37`, review fix commits, the closing store commit, one PR to
`main` through the bot, and release 0.32.0 after the PR merges.
