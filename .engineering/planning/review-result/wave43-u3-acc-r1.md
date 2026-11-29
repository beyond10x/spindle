---
format: aep.planning-md/3
id: review-result:wave43-u3-acc-r1
kind: review-result
status: active
title: Plan critic (acceptance), round 1, on wave 43 U3
relations:
- reviews: story:concurrent-reads-deadline-case-steady
revision: 1
---
Verdict: needs-revision (2 blockers, 1 warning).

1. Blocker. The named mutant (only the `Instant::now() >= deadline` check at `:311` removed) does not start a block after the deadline, because `:317-:320` still break once the deadline has passed; the acceptance must name a mutant that removes the deadline from both checks, or say where the start is recorded.
2. Blocker. The stress line names no state before the fix: nothing shows the unchanged case failing under 8 copies at once on this host; it must name a load under which the current case goes red (for example the copies pinned to one core) and require the same load green after.
3. Warning. The stress line joins two outcomes (50 of 50 on this host, and the macOS job of the pull request).

Note: `joins` has four callers (`:409`, `:435`, `:567`, `:611`), all in the one test file.
