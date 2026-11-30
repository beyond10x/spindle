---
format: aep.planning-md/3
id: approval-record:wave53-bands
kind: approval-record
status: accepted
title: Wave 53 U2 widens the sampled bands to the rule
relations:
- decides: story:kpi-sampled-band-holds-runner-spread
revision: 2
transitions:
- {from: "draft", to: "accepted", at: "2026-11-30T12:42:35Z", actor: "human:operator", revision: 2}
---
The coordinator decides, on 2026-11-30, the band widenings of `story:kpi-sampled-band-holds-runner-spread` (wave 53 U2): every sampled figure's band moves to `ceil(150 * max(max - median, median - min) / median)` of its committed spread of at least 20 runs, through `spindle-kpi reband` or a fresh `seed`.

This record exists apart from `approval-record:wave53-approval` because a widening needs a decision the compared entry does not carry (`widened` in `crates/spindle-kpi/src/rules.rs`): `ci.macos.wall_ms` already carries `approval-record:wave53-approval` from U1, so its widening by U2 names this record instead. The adversary of U2 found it (round 1, F1).

Figures: `test.workspace.step_ms`, `test.workspace.slowest_ms`, `test.postgres.run_ms`, `build.gate.test_build_ms`, `docs.build_ms`, `docs.page_check_ms`, `ci.gate.wall_ms`, `ci.macos.wall_ms`, `ci.docs.wall_ms`.
