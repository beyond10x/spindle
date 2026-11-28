---
format: aep.planning-md/3
id: review-result:wave36-par-r1
kind: review-result
status: active
title: Plan critic (parallel-safety), round 1, on wave 36
relations:
- reviews: story:control-test-deadlines-under-the-kill
- reviews: story:toolchain-install
- reviews: story:paused-leader-answer-steady
revision: 1
---
needs-revision

Plan critic (parallel-safety), round 1, on wave 36 at `wave/36` ed41c67e. Findings on U3 only.

- story:paused-leader-answer-steady — the 500/503 answer for a fenced write is mapped in `crates/spindle-cli/src/database.rs` (`Kept::confirmed`, `Kept::fenced`, about lines 1136-1142) and `crates/spindle-cli/src/serve.rs` (about lines 811-813), not in `spindle-host` or `spindle-kernel` (inferred by grep). Name those files, and say that U3 does not touch `crates/spindle-cli/src/cli.rs` and does not regenerate `website/docs/reference/cli.md`, which U2 owns. — .engineering/planning/story/paused-leader-answer-steady.md:56
- wave page — the U3 row names the wrong crates, and the claim that `aep plan artifact waves` "finds one collision" among the three is not what that command prints. — .engineering/waves/wave-36.md:33

```findings
- file: .engineering/planning/story/paused-leader-answer-steady.md
  line: 56
  category: parallel-safety
  severity: blocker
  verdict: needs-revision
  origin: introduced
  message: 'the fenced-write answer is mapped in crates/spindle-cli/src/database.rs and serve.rs (inferred), not spindle-host or spindle-kernel; name them and leave cli.rs and cli.md to U2'
- file: .engineering/waves/wave-36.md
  line: 33
  category: parallel-safety
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: 'the U3 row names the wrong crates, and the collision claim is not what aep plan artifact waves prints'
```
