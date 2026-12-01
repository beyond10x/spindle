---
format: aep.planning-md/3
id: review-result:wave57-u2-acc-r2
kind: review-result
status: active
title: Plan critic (acceptance), round 2, on wave 57 U2
relations:
- reviews: story:ci-downloads-retry-every-error
revision: 1
---
needs-revision

story:ci-downloads-retry-every-error — the new case `adversary_retry_fifty_is_refused` puts two faults in one copy (`--retry 50` in one call and `--retry-max-time 1200` in another), while the acceptance asks only that "the copy is refused naming its `path:line`"; a guard that still accepts `--retry-max-time 1200` passes the case on the strength of the `--retry 50` line alone, so the case needs "each named" (as the shell-word case has) or a split into two cases, each with one fault — .engineering/planning/story/ci-downloads-retry-every-error.md:222-223 (against :215-216, "with one fault. The copy is refused naming its `path:line`").

Round 1's finding is fixed. D2 now counts `curl` after the shell words `if` and `!` and the rest, and names `firecracker-fetch.sh:98` itself (body :136-141). The new case `adversary_curl_after_a_shell_word_is_read` (:224-225) proves it, and requires each added line to be named.

What I read: the same one ID. I diffed round 2 against `ci-downloads-retry-every-error.md.r0` and read the revised acceptance (:205-232). In the tree at 5e8eac381 I checked the new citation `scripts/check-postgres-options.sh:178-183`: its copy step copies only two files, as the body says. I also checked `scripts/firecracker-fetch.sh:1-23`: the header says nothing about retries, which fits the narrowed Scope and the guard "unchanged outside :98".

What I could not establish: none new. The round 1 note about the runners' curl 8.5 and 8.7 trace format still stands. The body now says so itself (:167-171) and leaves those runners to the CI run.

```findings
[{"file": ".engineering/planning/story/ci-downloads-retry-every-error.md", "line": 222, "category": "acceptance", "severity": "warning", "verdict": "needs-revision", "origin": "introduced", "message": "adversary_retry_fifty_is_refused puts two faults in one copy while the acceptance asks only that the copy is refused naming its path:line, so a guard that still accepts --retry-max-time 1200 passes the case on the --retry 50 line alone; it needs each named or one fault per case"}]
```
