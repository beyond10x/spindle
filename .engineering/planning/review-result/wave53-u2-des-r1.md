---
format: aep.planning-md/3
id: review-result:wave53-u2-des-r1
kind: review-result
status: active
title: Plan critic (design), round 1, on wave 53 U2
relations:
- reviews: story:kpi-sampled-band-holds-runner-spread
- reviews: story:kpi-ci-job-figures
revision: 1
---
needs-revision

story:kpi-sampled-band-holds-runner-spread — its acceptance reads state that story:kpi-ci-job-figures produces, and that story is still `active` and still being seeded on PR 149, yet the draft records no `depends_on` edge to it; adding that edge would record the order — <local path> (`ci.gate.wall_ms` 22 and `ci.macos.wall_ms` 59, computed from U1's committed spreads in `kpi/baseline/ci.json` at 18336e24e), :249-251 (`check` in the macOS and Build documentation jobs, which U1 adds), :252 (rows 62-64, which U1 seeds), :177 (`scripts/kpi-ci-span.sh`, U1's file), :197-198 (D6 handles the order by branching only)

story:kpi-ci-job-figures — its D12 and acceptance still seed `ci.docs.wall_ms`, and the Gate's fallback, from at least 5 pull-request attempts, while the new story's D6 replaces that with a 20-attempt seed of the same entry, so two active items both own one baseline entry, and U1's body has to hand that seed to the new story or the new story has to take U1's final entry — `aep plan artifact show story:kpi-ci-job-figures` (D12, "at least 5 attempts each that restored the cache"; Acceptance, "or 5 runs (docs, and the Gate otherwise)"), against <local path>

What I read: 5 artifacts. The draft body, plus `aep plan artifact show` on `epic:kpi-ratchet`, `story:kpi-ci-job-figures`, `approval-record:wave53-approval` and `story:kpi-take-refuses-an-empty-measurement`. I also ran `aep plan artifact relations`, `graph` and `validate` (it reports valid, plus old review-outcome notices unrelated to this set). In the tree at 18336e24e I read `baseline.rs:160-370`, `rules.rs:240-260` and `:405-480`, `lib.rs:195-210`, `kpi/baseline/ci.json`, the tolerances in `ess/kpi/ci.json`, and rows 50-80 of `kpi-catalogue.adversary-test.sh`. I walked 14 edges, all outside the set (the draft is not in the store yet): no cycle and no chain. I traced 4 acceptance reads to a producer that is still active (U1); no edge records any of them. I found no horizontal slice: `seed`, `reband` and the rebanding of the committed figures can be shown working within this one item.

What I could not establish:
- Which edges the caller will give the new story. The draft carries no relations, and the brief names only "defect of `epic:kpi-ratchet`". The first finding falls away if a `depends_on` edge to `story:kpi-ci-job-figures` is part of that.
- Whether "the wave's pull request" (line 179, line 211) is PR 149, where U1 is still seeding. If it is, both units re-run the same Build documentation job for the same entry.
- Out of my lane (acceptance): line 237 says `reband` "leaves `kpi/baseline/<lane>.json` byte for byte" on a 27 → 40 % widening. But D5 and line 249 need that widening's `authorized_by` written into the baseline entry, which is the only place `widened` reads it (`rules.rs:415-437`, `baseline.rs:258-266`).
- Out of my lane (scope): the headroom budget story that line 318-319 says to "draft beside this one" does not exist in the store. Also, `epic:kpi-ratchet` D2 still says bands come from the spread of "the last 20 `main` runs", while this story seeds `ci.docs.wall_ms` from pull-request attempts and adds the 1.5 factor.
- Housekeeping: I saved one copy of U1's store body to `<local path>`, in the session scratch directory, not the tree or the store. It can be deleted.

```findings
- file: <local path>
  line: 244
  category: design
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "its acceptance reads state that story:kpi-ci-job-figures produces, and that story is still active and still being seeded on PR 149, yet the draft records no depends_on edge to it; adding that edge would record the order"
- file: "aep plan artifact show story:kpi-ci-job-figures"
  category: design
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "its D12 and acceptance still seed ci.docs.wall_ms, and the Gate's fallback, from at least 5 pull-request attempts, while the new story's D6 replaces that with a 20-attempt seed of the same entry, so two active items both own one baseline entry, and U1's body has to hand that seed to the new story or the new story has to take U1's final entry"
```
