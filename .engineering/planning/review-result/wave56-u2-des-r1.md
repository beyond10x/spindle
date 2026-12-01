---
format: aep.planning-md/3
id: review-result:wave56-u2-des-r1
kind: review-result
status: active
title: Plan critic (design), round 1, on wave 56 U2
relations:
- reviews: story:postgres-lane-lease-case-headroom
revision: 1
---
needs-revision

The set is one story, so I found no cycle, chain, split abstraction or horizontal slice. The findings are about the shape of the one design it proposes. The edges to the store's artifacts are sound: `serves vision:spindle`, `informed_by story:postgres-lane-margin-ci`, and nothing in the set depends on U1. The edge `decomposes epic:kpi-ratchet` is missing from the body (finding 4).

story:postgres-lane-lease-case-headroom — the foreign-table-lock case rests on an unestablished premise, and the plan contradicts itself about it. D3 A says a blocked write "meets the lock wait first" (2 s, `lock_timeout`), yet the acceptance says that before the change `t2` "waits out the 4 s lock and lands `201`". I checked `pool.rs:229` in the eventlog pin: `lock_timeout` is 2 s, set per session. If that is right, `t2` already answers `503` at about 2 s today. The case would then take 11 s only because `lock.join()` waits for the 11 s hold. The 3 s bound would then not be what makes this case short, and the "fails before the change" line would not hold. The body should show, with a probe or a cited path, which timer ends `t2`'s write, and fix the acceptance or D4 to match — `.engineering/planning/story/postgres-lane-lease-case-headroom.md:152-153, :195-199`; `crates/spindle-cli/tests/spindle-cli/adversary_w31_u6.rs:1928-1953`.

story:postgres-lane-lease-case-headroom — the cap of 10 s lives only in the CLI reader, but the bound is a public field of `Database`. `postgres_store_wait` and `PUBLISH_WAIT` stay correct only while the bound is at most 10 s (`.engineering/planning/story/postgres-lane-lease-case-headroom.md:69-72, :141-146`). The kernel's `Database.transaction_timeout` would be unchecked, so a library caller could set 30 s and silently break both derived waits. The lease is the precedent: `Lease::connect` validates its term in the type (`crates/spindle-kernel/src/postgres.rs:446-452`) as well as in the CLI. The Scope (`:219-224`) and the kernel acceptance (`:180-183`) should also have `PostgresStore::open` or `Database` refuse a value above the default or below 1 s. Separately, the 1 to 10 range admits 1 s and 2 s, which D3 B and C reject as an order no production default has, so the body should say the range is a test knob and not a tuning range.

story:postgres-lane-lease-case-headroom — the setting is read in `database()`, which many commands call, not only `run`. The body treats it as a `run` setting (`:125-130, :225-226`). `database()` is also called by `state move` (`crates/spindle-cli/src/state.rs:82`) and egress (`crates/spindle-cli/src/egress.rs:191`), and by the lease and admit paths (`crates/spindle-cli/src/database.rs:183, :204, :329, :1249`). The bound would therefore reach `state move`'s store opens, while `store migrate` ignores it with its own 60 s options. The body should name which consumers honour it. Add one sentence to the docs row (`:240-242`) and one case, or a stated exclusion, for that reach.

story:postgres-lane-lease-case-headroom — the Relations line omits `decomposes epic:kpi-ratchet`. The brief and the precedent `story:test-step-headroom` both carry it, and the body lists only `serves` and `informed_by` — `.engineering/planning/story/postgres-lane-lease-case-headroom.md:19`.

story:postgres-lane-lease-case-headroom — the plan does not account for the case's other variable, the pause search. The 10 s wait does not explain 18.046 s, and the body admits the cause "is not in the log" (`:74-85`). The search loop of up to 60 tries at about 0.22 s (`crates/spindle-cli/tests/spindle-cli/postgres/replicas.rs:960-975`, up to about 13 s) is a free variable the cut does not touch. So "well under 15 s" (`:5`) and the 7.5 s acceptance on one CI run (`:200-203`) hold only for an ordinary search. The body should state the search's share, or the new worst case of 12 s of search plus 6.3 s, as the remaining margin, or bound the search. It should not claim the defect closed.

Out of my lane: the CHANGELOG adjacency with U1 and the shared `tests/spindle-cli/` directory belong to parallel safety. Whether the 7.5 s acceptance is checkable on a single CI run belongs to the acceptance critic.

What I read: 1 body, the brief and the critic procedure and rubric. I ran `aep plan artifact relations`, `show` for story:cross-component-view-refused, story:test-step-headroom, story:postgres-lane-margin-ci and epic:kpi-ratchet, and `validate`, which reported `valid` (the only output besides it was review-result notices unrelated to the set). I did not run `graph` on the set because the story is not in the store yet. I walked 3 declared edges and followed them outside the set. I traced 0 acceptance reads to a producer inside the set, since there is only one item. I also read the cited lines in `postgres.rs`, `database.rs`, `sqlite.rs`, `replicas.rs`, `adversary_w31_u6.rs`, `cli.rs`, the environment doc, and eventlog's `pool.rs` and `lib.rs` at c3a8db5.

What I could not establish:
- Which timer ends `t2` in the foreign-table-lock case today. I cannot run the lane here, so finding 1 is a premise to verify and not a proven defect.
- Whether the lock holder's own `ACCESS EXCLUSIVE` session takes a transaction id. The body marks this as inferred, and I did not check it.

```findings
[
  {"file": ".engineering/planning/story/postgres-lane-lease-case-headroom.md", "line": 152, "category": "design", "severity": "warning", "verdict": "needs-revision", "origin": "introduced", "message": "the foreign-table-lock case is said to meet the store's 2 s lock wait first (D3 A) yet to wait out the 4 s lock and land 201 before the change (acceptance); eventlog's lock_timeout of 2 s makes the second unlikely, so the body must establish which timer ends t2 and align the acceptance and D4 with it"},
  {"file": ".engineering/planning/story/postgres-lane-lease-case-headroom.md", "line": 141, "category": "design", "severity": "warning", "verdict": "needs-revision", "origin": "introduced", "message": "the 1 to 10 s cap that keeps postgres_store_wait and PUBLISH_WAIT correct is enforced only in the CLI reader while the bound is a public field of Database; the type that owns it (as Lease::connect owns the lease term, postgres.rs:446-452) should refuse a value above the default or below 1 s, and the body should say the range is a test knob"},
  {"file": ".engineering/planning/story/postgres-lane-lease-case-headroom.md", "line": 225, "category": "design", "severity": "warning", "verdict": "needs-revision", "origin": "introduced", "message": "the setting is read in database(), which state move, egress and the lease and admit paths also call, and store migrate ignores it; the body treats it as a run setting and should name which consumers honour it, say so in the docs row, and cover or exclude each"},
  {"file": ".engineering/planning/story/postgres-lane-lease-case-headroom.md", "line": 19, "category": "design", "severity": "warning", "verdict": "needs-revision", "origin": "introduced", "message": "the Relations line omits decomposes epic:kpi-ratchet, which the brief and story:test-step-headroom both carry"},
  {"file": ".engineering/planning/story/postgres-lane-lease-case-headroom.md", "line": 74, "category": "design", "severity": "warning", "verdict": "needs-revision", "origin": "introduced", "message": "the pause search (up to 60 tries of about 0.22 s, replicas.rs:960-975) is a free variable the 7 s cut does not touch and the 18.046 s is not explained; the body should state its share and the remaining worst case, or bound it, instead of claiming the slowest test well under 15 s"}
]
```
