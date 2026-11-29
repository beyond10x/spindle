---
format: aep.planning-md/3
id: review-result:wave40-des-r1
kind: review-result
status: active
title: Plan critic (design), round 1, on wave 40
relations:
- reviews: story:feed-turn-wait-under-long-hold
- reviews: story:vm-guest-binaries-built-by-check-vm
- reviews: story:qemu-tcp-test-intermittent
- reviews: story:kernel-single-backend-features-build
- reviews: story:request-histogram-operation-labels
- reviews: story:small-view-writer-test-within-lane-bound
revision: 1
---
Verdict: needs-revision

Read: the 6 artifacts with `aep plan artifact show`, `relations`, `graph` and `validate` (valid), and the wave page. 10 edges walked; no cycle and no chain (the only `depends_on` edge in the set goes from U5 to an implemented story). Two acceptance reads trace to a producer in the set (U3 reads what U2 builds; U1's merge is checked by U4's gate), and no edge records either. The decisions were checked against the code at fbb72b910 (no code change since 96bde3947): U1 D1-D4 (sqlite.rs :1452/1485/1520/1531/1538, `TURN_WAIT` :1552, `published` :1306), U4 D1-D2 (`FEED_PAGE` :153-154, `groups_after` :1949-1960, main.rs :44/:69, adversary_w33_u4.rs :594-609, adversary_postgres_scan.rs :16), U5 D1-D4 (metrics.rs :80-89, :318-328, :815-819, :894-895; observe.rs :507-516, :614; listener.rs :1366-1395; surface.rs :127, :1935), U2 D2 (static_build.rs :45-68, Taskfile.yml :234-237), U3 D1 (probe.rs :82-108). All hold apart from the two findings.

Findings (both warnings):

- story:feed-turn-wait-under-long-hold: D1 adds the reading handle's `Turns` as a parameter of `LogStore::published`, which sits in an impl with no feature gate while `Turns` exists only under `postgres`. Once U4's one-backend gate (merged first) runs, the `sqlite`-only build breaks. D1 does not say the parameter (or a wrapper that takes turns) is gated on `postgres`, and no `depends_on` edge to story:kernel-single-backend-features-build records that U1 is checked against U4's gate (story :63, sqlite.rs :1068, :1306, :1560-1561, kernel-single-backend-features-build.md :40).
- story:qemu-tcp-test-intermittent: its 20-run measurement and its 50 s deadline read guest binaries built by story:vm-guest-binaries-built-by-check-vm. U2 merges before U3 and replaces the debug guests `prepare()` builds with a lookup of prebuilt release binaries, so U3, built in parallel, measures debug guests the merged tree no longer has, and after U2 a plain `cargo test` may boot a `spindle-qemu-probe` built before U3's `probe.rs` change. Fix: a `depends_on` edge to story:vm-guest-binaries-built-by-check-vm, or a measurement stated as `task check:vm` on the branch after U2 merges (story :61, vm-guest :75-77, microvm.rs :42-66).

Not established: U6 has no `## Decided when scoped` and no `## Scope` (out of lane); U3 D1 drops the `read_to_end` that probe.rs :100-102 keeps on purpose and the story does not answer that comment; U6 and U1 share no path (U6's scan path `Checked::scan`, sqlite.rs :1718-1728, does not call `published`); whether a release QEMU guest boots as the debug one does.
