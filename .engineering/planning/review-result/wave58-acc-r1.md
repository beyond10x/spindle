---
format: aep.planning-md/3
id: review-result:wave58-acc-r1
kind: review-result
status: active
title: Plan critic (acceptance), round 1, on wave 58
relations:
- reviews: story:deployed-queue-gauges
revision: 1
---
needs-revision

story:deployed-queue-gauges — no case shows the control process writing a `spindle_binding_unacknowledged_envelopes` or `spindle_timer_pending_ticks` line, so if the new derivation of reportable bindings and their `domain` in `Control::start` returned nothing, every case would still pass. The control case gives `pad-0` only bindings that must be dropped (`shelve-note`, which is `at_most_once`, and `no-such-binding`), and the ingress case does not say it gets its reportable set from the same function `Control::start` calls. The fix: name that function in the ingress case, or add a positive case that runs through it — .engineering/planning/story/deployed-queue-gauges.md:241 (draft at <local path> the new derivation is placed in `Control::start` at :309-311; `notes` has no `at_least_once` or periodic binding, crates/spindle-control/tests/fixtures/notes/system.yaml:33-41)

What I read: 1 artifact, `story:deployed-queue-gauges`, from the scratch draft (the copy in the store is revision 1 and older). I ran `aep plan artifact show story:deployed-queue-gauges` and read, at 51048d146:
- `frame.rs:40-130` and `:395-500`
- `metrics.rs:430-490`, `:915-985` and `:1690-1850`
- `process.rs:395-450`
- `queues.rs:15-100`
- `control.rs:385-420`
- `hub.rs:130-170`
- the `control.rs` tests at `:38-70`, `:540-560`, `:895-1040` and `:1145-1155`
- `transport.rs:180-260`
- the control fixture binary at `:1-90`
- the `notes` `system.yaml`

Every case name, line reference, fixture (`rally-table-0/00.json`) and symbol (`ManualClock`, the `launch_variables` re-export, public `Queues` fields) the acceptance cites exists in the tree.

What I could not establish:
- That `shelf-0`'s own host reading never goes non-zero during the control case. The draft states this without a citation.
- The sizing figures of D5: 256 + 110 × 112 = 12,576 bytes against 17,600 spare. These are left to the size test.
- Out of my lane, design: the hand-off of the reportable set from `Control::start` through `Hub::new` into `deployment_exposition` is not fixed by any signature in the scope.

```findings
[{"file": ".engineering/planning/story/deployed-queue-gauges.md", "line": 241, "category": "acceptance", "severity": "warning", "verdict": "needs-revision", "origin": "introduced", "message": "no case shows the control process writing a spindle_binding_unacknowledged_envelopes or spindle_timer_pending_ticks line, so if the new derivation of reportable bindings and their domain in Control::start returned nothing, every case would still pass; the fix is to name that function in the ingress case or add a positive case that runs through it"}]
```
